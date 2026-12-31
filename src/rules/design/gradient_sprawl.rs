use super::{
    is_gradient_utility,
    motion::{motion_named, Motion},
    report,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;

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

fn shows_loading(element: &Element) -> bool {
    element.resting().any(|t| {
        let motion = t.utility.strip_prefix("animate-");
        motion.is_some_and(|name| motion_named(name) == Motion::Loading)
    })
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let elements = style.markup.elements.iter();
    let filled = elements.filter(|e| !e.has("bg-clip-text") && !shows_loading(e));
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
        for (motion, count) in [("animate-shimmer", 0), ("animate-pulse", 1)] {
            let row = format!("<i className=\"bg-gradient-to-r {motion}\" />").repeat(3);
            let src = format!("const a = <p>{row}</p>;\n");
            assert_eq!(lint(&RULE, Lang::Tsx, &src).len(), count, "{motion}");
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
