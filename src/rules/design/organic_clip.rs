use super::{call_args, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP098",
    name: "Hand-drawn clip path",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_VERTICES: usize = 10;
const FIX: &str = "use a real image or mask for an organic edge";

fn vertices(polygon: &str) -> Vec<(&str, &str)> {
    let points = polygon.split(',').filter_map(|p| {
        let mut axes = p.split_whitespace();
        Some((axes.next()?, axes.next()?))
    });
    points.collect()
}

// notches and steps turn at right angles
fn is_stepped(points: &[(&str, &str)]) -> bool {
    points
        .windows(2)
        .all(|w| w[0].0 == w[1].0 || w[0].1 == w[1].1)
}

fn is_organic(polygon: &str) -> bool {
    let points = vertices(polygon);
    points.len() >= MIN_VERTICES && !is_stepped(&points)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in style.decls.iter().filter(|d| d.property == "clip-path") {
        if call_args(&d.normalized, "polygon").any(is_organic) {
            let message = "a many-sided polygon() stands in for a drawn edge";
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    fn count(points: &[&str]) -> usize {
        let src = format!("a {{ clip-path: polygon({}) }}", points.join(", "));
        lint(&RULE, Lang::Css, &src).len()
    }

    #[test]
    fn flags_ragged_outlines_only() {
        let ragged = [
            "0 3%",
            "9% 0",
            "21% 4%",
            "38% 1%",
            "55% 5%",
            "71% 2%",
            "88% 4%",
            "100% 0",
            "100% 100%",
            "0 100%",
        ];
        assert_eq!(count(&ragged), 1);
        assert_eq!(count(&ragged[..9]), 0);
        let steps = [
            "0 0",
            "50% 0",
            "50% 10%",
            "60% 10%",
            "60% 20%",
            "70% 20%",
            "70% 30%",
            "100% 30%",
            "100% 100%",
            "0 100%",
        ];
        assert_eq!(count(&steps), 0);
    }
}
