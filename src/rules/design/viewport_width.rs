use super::{findings::declared_or_classed, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Decl;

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

const FIX: &str = "use width: 100% or w-full";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let is_declared =
        |d: &Decl| matches!(&*d.property, "width" | "min-width") && d.normalized == "100vw";
    for (start, _) in declared_or_classed(style, is_declared, |t| t.utility == "w-screen") {
        let message = "100vw includes the scrollbar, so the page scrolls sideways";
        report(rule, ctx, style, start, message, FIX, out);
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

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(&RULE, Lang::Css, &[("a { min-width: 100vw }", 1)]);
    }
}
