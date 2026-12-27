use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP109",
    name: "Long text in capitals",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_CHARS: usize = 80;
const FIX: &str = "keep capitals for short labels";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, element) in markup.elements.iter().enumerate() {
        let caps = element.resting().find(|t| t.utility == "uppercase");
        let longest = markup.own_texts(i).filter(|t| !t.is_dynamic);
        let longest = longest.map(|t| t.text.chars().count()).max();
        let long = longest.filter(|chars| *chars >= MIN_CHARS);
        if let Some((caps, chars)) = caps.zip(long) {
            let message = format!("{chars} characters in capitals are slow to read");
            report(rule, ctx, style, caps.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    #[test]
    fn flags_paragraphs_not_labels() {
        for (class, words, count) in [
            ("uppercase", 20, 1),
            ("uppercase", 2, 0),
            ("text-sm", 20, 0),
            ("hover:uppercase", 20, 0),
        ] {
            let src = format!("<p class=\"{class}\">{}</p>\n", "tide ".repeat(words));
            assert_eq!(
                lint(&RULE, Lang::Html, &src).len(),
                count,
                "{class} {words}"
            );
        }
    }
}
