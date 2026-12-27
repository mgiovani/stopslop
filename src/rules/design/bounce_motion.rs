use super::{
    first_in_lists,
    motion::{is_animation, motion_named, overshoots, Motion},
    report,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Decl;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP094",
    name: "Bouncing motion",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "ease out and stop: cubic-bezier(0.2, 0, 0, 1)";

fn bounces(d: &Decl) -> bool {
    let is_named = is_animation(&d.property) && motion_named(&d.normalized) == Motion::Bounce;
    is_named || overshoots(&d.normalized)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let bouncing = style.blocks().filter_map(|b| b.iter().find(|d| bounces(d)));
    for d in bouncing {
        let message = format!("{}: {} bounces", d.property, d.value);
        report(rule, ctx, style, d.start, message, FIX, out);
    }
    for token in first_in_lists(style, |t| t.utility == "animate-bounce") {
        let message = format!("{} bounces without end", token.text);
        report(rule, ctx, style, token.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_overshoot_curves_and_named_bounces() {
        let cases = [
            (
                "a { transition: top 1s cubic-bezier(0.68, -0.55, 0.27, 1.55) }",
                1,
            ),
            ("a { animation: bounce-in 1s }", 1),
            ("a { transition: top 1s cubic-bezier(0.4, 0, 0.2, 1) }", 0),
            ("a { animation: fade 1s }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(&RULE, &[("animate-bounce", 1), ("animate-spin", 0)]);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { transition: top 1s cubic-bezier(0.3, 1.4, 0.6, 1) }", 1),
                (
                    "a { transition: top 1s cubic-bezier(0.3, -0.4, 0.6, 1) }",
                    1,
                ),
                (
                    "a { transition: top 1s cubic-bezier(0.3, 1.05, 0.6, 1) }",
                    0,
                ),
            ],
        );
    }
}
