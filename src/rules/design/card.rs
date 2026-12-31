use super::{is_border, is_rounded, resting_px};
use crate::style::{Element, Markup};

const NOT_CARDS: [&str; 12] = [
    "a", "badge", "button", "code", "img", "input", "kbd", "link", "pre", "select", "span",
    "textarea",
];
const MIN_PADDING_PX: f32 = 12.0;

// menus and dialogs float above the page
const FLAT_CONTENT: [&str; 4] = [
    "AccordionContent",
    "CardContent",
    "CollapsibleContent",
    "TabsContent",
];

fn is_shadow(utility: &str) -> bool {
    utility.strip_prefix("shadow").is_some_and(|size| {
        matches!(size, "" | "-sm" | "-md" | "-lg" | "-xl" | "-2xl") || size.starts_with("-[")
    })
}

fn is_stripped(element: &Element) -> bool {
    let borderless = element.has("border-0") || element.has("border-none");
    borderless && element.has("shadow-none")
}

pub(crate) fn is_card(element: &Element) -> bool {
    if element.tag == "Card" {
        return !is_stripped(element);
    }
    let draws_an_edge = |u: &str| is_border(u) || is_shadow(u);
    !element.is(&NOT_CARDS)
        && is_rounded(element)
        && element.resting().any(|t| draws_an_edge(t.utility))
        && resting_px(element, &["p", "px"]).is_some_and(|px| px >= MIN_PADDING_PX)
}

fn floats(element: &Element) -> bool {
    let is_layer = element.tag.ends_with("Content") && !FLAT_CONTENT.contains(&element.tag);
    let role = element.attr("role").map_or("", |a| a.value);
    let is_popup = element.is(&["dialog"])
        || element.attr("popover").is_some()
        || matches!(role, "alertdialog" | "dialog" | "listbox" | "menu");
    is_layer || is_popup || element.has("absolute") || element.has("fixed")
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Nesting {
    pub is_card: bool,
    pub outer: Option<usize>,
}

// one pass: a parent precedes its children
pub(crate) fn card_nesting(markup: &Markup) -> Vec<Nesting> {
    let mut nesting: Vec<Nesting> = Vec::with_capacity(markup.elements.len());
    for element in &markup.elements {
        let parent = element.parent.filter(|_| !floats(element));
        let outer = parent.and_then(|p| match nesting[p].is_card {
            true => Some(p),
            false => nesting[p].outer,
        });
        nesting.push(Nesting {
            is_card: is_card(element),
            outer,
        });
    }
    nesting
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::testing::with_context;

    fn first_is_card(html: &str) -> bool {
        with_context(Lang::Html, html, |ctx| {
            is_card(&ctx.style.unwrap().markup.elements[0])
        })
    }

    #[test]
    fn a_card_is_rounded_padded_and_drawn() {
        for class in [
            "rounded-lg border p-4",
            "rounded-2xl shadow-xl px-6",
            "rounded shadow p-3",
            "rounded border-2 p-3",
            "rounded-[20px] shadow-[0_1px_2px_#000] p-[12px]",
        ] {
            assert!(
                first_is_card(&format!("<div class=\"{class}\">x</div>")),
                "{class}"
            );
        }
        for class in [
            "rounded-lg p-4",
            "border p-4",
            "rounded-lg border",
            "rounded-lg border p-2",
            "rounded-full border p-4",
            "md:rounded-lg border p-4",
            "rounded shadow-none p-4",
            "rounded border p-2.5",
        ] {
            assert!(
                !first_is_card(&format!("<div class=\"{class}\">x</div>")),
                "{class}"
            );
        }
        for tag in NOT_CARDS.iter().filter(|t| !matches!(**t, "img" | "input")) {
            let src = format!("<{tag} class=\"rounded border p-4\">x</{tag}>");
            assert!(!first_is_card(&src), "{tag}");
        }
    }

    #[test]
    fn a_card_component_without_its_box_is_flat() {
        for (class, card) in [
            ("", true),
            ("shadow-none", true),
            ("border-0 shadow-none", false),
        ] {
            let src = format!("const a = <Card className=\"{class}\">x</Card>;\n");
            with_context(Lang::Tsx, &src, |ctx| {
                let markup = &ctx.style.unwrap().markup;
                assert_eq!(is_card(&markup.elements[0]), card, "{class}");
            });
        }
    }
}
