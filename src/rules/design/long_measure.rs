use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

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
    for d in style.decls.iter().filter(|d| d.property == "max-width") {
        if is_wide(&d.normalized) {
            let message = format!("{}: {} runs past 80 characters a line", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for token in style.class_lists().flatten() {
        let arbitrary = token.utility.strip_prefix("max-w-[");
        if arbitrary.is_some_and(|v| is_wide(v.trim_end_matches(']'))) {
            let message = format!("{} runs past 80 characters a line", token.text);
            report(rule, ctx, style, token.start, message, FIX, out);
        }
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
}
