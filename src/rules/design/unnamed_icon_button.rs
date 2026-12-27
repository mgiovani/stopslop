use super::{report, resting_px};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{Element, Markup};
pub static RULE: RuleDef = RuleDef {
    code: "SLOP118",
    name: "Icon button without a name",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const NAMES: [&str; 4] = ["aria-label", "aria-labelledby", "title", "children"];
const FIX: &str = "add an aria-label that says what the button does";

fn is_icon(element: &Element) -> bool {
    let is_sized = resting_px(element, &["size", "w", "h"]).is_some();
    element.is(&["svg", "i"]) || is_sized || element.attr("size").is_some()
}

fn holds_only_an_icon(markup: &Markup, index: usize) -> bool {
    let mut children = markup.children(index);
    let icon = children.next();
    icon.is_some_and(|e| is_icon(e) && e.attr("aria-label").is_none())
        && children.next().is_none()
        && markup.texts_within(index).is_empty()
        && !markup
            .descendants(index)
            .iter()
            .any(|e| e.is(&["title", "img"]))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for (i, button) in style.markup.elements.iter().enumerate() {
        let is_named = button.has_spread || NAMES.iter().any(|n| button.attr(n).is_some());
        if button.is(&["button"]) && !is_named && holds_only_an_icon(&style.markup, i) {
            let message = "a screen reader announces this icon button as just a button";
            report(rule, ctx, style, button.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_a_button_that_holds_one_silent_icon() {
        let tsx = [
            (
                "const a = <button><X className=\"h-4 w-4\" /></button>;\n",
                1,
            ),
            ("const a = <Button><X size={16} /></Button>;\n", 1),
            (
                "const a = <button aria-label=\"Close\"><X size={16} /></button>;\n",
                0,
            ),
            ("const a = <button><X size={16} /> Close</button>;\n", 0),
            ("const a = <button><X size={16} />{label}</button>;\n", 0),
            ("const a = <button><Label /></button>;\n", 0),
            (
                "const a = <button {...props}><X size={16} /></button>;\n",
                0,
            ),
            ("const a = <button />;\n", 0),
        ];
        assert_counts(&RULE, Lang::Tsx, &tsx);
        let html = [
            ("<button><svg></svg></button>", 1),
            ("<button><svg><title>Close</title></svg></button>", 0),
        ];
        assert_counts(&RULE, Lang::Html, &html);
    }
}
