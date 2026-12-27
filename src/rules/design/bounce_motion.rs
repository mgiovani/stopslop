use super::{
    call_args,
    motion::{is_animation, motion_named, Motion},
    report,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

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
const SETTLED: std::ops::RangeInclusive<f32> = -0.1..=1.1;

// y past 0..1 overshoots, then comes back
fn overshoots(curve: &str) -> bool {
    let points = curve
        .split(',')
        .filter_map(|n| n.trim().parse::<f32>().ok());
    points.skip(1).step_by(2).any(|y| !SETTLED.contains(&y))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in &style.decls {
        let value = &*d.normalized;
        let is_named = is_animation(&d.property) && motion_named(value) == Motion::Bounce;
        if is_named || call_args(value, "cubic-bezier").any(overshoots) {
            let message = format!("{}: {} bounces", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for list in style.class_lists() {
        if let Some(token) = list.iter().find(|t| t.utility == "animate-bounce") {
            let message = format!("{} bounces without end", token.text);
            report(rule, ctx, style, token.start, message, FIX, out);
        }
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
}
