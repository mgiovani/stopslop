use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::registry::RuleDef;
use crate::rules::rhetoric::fragmentation::split_sentences;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP058",
    name: "High connective density",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En],
    default_on: false,
    path_gated: false,
    check,
};

// Bao et al. (https://arxiv.org/abs/2505.12218, Table 4) give examples of basic
// connectives. We approximate them with English coordinating conjunctions.
const CONNECTIVES: &[&str] = &["for", "and", "nor", "but", "or", "yet", "so"];

// Local corpus thresholds for Bao et al.'s frequency measure (Table 7).
// Requiring a second dense paragraph lets a single extended comparison pass.
const MIN_WORDS: usize = 50;
const MIN_SENTENCES: usize = 3;
const MIN_PERCENT: usize = 10;

fn dense(text: &str) -> bool {
    let mut words = 0usize;
    let mut connectives = 0usize;
    for token in text.split_whitespace() {
        words += 1;
        let word = token.trim_matches(|c: char| c.is_ascii_punctuation());
        if CONNECTIVES.iter().any(|w| w.eq_ignore_ascii_case(word)) {
            connectives += 1;
        }
    }
    words >= MIN_WORDS
        && connectives * 100 >= words * MIN_PERCENT
        && split_sentences(text).len() >= MIN_SENTENCES
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    let mut blocks = doc.paragraph_blocks().iter().filter(|b| dense(&b.text));
    let Some(first) = blocks.next() else { return };
    if blocks.next().is_some() {
        let (line, col) = doc.line_col(first.first_byte);
        out.push(Diagnostic::at(
            rule,
            ctx,
            line,
            col,
            format!(
                "connectives account for at least {MIN_PERCENT}% of words in multiple paragraphs"
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::prose::ProseDoc;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        let doc = ProseDoc::parse(src);
        let ctx = LintContext {
            display_path: "test.md".to_string(),
            source: src,
            index: None,
            lang: Lang::Md,
            comments: &doc.comments,
            strings: &[],
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: Some(&doc),
            image: None,
            style: None,
            natlangs: crate::lang::ALL_NATLANGS,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    fn at_threshold() -> String {
        format!("For one. Yes, and two. {} or yet but.", "word ".repeat(42))
    }

    #[test]
    fn requires_both_density_and_enough_prose() {
        let text = at_threshold();
        assert!(dense(&text));
        assert!(!dense(&format!("{text} Another.")));
        assert!(!dense(&text.replacen("word ", "", 1)));
        assert!(!dense(&text.replace("one.", "one")));
        assert!(!dense(&text.replace("and", "sand")));
    }

    #[test]
    fn lists_and_fences_do_not_supply_a_second_paragraph() {
        let p = at_threshold();
        let src = format!("{p}\n\n- {p}\n\n```\n{p}\n```");
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn reports_once_at_first_dense_paragraph() {
        let p = at_threshold();
        let src = format!("Short lead.\n\n{p}\n\nA pause.\n\n{p}\n\n{p}");
        let hits = diagnostics_for(&src);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].line, hits[0].col), (3, 1));
    }
}
