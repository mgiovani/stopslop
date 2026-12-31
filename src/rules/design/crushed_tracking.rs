use super::{findings::declared_or_classed, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{ClassToken, Decl};

pub static RULE: RuleDef = RuleDef {
    code: "SLOP110",
    name: "Crushed letter spacing",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_EM: f32 = -0.05;
const FIX: &str = "keep letter spacing at -0.03em or looser";

fn is_crushed(spacing: &str) -> bool {
    let em = spacing.trim().strip_suffix("em");
    em.is_some_and(|n| n.parse::<f32>().is_ok_and(|n| n < MIN_EM))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let is_declared = |d: &Decl| d.property == "letter-spacing" && is_crushed(&d.normalized);
    let is_classed = |t: &ClassToken| {
        let arbitrary = t.utility.strip_prefix("tracking-[");
        arbitrary.is_some_and(|v| is_crushed(v.trim_end_matches(']')))
    };
    for (start, subject) in declared_or_classed(style, is_declared, is_classed) {
        let message = format!("{subject} makes letters touch");
        report(rule, ctx, style, start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_spacing_below_the_floor() {
        let cases = [
            ("a { letter-spacing: -0.08em }", 1),
            ("a { letter-spacing: -.05em }", 0),
            ("a { letter-spacing: -1px }", 0),
            ("a { letter-spacing: 0.1em }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(
            &RULE,
            &[
                ("tracking-[-0.07em]", 1),
                ("tracking-[-0.02em]", 0),
                ("tracking-tighter", 0),
            ],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("p { letter-spacing: -0.051em }", 1),
                ("p { letter-spacing: -0.05em }", 0),
            ],
        );
    }
}
