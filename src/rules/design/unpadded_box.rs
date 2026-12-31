use super::{anchor, is_border, is_component, is_fill, is_rounded, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP081",
    name: "Boxed text without padding",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "add padding between the text and the edge";
const SPACED: [&str; 14] = [
    "p-", "px-", "py-", "pl-", "pr-", "ps-", "pe-", "pt-", "pb-", "h-", "w-", "size-", "min-h-",
    "min-w-",
];
const SKIPPED: [&str; 6] = ["button", "code", "input", "kbd", "option", "textarea"];

fn is_drawn(element: &Element) -> bool {
    let draws = |u: &str| is_border(u) || is_fill(u);
    is_rounded(element) && element.resting().any(|t| draws(t.utility))
}

fn is_spaced(element: &Element) -> bool {
    let spaces = |u: &str| SPACED.iter().any(|p| u.starts_with(p));
    element.classes.iter().any(|t| spaces(t.utility))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for (i, element) in style.markup.elements.iter().enumerate() {
        // components may pad themselves
        if !is_component(element)
            && !element.is(&SKIPPED)
            && is_drawn(element)
            && !is_spaced(element)
            && style.markup.own_texts(i).any(|t| !t.is_dynamic)
        {
            let message = "text touches the edge of a rounded, filled or bordered box";
            report(rule, ctx, style, anchor(element), message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    #[test]
    fn flags_only_drawn_boxes_that_hold_bare_text() {
        let count = |src: &str| lint(&RULE, Lang::Html, src).len();
        assert_eq!(count("<p class=\"rounded bg-gray-100\">Draft</p>"), 1);
        assert_eq!(count("<p class=\"rounded-md border\">Draft</p>"), 1);
        for quiet in [
            "<p class=\"rounded bg-gray-100 px-2\">Draft</p>",
            "<p class=\"rounded bg-gray-100 md:p-2\">Draft</p>",
            "<p class=\"bg-gray-100\">Draft</p>",
            "<p class=\"rounded bg-gray-100\"><b class=\"p-2\">Draft</b></p>",
            "<code class=\"rounded bg-gray-100\">x</code>",
        ] {
            assert_eq!(count(quiet), 0, "{quiet}");
        }
    }

    #[test]
    fn components_expressions_and_listed_exemptions_stay_quiet() {
        for src in [
            "const a = <Badge className=\"rounded bg-muted\">x</Badge>;\n",
            "const a = <p className=\"rounded bg-muted\">{name}</p>;\n",
            "const a = <p className=\"rounded bg-transparent\">x</p>;\n",
        ] {
            assert!(lint(&RULE, Lang::Tsx, src).is_empty(), "{src}");
        }
        for tag in ["button", "kbd", "option", "textarea"] {
            let src = format!("<{tag} class=\"rounded border\">x</{tag}>");
            assert!(lint(&RULE, Lang::Html, &src).is_empty(), "{tag}");
        }
        for space in SPACED {
            let src = format!("<p class=\"rounded border-2 {space}4\">x</p>");
            assert!(lint(&RULE, Lang::Html, &src).is_empty(), "{space}");
        }
    }
}
