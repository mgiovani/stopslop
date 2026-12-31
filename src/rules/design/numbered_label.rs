use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP078",
    name: "Numbered section labels",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_LABELS: usize = 2;
const FIX: &str = "drop the numbers unless the order matters";

fn is_index_label(text: &str) -> bool {
    matches!(
        text.trim_end_matches(['.', '/']).as_bytes(),
        [b'0', b'1'..=b'9']
    )
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    // the label is all its element holds
    let is_alone = |i: usize| markup.texts_within(i).len() == 1;
    let mut labels = markup
        .texts
        .iter()
        .filter(|t| !t.is_dynamic && is_index_label(t.text) && t.owner.is_some_and(is_alone));
    let Some(first) = labels.next() else { return };
    let count = 1 + labels.count();
    if count >= MIN_LABELS {
        let message = format!(
            "{count} labels number the sections, starting at {}",
            first.text
        );
        report(rule, ctx, style, first.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    fn count(body: &str) -> usize {
        lint(&RULE, Lang::Html, &format!("<div>{body}</div>\n")).len()
    }

    #[test]
    fn flags_a_series_once() {
        assert_eq!(count("<b>01</b><h2>Plan</h2><b>02</b><h2>Build</h2>"), 1);
        assert_eq!(count("<b>01.</b><b>02.</b><b>03.</b>"), 1);
        assert_eq!(count("<b>01/</b><b>09/</b>"), 1);
    }

    #[test]
    fn single_labels_inline_numbers_and_plain_digits_stay_quiet() {
        assert_eq!(count("<b>01</b><h2>Plan</h2>"), 0);
        assert_eq!(count("<b>1</b><b>2</b><b>10</b><b>00</b>"), 0);
        assert_eq!(count("<p>01 <i>of</i></p><p>02 <i>of</i></p>"), 0);
    }
}
