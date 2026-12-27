use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP124",
    name: "Full viewport width",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "use 100%";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let sized = style
        .decls
        .iter()
        .filter(|d| matches!(&*d.property, "width" | "min-width"));
    let declared = sized.filter(|d| d.normalized == "100vw").map(|d| d.start);
    let utilities = style
        .class_lists()
        .flatten()
        .filter(|t| t.utility == "w-screen")
        .map(|t| t.start);
    for start in declared.chain(utilities) {
        report(
            rule,
            ctx,
            style,
            start,
            "100vw includes the scrollbar, so the page scrolls sideways",
            FIX,
            out,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_the_full_viewport_size() {
        let cases = [
            ("a { width: 100vw }", 1),
            ("a { width: 50% }", 0),
            ("a { width: calc(100vw - 4rem) }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(&RULE, &[("w-screen", 1), ("w-full", 0)]);
    }
}
