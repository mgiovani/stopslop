use super::{findings::declared_or_classed, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Decl;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP113",
    name: "Justified text",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "align it to the start";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let is_declared = |d: &Decl| d.property == "text-align" && d.normalized.starts_with("justify");
    for (start, _) in declared_or_classed(style, is_declared, |t| t.utility == "text-justify") {
        let message = "justified text opens uneven gaps between words";
        report(rule, ctx, style, start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_declarations_and_utilities() {
        let cases = [
            ("p { text-align: justify }", 1),
            ("p { text-align: left }", 0),
            ("p { justify-content: center }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(&RULE, &[("text-justify", 1), ("justify-between", 0)]);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(&RULE, Lang::Css, &[("p { text-align: justify-all }", 1)]);
        assert_counts(
            &RULE,
            Lang::Html,
            &[("<p class=\"md:text-justify\">x</p>", 1)],
        );
    }
}
