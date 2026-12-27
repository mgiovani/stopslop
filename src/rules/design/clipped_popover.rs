use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP080",
    name: "Popover clipped by its container",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const OUTSIDE: [&str; 4] = ["top-full", "bottom-full", "left-full", "right-full"];
const FIX: &str = "move it out of the clipping box or let overflow show";

fn hangs_outside(element: &Element) -> bool {
    element.has("absolute") && OUTSIDE.iter().any(|edge| element.has(edge))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, element) in markup.elements.iter().enumerate() {
        if !hangs_outside(element) {
            continue;
        }
        let clip = markup.ancestors(i).find_map(|a| {
            a.resting()
                .find(|t| matches!(t.utility, "overflow-hidden" | "overflow-clip"))
        });
        if let Some(clip) = clip {
            let line = style.line_col(clip.start).0;
            let message = format!(
                "this layer opens outside a box that {} clips on line {line}",
                clip.text
            );
            report(rule, ctx, style, element.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    fn count(outer: &str, inner: &str) -> usize {
        let src = format!("<div class=\"{outer}\"><p class=\"{inner}\">x</p></div>\n");
        lint(&RULE, Lang::Html, &src).len()
    }

    #[test]
    fn flags_a_layer_placed_past_a_clipped_edge() {
        assert_eq!(count("relative overflow-hidden", "absolute top-full"), 1);
        for edge in ["bottom-full", "left-full", "right-full"] {
            let layer = format!("absolute {edge}");
            assert_eq!(count("overflow-hidden", &layer), 1, "{edge}");
        }
        assert_eq!(count("overflow-clip", "absolute top-full"), 1);
        assert_eq!(count("overflow-hidden", "top-full"), 0);
        assert_eq!(count("relative", "absolute top-full"), 0);
        assert_eq!(count("relative overflow-hidden", "absolute top-0"), 0);
        assert_eq!(count("md:overflow-hidden", "absolute top-full"), 0);
    }

    #[test]
    fn a_distant_ancestor_clips_too() {
        let src = "<div class=\"overflow-hidden\"><div><p class=\"absolute top-full\">x</p></div></div>\n";
        assert_eq!(lint(&RULE, Lang::Html, src).len(), 1);
    }
}
