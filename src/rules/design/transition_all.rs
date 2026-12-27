use super::{first_in_lists, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP083",
    name: "Transition on every property",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const FIX: &str = "name what moves: transition-colors or transition-transform";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let is_all = |t: &ClassToken| matches!(t.utility, "transition-all" | "transition-[all]");
    for token in first_in_lists(style, is_all) {
        let message = format!("{} animates every property that changes", token.text);
        report(rule, ctx, style, token.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_only_the_catch_all_utility() {
        assert_class_counts(
            &RULE,
            &[
                ("p-4 transition-all duration-300", 1),
                ("md:transition-all", 1),
                ("transition", 0),
                ("transition-colors", 0),
            ],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[("<p class=\"transition-[all]\">x</p>", 1)],
        );
    }
}
