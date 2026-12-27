use super::{anchor, card::is_card, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP074",
    name: "Row of identical cards",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_ROW: usize = 3;
const FIX: &str = "map over data, or give the items different weight";

fn look<'e, 'a>(element: &'e Element<'a>) -> (&'a str, impl Iterator<Item = &'a str> + 'e) {
    (element.tag, element.classes.iter().map(|t| t.text))
}

fn matches(a: &Element, b: &Element) -> bool {
    let ((tag_a, classes_a), (tag_b, classes_b)) = (look(a), look(b));
    tag_a == tag_b && classes_a.eq(classes_b)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let elements = &style.markup.elements;
    // cards already standing in a matching row
    let mut run = vec![0usize; elements.len()];
    for (i, element) in elements.iter().enumerate() {
        if !is_card(element) {
            continue;
        }
        let before = element
            .previous
            .filter(|&p| is_card(&elements[p]) && matches(&elements[p], element));
        run[i] = 1 + before.map_or(0, |p| run[p]);
        if run[i] == MIN_ROW {
            let message = format!("{MIN_ROW} cards in a row share the same markup and classes");
            report(rule, ctx, style, anchor(element), message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{flagged_lines, lint};

    const CARD: &str = "<div class=\"rounded-xl border p-6\">x</div>\n";

    #[test]
    fn the_third_identical_card_is_flagged_once() {
        let src = format!("<section>\n{}</section>\n", CARD.repeat(5));
        assert_eq!(flagged_lines(&RULE, Lang::Html, &src), [4]);
        let src = "const a = <p><Card>1</Card><Card>2</Card><Card>3</Card></p>;\n";
        assert_eq!(lint(&RULE, Lang::Tsx, src).len(), 1);
    }

    #[test]
    fn pairs_mixed_rows_and_mapped_cards_stay_quiet() {
        let other = "<div class=\"rounded-xl border p-8\">x</div>\n";
        for src in [
            CARD.repeat(2),
            format!("{CARD}{CARD}{other}{CARD}"),
            "<li class=\"p-6\">x</li>".repeat(4),
        ] {
            assert!(lint(&RULE, Lang::Html, &src).is_empty(), "{src}");
        }
        let mapped = "const a = <p>{x.map(i => <Card key={i}>{i}</Card>)}</p>;\n";
        assert!(lint(&RULE, Lang::Tsx, mapped).is_empty());
    }
}
