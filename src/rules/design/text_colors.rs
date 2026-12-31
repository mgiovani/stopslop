use super::{is_component, is_fill, is_gradient_utility, length_px};
use crate::color::{contrast, tailwind, Rgba};
use crate::style::{has_template_syntax, ClassToken, Element, Markup, Text};

pub(crate) struct Pair<'e, 'a> {
    pub text: &'e ClassToken<'a>,
    pub fill: &'e ClassToken<'a>,
    pub ratio: f32,
    pub is_large: bool,
}

const LARGE: [&str; 8] = [
    "text-2xl", "text-3xl", "text-4xl", "text-5xl", "text-6xl", "text-7xl", "text-8xl", "text-9xl",
];

impl Pair<'_, '_> {
    // slack below the WCAG 4.5 and 3 minimums
    pub fn is_unreadable(&self) -> bool {
        self.ratio < if self.is_large { 2.8 } else { 4.2 }
    }
}

fn color(token: &ClassToken, prefix: &str) -> Option<Rgba> {
    tailwind(token.utility.strip_prefix(prefix)?)
}

fn only<'e, 'a: 'e>(
    literal: &'e [ClassToken<'a>],
    prefix: &str,
) -> Option<(&'e ClassToken<'a>, Rgba)> {
    let resting = literal.iter().filter(|t| t.variant.is_empty());
    let mut found = resting.filter_map(|t| Some((t, color(t, prefix)?)));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

// a blend hides the final color
fn is_blended(token: &ClassToken) -> bool {
    let blends = [
        "bg-[",
        "bg-clip-text",
        "bg-opacity-",
        "opacity-",
        "text-[#",
        "text-opacity-",
    ];
    is_gradient_utility(token.utility) || blends.iter().any(|p| token.utility.starts_with(p))
}

// WCAG counts bold text as large from 18.66px
fn is_large(element: &Element) -> bool {
    let is_bold = ["font-bold", "font-extrabold", "font-black"]
        .iter()
        .any(|w| element.has(w));
    let min_px = if is_bold { 18.66 } else { 24.0 };
    element.resting().any(|t| {
        // `text-4xl/tight` also sets the line height
        let size = t.utility.split('/').next().unwrap_or_default();
        let exact = size
            .strip_prefix("text-[")
            .and_then(|s| s.strip_suffix(']'));
        is_bold && size == "text-xl"
            || LARGE.contains(&size)
            || exact.and_then(length_px).is_some_and(|px| px >= min_px)
    })
}

// inline CSS beats the classes
fn has_inline_color(element: &Element) -> bool {
    let style = element.attr("style").map_or("", |a| a.value);
    style.contains("color") || style.contains("Color") || style.contains("background")
}

// one string literal, so branches never mix
pub(crate) fn text_on_fill<'e, 'a>(element: &'e Element<'a>) -> impl Iterator<Item = Pair<'e, 'a>> {
    let literals = element.classes.chunk_by(|a, b| a.literal == b.literal);
    literals.filter_map(|literal| {
        let (text, front) = only(literal, "text-")?;
        let (fill, back) = only(literal, "bg-")?;
        // `{% if %}` branches share one HTML attribute
        let is_branched = element
            .attr("class")
            .is_some_and(|a| has_template_syntax(a.value));
        let is_solid = !element.resting().any(is_blended) && !has_inline_color(element);
        let is_solid = is_solid && !is_branched;
        is_solid.then(|| Pair {
            text,
            fill,
            ratio: contrast(front, back),
            is_large: is_large(element),
        })
    })
}

const TEXT_LAYOUT: [&str; 11] = [
    "balance", "center", "clip", "ellipsis", "end", "justify", "left", "nowrap", "pretty", "right",
    "start",
];

fn sets_text_color(utility: &str) -> bool {
    utility.strip_prefix("text-").is_some_and(|value| {
        let is_size = value == "xs" || value == "sm" || value == "base" || value.ends_with("lg");
        let is_length = value.starts_with('[') && !value.starts_with("[#") || value.ends_with("xl");
        !is_size && !is_length && !TEXT_LAYOUT.contains(&value)
    })
}

// components may bring their own colors
fn recolors(element: &Element) -> bool {
    let sets_color = |u: &str| u == "sr-only" || is_fill(u) || sets_text_color(u);
    is_component(element)
        || has_inline_color(element)
        || element.resting().any(|t| sets_color(t.utility))
}

// texts inside its markup are checked alone
fn wraps_markup(markup: &Markup, text: &Text) -> bool {
    let next = markup.elements.partition_point(|e| e.start < text.start);
    let end = text.start + text.text.len();
    text.is_dynamic && markup.elements.get(next).is_some_and(|e| e.start < end)
}

// any text inside that keeps these colors
pub(crate) fn colors_its_text(markup: &Markup, index: usize) -> bool {
    let element = &markup.elements[index];
    // WCAG exempts inactive controls and decoration
    let is_exempt = ["disabled", "aria-disabled", "aria-hidden"]
        .iter()
        .any(|a| element.attr(a).is_some());
    let inherits = |mut owner: Option<usize>| {
        while let Some(i) = owner.filter(|i| *i != index) {
            if recolors(&markup.elements[i]) {
                return false;
            }
            owner = markup.elements[i].parent;
        }
        owner.is_some()
    };
    let mut texts = markup.texts_within(index).iter();
    !is_exempt && texts.any(|t| inherits(t.owner) && !wraps_markup(markup, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_colors_are_told_from_sizes_and_alignment() {
        for utility in ["text-white", "text-gray-400", "text-primary", "text-[#fff]"] {
            assert!(sets_text_color(utility), "{utility}");
        }
        for utility in [
            "text-sm",
            "text-lg",
            "text-2xl",
            "text-[13px]",
            "text-center",
            "p-4",
        ] {
            assert!(!sets_text_color(utility), "{utility}");
        }
    }
}
