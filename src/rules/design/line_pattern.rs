use super::purple_gradient::is_purple_blue;
use super::{call_args, is_mask, report};
use crate::color::colors_in;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP067",
    name: "Stripe or grid-line background",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const REPEATING: [&str; 3] = [
    "repeating-linear-gradient(",
    "repeating-radial-gradient(",
    "repeating-conic-gradient(",
];
// one hairline is a divider, two cross
const MIN_HAIRLINES: usize = 2;
const FIX: &str = "use a flat background";

fn is_hairline(args: &str) -> bool {
    args.contains("transparent")
        && args
            .split(|c: char| c.is_whitespace() || c == ',')
            .any(|t| t == "1px")
}

pub(crate) fn is_line_pattern(value: &str) -> bool {
    REPEATING.iter().any(|r| value.contains(r))
        || call_args(value, "linear-gradient")
            .filter(|a| is_hairline(a))
            .count()
            >= MIN_HAIRLINES
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks() {
        // purple-blue gradients already have an owner
        let found = block.iter().find(|d| {
            !is_mask(d)
                && is_line_pattern(&d.normalized)
                && !is_purple_blue(&colors_in(&d.normalized))
        });
        if let Some(d) = found {
            let message = format!("{} draws decorative stripes or grid lines", d.property);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::diagnostics_for as run;
    use super::*;

    fn css(value: &str) -> usize {
        run(
            &RULE,
            Lang::Css,
            &format!(".a {{ background-image: {value}; }}"),
        )
        .len()
    }

    #[test]
    fn flags_repeating_gradients_and_crossed_hairlines() {
        for hit in [
            "repeating-linear-gradient(-45deg, #f8f8f8, #f8f8f8 10px, #fff 10px, #fff 20px)",
            "-webkit-repeating-linear-gradient(0deg, red, blue 4px)",
            "repeating-radial-gradient(circle, red, blue 4px)",
            "repeating-conic-gradient(red 0 10deg, blue 0 20deg)",
            "REPEATING-LINEAR-GRADIENT(red, blue 4px)",
            "linear-gradient(to right, #eee 1px, transparent 1px), linear-gradient(#eee 1px, transparent 1px)",
        ] {
            assert_eq!(css(hit), 1, "{hit}");
        }
    }

    #[test]
    fn a_single_divider_and_plain_gradients_stay_quiet() {
        for miss in [
            "linear-gradient(#eee 1px, transparent 1px)",
            "red /* was repeating-linear-gradient(red, blue 4px) */",
            "linear-gradient(red, transparent), linear-gradient(blue, transparent)",
            "linear-gradient(#eee 11px, transparent 11px), linear-gradient(#eee 11px, transparent 11px)",
            "linear-gradient(#eee 1px, #fff 1px), linear-gradient(#eee 1px, #fff 1px)",
        ] {
            assert_eq!(css(miss), 0, "{miss}");
        }
    }

    #[test]
    fn masks_stay_quiet() {
        let mask =
            ".a { mask-image: repeating-linear-gradient(90deg, #000 0 4px, transparent 4px 8px); }";
        assert!(run(&RULE, Lang::Css, mask).is_empty());
    }

    #[test]
    fn purple_blue_stripes_belong_to_the_gradient_rule() {
        assert_eq!(css("repeating-linear-gradient(#667eea, #764ba2 4px)"), 0);
    }

    #[test]
    fn reports_a_block_once_and_reads_html() {
        let src = "<style>.a { background: -webkit-repeating-linear-gradient(red, blue 4px); background: repeating-linear-gradient(red, blue 4px); }</style>\n";
        assert_eq!(run(&RULE, Lang::Html, src).len(), 1);
    }
}
