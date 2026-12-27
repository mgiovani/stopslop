use super::{
    card::{card_nesting, Nesting},
    report,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP079",
    name: "Text repeated inside one card",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_REPEATS: usize = 3;
const MIN_CHARS: usize = 4;
const FIX: &str = "say it once, where the reader needs it";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    // the outer card covers the inner one's texts
    let outermost = |n: &Nesting| n.is_card && n.outer.is_none();
    let nesting = card_nesting(markup);
    for (i, _) in nesting.iter().enumerate().filter(|(_, n)| outermost(n)) {
        let mut labels: Vec<_> = markup
            .texts_within(i)
            .iter()
            .filter(|t| !t.is_dynamic && t.text.chars().count() >= MIN_CHARS)
            .filter(|t| t.text.contains(char::is_alphabetic))
            // a fragment beside an expression is no label
            .filter(|t| t.owner.is_some_and(|o| markup.texts_within(o).len() == 1))
            .collect();
        labels.sort_by_key(|t| (t.text, t.start));
        let repeated = labels
            .chunk_by(|a, b| a.text == b.text)
            .find(|run| run.len() >= MIN_REPEATS);
        if let Some(run) = repeated {
            let message = format!(
                "\"{}\" appears {} times in one card",
                run[0].text,
                run.len()
            );
            report(rule, ctx, style, run[1].start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    fn count(body: &str) -> usize {
        let src = format!("const a = <Card>{body}</Card>;\n");
        lint(&RULE, Lang::Tsx, &src).len()
    }

    #[test]
    fn flags_a_label_written_three_times() {
        assert_eq!(count("<b>Active</b><i>Active</i><p>Active</p>"), 1);
    }

    #[test]
    fn pairs_numbers_short_words_and_expressions_stay_quiet() {
        assert_eq!(count("<b>Active</b><i>Active</i>"), 0);
        assert_eq!(count("<b>2024</b><i>2024</i><p>2024</p>"), 0);
        assert_eq!(count("<b>Yes</b><i>Yes</i><p>Yes</p>"), 0);
        assert_eq!(count("<b>{name}</b><i>{name}</i><p>{name}</p>"), 0);
        assert_eq!(count("<b>{a} days</b><i>{b} days</i><p>{c} days</p>"), 0);
        let loose = "<p><b>Active</b><i>Active</i><u>Active</u></p>\n";
        assert!(lint(&RULE, Lang::Html, loose).is_empty());
    }

    #[test]
    fn nested_cards_report_once_and_length_counts_characters() {
        let nested = "<Card><b>Open</b><i>Open</i><p>Open</p></Card>";
        assert_eq!(count(nested), 1);
        assert_eq!(count("<b>N\u{e3}o</b><i>N\u{e3}o</i><p>N\u{e3}o</p>"), 0);
    }
}
