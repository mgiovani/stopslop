use super::{anchor, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP077",
    name: "Pill above the page title",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "cut the pill or move its point into the title";

fn is_pill(element: &Element) -> bool {
    let small = ["text-xs", "text-sm"];
    let padded = element.resting().any(|t| t.utility.starts_with("px-"));
    element.has("rounded-full")
        && padded
        && small.iter().any(|size| element.has(size))
        // the spaced-label rule reads those
        && !element.has("uppercase")
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let elements = &style.markup.elements;
    for title in elements.iter().filter(|e| e.is(&["h1"])) {
        let above = title.previous.map(|i| &elements[i]);
        if let Some(pill) = above.filter(|e| is_pill(e)) {
            let message = "a small pill label sits right above the page title";
            report(rule, ctx, style, anchor(pill), message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    fn count(above: &str, title: &str) -> usize {
        let src = format!("<div>{above}<{title}>Ship</{title}></div>\n");
        lint(&RULE, Lang::Html, &src).len()
    }

    #[test]
    fn flags_only_a_small_padded_pill_before_an_h1() {
        let pill = "<span class=\"rounded-full px-3 text-sm\">New</span>";
        assert_eq!(count(pill, "h1"), 1);
        assert_eq!(count(pill, "h2"), 0);
        assert_eq!(count(&pill.replace("text-sm", "text-xs"), "h1"), 1);
        for quiet in [
            "<span class=\"rounded-full px-3 text-lg\">New</span>",
            "<span class=\"rounded-full text-sm\">New</span>",
            "<span class=\"rounded-full px-3 text-xs uppercase\">New</span>",
            "<span class=\"rounded px-3 text-sm\">New</span>",
            "<span class=\"rounded-full p-1 text-sm\">New</span>",
            "<p>New</p>",
        ] {
            assert_eq!(count(quiet, "h1"), 0, "{quiet}");
        }
    }
}
