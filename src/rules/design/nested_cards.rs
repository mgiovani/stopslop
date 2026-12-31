use super::{anchor, card::card_nesting, hue_utility, palette_sprawl::HUES, report};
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

const NOTICE_TOKENS: [&str; 5] = ["destructive", "error", "info", "success", "warning"];

// a tinted box is a message
fn is_notice(element: &Element) -> bool {
    let is_tint = |u: &str| {
        let token = u.strip_prefix("bg-").and_then(|t| t.split('/').next());
        token.is_some_and(|t| NOTICE_TOKENS.contains(&t))
            || hue_utility(u).is_some_and(|(prefix, hue)| prefix == "bg" && HUES.contains(&hue))
    };
    let role = element.attr("role").map_or("", |a| a.value);
    matches!(role, "alert" | "status") || element.resting().any(|t| is_tint(t.utility))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let elements = &style.markup.elements;
    let nesting = card_nesting(&style.markup);
    let mut reported = vec![false; elements.len()];
    for (inner, card) in elements.iter().zip(&nesting) {
        let Some(outer) = card.outer.filter(|_| card.is_card && !is_notice(inner)) else {
            continue;
        };
        if !std::mem::replace(&mut reported[outer], true) {
            let line = style.line_col(elements[outer].start).0;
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

    #[test]
    fn an_outer_card_is_reported_once_across_deeper_nesting() {
        let c = "<div class=\"rounded border p-4\">";
        let src = format!("{c}\n{c}\n{c}a</div>\n</div>\n{c}b</div>\n</div>\n");
        assert_eq!(flagged_lines(&RULE, Lang::Html, &src), [2, 3]);
    }

    #[test]
    fn neutral_fills_and_hued_text_are_still_cards() {
        for extra in ["bg-gray-50", "text-red-600"] {
            let card = "<div class=\"rounded border p-4";
            let src = format!("{card}\">{card} {extra}\">x</div></div>");
            assert_eq!(lint(&RULE, Lang::Html, &src).len(), 1, "{extra}");
        }
    }

    #[test]
    fn layers_props_flat_cards_and_token_notices_stay_quiet() {
        for inner in [
            "<PopoverContent className=\"rounded-md border p-4\">x</PopoverContent>",
            "<PopoverContent><div className=\"rounded-md border p-4\">x</div></PopoverContent>",
            "<Tip text={<div className=\"rounded-md border p-4\">x</div>} />",
            "<div className=\"absolute rounded-md border p-4\">x</div>",
            "<dialog className=\"rounded-md border p-4\">x</dialog>",
            "<div role=\"dialog\" className=\"rounded-md border p-4\">x</div>",
            "<div popover=\"auto\" className=\"rounded-md border p-4\">x</div>",
            "<Card className=\"border-0 p-0 shadow-none\">x</Card>",
            "<div className=\"rounded-md border bg-destructive/10 p-4\">x</div>",
            "<div role=\"alert\" className=\"rounded-md border p-4\">x</div>",
        ] {
            let src = format!("const a = <Card>{inner}</Card>;\n");
            assert!(lint(&RULE, Lang::Tsx, &src).is_empty(), "{inner}");
        }
        let content = "const a = <Card><CardContent><Card>x</Card></CardContent></Card>;\n";
        assert_eq!(lint(&RULE, Lang::Tsx, content).len(), 1);
    }

    #[test]
    fn the_finding_points_at_the_class_list() {
        let card = "class=\"rounded border p-4\"";
        let src = format!("<div {card}>\n<div\n  {card}>a</div>\n</div>\n");
        let found = lint(&RULE, Lang::Html, &src);
        assert_eq!((found[0].line, found[0].col), (3, 10));
    }
}
