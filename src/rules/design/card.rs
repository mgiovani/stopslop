use super::{is_rounded, resting_px};
use crate::style::{ClassToken, Element};

const NOT_CARDS: [&str; 12] = [
    "a", "badge", "button", "code", "img", "input", "kbd", "link", "pre", "select", "span",
    "textarea",
];
const MIN_PADDING_PX: f32 = 12.0;

fn draws_an_edge(token: &ClassToken) -> bool {
    let shadow = token.utility.strip_prefix("shadow");
    token.utility == "border"
        || shadow.is_some_and(|size| {
            matches!(size, "" | "-sm" | "-md" | "-lg" | "-xl" | "-2xl") || size.starts_with("-[")
        })
}

pub(crate) fn is_card(element: &Element) -> bool {
    element.tag == "Card"
        || (!element.is(&NOT_CARDS)
            && is_rounded(element)
            && element.resting().any(draws_an_edge)
            && resting_px(element, &["p", "px"]).is_some_and(|px| px >= MIN_PADDING_PX))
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
        ] {
            assert!(
                !first_is_card(&format!("<div class=\"{class}\">x</div>")),
                "{class}"
            );
        }
        assert!(!first_is_card(
            "<button class=\"rounded-lg border p-4\">x</button>"
        ));
    }
}
