use super::{findings::declared_or_classed, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{ClassToken, Decl};

pub static RULE: RuleDef = RuleDef {
    code: "SLOP114",
    name: "Lines too long to read",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MAX_CH: f32 = 80.0;
const FIX: &str = "cap the text at 65ch to 75ch";

fn is_wide(width: &str) -> bool {
    let ch = width.trim().strip_suffix("ch");
    ch.is_some_and(|n| n.parse::<f32>().is_ok_and(|n| n > MAX_CH))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let is_declared = |d: &Decl| d.property == "max-width" && is_wide(&d.normalized);
    let is_classed = |t: &ClassToken| {
        let arbitrary = t.utility.strip_prefix("max-w-[");
        arbitrary.is_some_and(|v| is_wide(v.trim_end_matches(']')))
    };
    for (start, subject) in declared_or_classed(style, is_declared, is_classed) {
        let message = format!("{subject} runs past {MAX_CH} characters a line");
        report(rule, ctx, style, start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_only_ch_widths_past_the_cap() {
        let cases = [
            ("p { max-width: 95ch }", 1),
            ("p { max-width: 70ch }", 0),
            ("p { max-width: 1200px }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(
            &RULE,
            &[("max-w-[90ch]", 1), ("max-w-[65ch]", 0), ("max-w-prose", 0)],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("p { max-width: 81ch }", 1),
                ("p { max-width: 80ch }", 0),
                ("p { width: 95ch }", 0),
            ],
        );
    }
}
