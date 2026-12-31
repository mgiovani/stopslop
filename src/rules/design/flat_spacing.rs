use super::{report, utility_px};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP102",
    name: "One spacing value everywhere",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const PREFIXES: [&str; 19] = [
    "p", "px", "py", "pt", "pr", "pb", "pl", "m", "mx", "my", "mt", "mr", "mb", "ml", "gap",
    "space-x", "space-y", "gap-x", "gap-y",
];
const MIN_VALUES: usize = 10;
const MAX_DISTINCT: usize = 3;
const MIN_SHARE: f32 = 0.6;
const FIX: &str = "space related items tighter than sections";

fn spacing(token: &ClassToken) -> Option<f32> {
    let px = PREFIXES.iter().find_map(|p| utility_px(token.utility, p));
    px.filter(|px| *px > 0.0)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let mut values: Vec<(f32, usize)> = style
        .class_lists()
        .flatten()
        .filter_map(|t| Some((spacing(t)?, t.start)))
        .collect();
    values.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let runs = || values.chunk_by(|a, b| a.0 == b.0);
    let Some(widest) = runs().max_by_key(|run| run.len()) else {
        return;
    };
    let share = widest.len() as f32 / values.len() as f32;
    if values.len() >= MIN_VALUES && runs().count() <= MAX_DISTINCT && share > MIN_SHARE {
        let (px, first) = widest[0];
        let message = format!(
            "{} of {} spacing values are {px}px",
            widest.len(),
            values.len()
        );
        report(rule, ctx, style, first, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn needs_many_values_and_one_that_dominates() {
        let same = "p-4 m-4 gap-4 px-4 py-4 mx-4 my-4 pt-4 pb-4";
        assert_class_counts(
            &RULE,
            &[
                (&format!("{same} mt-2"), 1),
                (same, 0),
                (&format!("{same} mt-1 mb-2 ml-3"), 0),
                ("p-4 m-4 gap-4 px-4 py-4 mx-2 my-2 pt-2 pb-2 mt-2", 0),
            ],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<div class=\"p-4 m-4 gap-4 px-4 py-4 mx-4 my-4 mt-2 mb-2 ml-1\">x</div>", 1),
                ("<div class=\"p-4 m-4 gap-4 px-4 py-4 mx-4 my-2 mt-2 mb-2 ml-2\">x</div>", 0),
                ("<div class=\"p-4 m-4 gap-4 px-4 py-4 mx-4 my-4 pt-4 pb-4 mt-0\">x</div>", 0),
                ("<div class=\"gap-x-4 gap-x-4 gap-x-4 gap-x-4 gap-x-4 gap-x-4 gap-x-4 gap-x-4 gap-x-4 gap-x-4\">x</div>", 1),
            ],
        );
    }
}
