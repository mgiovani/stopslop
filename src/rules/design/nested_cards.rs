use super::{anchor, card::is_card, hue_utility, palette_sprawl::HUES, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP073",
    name: "Nested cards",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const FIX: &str = "separate the inner block with spacing or a divider";

// a tinted box is a message
fn is_notice(element: &Element) -> bool {
    element.resting().any(|t| {
        hue_utility(t.utility).is_some_and(|(prefix, hue)| prefix == "bg" && HUES.contains(&hue))
    })
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let mut reported = None;
    for (i, inner) in style.markup.elements.iter().enumerate() {
        if !is_card(inner) || is_notice(inner) {
            continue;
        }
        let outer = style.markup.ancestors(i).find(|e| is_card(e));
        // one finding per outer card
        if let Some(outer) = outer.filter(|o| reported != Some(o.start)) {
            reported = Some(outer.start);
            let line = style.line_col(outer.start).0;
            let message = format!("a card sits inside the card on line {line}");
            report(rule, ctx, style, anchor(inner), message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{flagged_lines, lint};

    #[test]
    fn flags_each_outer_card_once() {
        let src = "<div class=\"rounded-lg border p-4\">\n<div>\n<div class=\"rounded border p-3\">a</div>\n<div class=\"rounded border p-3\">b</div>\n</div>\n</div>\n";
        assert_eq!(flagged_lines(&RULE, Lang::Html, src), [3]);
        let src = "const a = <Card>\n<Card>x</Card>\n</Card>;\n";
        assert_eq!(flagged_lines(&RULE, Lang::Tsx, src), [2]);
    }

    #[test]
    fn siblings_notices_and_plain_boxes_stay_quiet() {
        for src in [
            "<div class=\"rounded border p-4\">a</div><div class=\"rounded border p-4\">b</div>",
            "<div class=\"rounded border p-4\"><p class=\"rounded border p-4 bg-red-50\">x</p></div>",
            "<div class=\"rounded border p-4\"><button class=\"rounded border p-4\">x</button></div>",
        ] {
            assert!(lint(&RULE, Lang::Html, src).is_empty(), "{src}");
        }
    }
}
