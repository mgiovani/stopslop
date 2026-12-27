use super::{is_gradient_utility, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP089",
    name: "Gradients everywhere",
    tier: Tier::B,
    langs: &[Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MAX_FILLS: usize = 2;
const FIX: &str = "keep one gradient and use flat fills elsewhere";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let elements = style.markup.elements.iter();
    let filled = elements.filter(|e| !e.has("bg-clip-text"));
    let mut fills = filled.filter_map(|e| e.resting().find(|t| is_gradient_utility(t.utility)));
    if let Some(extra) = fills.nth(MAX_FILLS) {
        let count = MAX_FILLS + 1 + fills.count();
        let message = format!("{count} elements in this file have a gradient fill");
        report(rule, ctx, style, extra.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_counts, lint};

    #[test]
    fn flags_the_third_gradient_once() {
        let fill = "<i className=\"bg-gradient-to-r from-sky-500\" />";
        for (times, count) in [(2, 0), (3, 1), (6, 1)] {
            let src = format!("const a = <p>{}</p>;\n", fill.repeat(times));
            assert_eq!(lint(&RULE, Lang::Tsx, &src).len(), count, "{times}");
        }
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <p><i className=\"bg-gradient-to-r bg-radial\" /><i className=\"bg-conic\" /></p>;", 0),
                ("const a = <p><i className=\"bg-linear-to-r\" /><i className=\"bg-radial\" /><i className=\"bg-conic\" /></p>;", 1),
                ("const a = <p><i className=\"bg-linear-to-r\" /><i className=\"bg-radial\" /><i className=\"hover:bg-conic\" /></p>;", 0),
                ("const a = <p><i className=\"bg-linear-to-r\" /><i className=\"bg-radial\" /><i className=\"bg-conic bg-clip-text\" /></p>;", 0),
            ],
        );
    }
}
