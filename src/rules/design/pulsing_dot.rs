use super::{report, resting_px};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP093",
    name: "Pulsing status dot",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MAX_PX: f32 = 16.0;
const FIX: &str = "hold the dot still and say the state in words";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for element in &style.markup.elements {
        let pulse = element
            .classes
            .iter()
            .find(|t| matches!(t.utility, "animate-pulse" | "animate-ping"));
        let is_small = |axis| resting_px(element, &["size", axis]).is_some_and(|px| px <= MAX_PX);
        let is_dot = element.has("rounded-full") && is_small("w") && is_small("h");
        if let Some(pulse) = pulse.filter(|_| is_dot) {
            let message = format!("{} keeps a small dot pulsing", pulse.text);
            report(rule, ctx, style, pulse.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_small_round_pulses_only() {
        assert_class_counts(
            &RULE,
            &[
                ("h-2 w-2 rounded-full animate-pulse", 1),
                ("size-3 rounded-full animate-ping", 1),
                ("h-12 w-12 rounded-full animate-pulse", 0),
                ("h-2 w-2 rounded animate-pulse", 0),
                ("h-2 w-2 rounded-full", 0),
            ],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                (
                    "<div class=\"size-4 rounded-full animate-pulse\">x</div>",
                    1,
                ),
                (
                    "<div class=\"size-5 rounded-full animate-pulse\">x</div>",
                    0,
                ),
                (
                    "<div class=\"w-2 h-12 rounded-full animate-pulse\">x</div>",
                    0,
                ),
                (
                    "<div class=\"w-12 h-2 rounded-full animate-pulse\">x</div>",
                    0,
                ),
            ],
        );
    }
}
