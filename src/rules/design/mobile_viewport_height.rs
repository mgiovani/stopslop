use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP123",
    name: "Full height that mobile browsers cut",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "use 100dvh or 100svh";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let sized = style
        .decls
        .iter()
        .filter(|d| matches!(&*d.property, "height" | "min-height"));
    let declared = sized.filter(|d| d.normalized == "100vh").map(|d| d.start);
    let utilities = style
        .class_lists()
        .flatten()
        .filter(|t| t.utility == "h-screen")
        .map(|t| t.start);
    for start in declared.chain(utilities) {
        report(
            rule,
            ctx,
            style,
            start,
            "mobile browser bars cover the bottom of a 100vh box",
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
            ("a { height: 100vh }", 1),
            ("a { height: 50% }", 0),
            ("a { height: calc(100vh - 4rem) }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(&RULE, &[("h-screen", 1), ("h-dvh", 0)]);
    }
}
