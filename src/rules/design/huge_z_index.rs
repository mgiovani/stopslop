use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP122",
    name: "Arbitrary huge z-index",
    tier: Tier::B,
    langs: &[Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

// the stock toast sits at 100
const MAX_LAYER: u32 = 100;
const FIX: &str = "name a few layers and give each a small number";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for token in style.class_lists().flatten() {
        let layer = token
            .utility
            .strip_prefix("z-[")
            .and_then(|z| z.strip_suffix(']'));
        if layer.is_some_and(|z| z.parse::<u32>().is_ok_and(|z| z > MAX_LAYER)) {
            let message = format!("{} tries to outbid every layer", token.text);
            report(rule, ctx, style, token.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_counts, lint};

    #[test]
    fn flags_layers_far_above_the_scale() {
        for (class, count) in [("z-[101]", 1), ("z-[9999]", 1), ("z-[60]", 0), ("z-50", 0)] {
            let src = format!("const a = <p className=\"{class}\" />;\n");
            assert_eq!(lint(&RULE, Lang::Tsx, &src).len(), count, "{class}");
        }
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <p className=\"z-[100]\" />;", 0),
                ("const a = <p className=\"z-[101]\" />;", 1),
                ("const a = <p className=\"z-[9999]\" />;", 1),
            ],
        );
    }
}
