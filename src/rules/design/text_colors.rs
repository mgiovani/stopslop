use super::{is_component, is_fill, is_gradient_utility};
use crate::color::{contrast, tailwind, Rgba};
use crate::style::{ClassToken, Element, Markup};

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
    is_bold && element.has("text-xl") || LARGE.iter().any(|size| element.has(size))
}

// one string literal, so branches never mix
pub(crate) fn text_on_fill<'e, 'a>(element: &'e Element<'a>) -> impl Iterator<Item = Pair<'e, 'a>> {
    let literals = element.classes.chunk_by(|a, b| a.literal == b.literal);
    literals.filter_map(|literal| {
        let (text, front) = only(literal, "text-")?;
        let (fill, back) = only(literal, "bg-")?;
        let is_solid = !element.resting().any(is_blended);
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
    is_component(element) || element.resting().any(|t| sets_color(t.utility))
}

// any text inside that keeps these colors
pub(crate) fn colors_its_text(markup: &Markup, index: usize) -> bool {
    let element = &markup.elements[index];
    // WCAG exempts inactive controls
    let is_inactive = ["disabled", "aria-disabled"]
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
    !is_inactive && markup.texts_within(index).iter().any(|t| inherits(t.owner))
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
