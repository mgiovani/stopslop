use super::{anchor, card::is_card, is_component, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Markup;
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

fn class_source<'a>(markup: &Markup<'a>, index: usize) -> &'a str {
    let element = &markup.elements[index];
    let class = element.attr("className").or_else(|| element.attr("class"));
    class.map_or("", |a| a.value)
}

// any icon or chart fills the same slot
fn outline<'m, 'a>(markup: &'m Markup<'a>, index: usize) -> impl Iterator<Item = &'a str> + 'm {
    markup.descendants(index).iter().map(|e| {
        let is_leaf = is_component(e) && e.end == e.open_end;
        if is_leaf {
            ""
        } else {
            e.tag
        }
    })
}

fn matches(markup: &Markup, a: usize, b: usize) -> bool {
    markup.elements[a].tag == markup.elements[b].tag
        && class_source(markup, a) == class_source(markup, b)
        && outline(markup, a).eq(outline(markup, b))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    let elements = &markup.elements;
    // cards already standing in a matching row
    let mut run = vec![0usize; elements.len()];
    for (i, element) in elements.iter().enumerate() {
        // a bare wrapper says nothing about its content
        if !is_card(element) || markup.texts_within(i).is_empty() {
            continue;
        }
        let before = element
            .previous
            .filter(|&p| is_card(&elements[p]) && matches(markup, p, i));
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
            CARD.repeat(3).replacen("div", "section", 2),
            format!("{CARD}{CARD}<div class=\"rounded-xl border p-6\"><form></form></div>"),
        ] {
            assert!(lint(&RULE, Lang::Html, &src).is_empty(), "{src}");
        }
        let mapped = "const a = <p>{x.map(i => <Card key={i}>{i}</Card>)}</p>;\n";
        assert!(lint(&RULE, Lang::Tsx, mapped).is_empty());
    }

    #[test]
    fn icons_may_differ_but_modules_props_and_branches_do_not_make_a_row() {
        let count = |body: &str| {
            let src = format!("const a = <main>{body}</main>;\n");
            lint(&RULE, Lang::Tsx, &src).len()
        };
        let stat = |icon: &str| format!("<Card><{icon} /><p>1</p></Card>");
        let stats = ["Users", "Clock", "Bell"].map(stat).concat();
        assert_eq!(count(&stats), 1);
        let forms = ["ProfileForm", "PasswordForm", "DangerZone"];
        assert_eq!(
            count(&forms.map(|f| format!("<Card><{f} /></Card>")).concat()),
            0
        );
        let modules = ["a", "b", "c"].map(|m| format!("<Card className={{styles.{m}}}>x</Card>"));
        assert_eq!(count(&modules.concat()), 0);
        assert_eq!(count("<L a={<Card />} b={<Card />} c={<Card />} />"), 0);
        assert_eq!(
            count("{x ? <Card>1</Card> : <Card>2</Card>}<Card>3</Card>"),
            0
        );
    }
}
