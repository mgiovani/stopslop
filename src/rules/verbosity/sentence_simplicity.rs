use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::registry::RuleDef;
use crate::rules::rhetoric::fragmentation;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP059",
    name: "Sentence simplicity",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En],
    default_on: false,
    path_gated: false,
    check,
};

const MIN_STATEMENTS: usize = 15;
const MAX_MARKED_PERCENT: usize = 10;
// Exclude the short fragments already handled by SLOP030.
const MIN_WORDS: usize = 6;

static SUBORDINATOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:after|although|because|before|unless|whereas|when|whenever|where|wherever|while|if|since|though|whether|who|whom|whose|which|that)(?-u:\b)").unwrap()
});

// Missing English markers mean nothing in another language. `is`, `in`, `it` and `was` stay out
// because German and Dutch spell them the same way.
static ENGLISH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:the|and|of|from|they|this|are|with)(?-u:\b)").unwrap()
});

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    if doc.words < MIN_STATEMENTS * MIN_WORDS {
        return;
    }
    let mut first = None;
    let mut total = 0usize;
    let mut english = 0usize;
    let mut marked = 0usize;
    for block in doc.paragraph_blocks() {
        if block.text.starts_with('>') {
            continue;
        }
        for sentence in fragmentation::split_sentences(&block.text) {
            if !sentence.ends_with('.') || fragmentation::word_count(sentence) < MIN_WORDS {
                continue;
            }
            first.get_or_insert(block.first_byte);
            total += 1;
            english += usize::from(ENGLISH.is_match(sentence));
            marked += usize::from(SUBORDINATOR.is_match(sentence));
        }
    }
    if total < MIN_STATEMENTS || english * 2 < total || marked * 100 > total * MAX_MARKED_PERCENT {
        return;
    }
    let (line, col) = doc.line_col(first.unwrap());
    out.push(Diagnostic::at(
        rule,
        ctx,
        line,
        col,
        format!("few subordinate clause markers ({marked} of {total} statements)"),
    ));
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

    const SIMPLE: &str = "The train left on platform seven. ";
    const MARKED: &str = "When the train left, we saw that the bridge was clear. ";

    #[test]
    fn counts_marked_statements_once_at_the_limit() {
        let src = format!("# Schedule\n\n{}{}", SIMPLE.repeat(18), MARKED.repeat(2));
        let hits = diagnostics_for(&src);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 3);
        assert!(hits[0].message.contains("2 of 20"));
        assert!(diagnostics_for(&format!("{src}{MARKED}")).is_empty());
    }

    #[test]
    fn requires_enough_complete_statements() {
        let src = SIMPLE.repeat(14);
        assert_eq!(diagnostics_for(&format!("{src}{SIMPLE}")).len(), 1);
        for extra in [
            "The train left at noon.",
            "Did the train leave at noon?",
            "The train left at noon yesterday",
            "\n\n- The train left at noon yesterday.",
            "\n\n> The train left at noon yesterday.",
            "\n\n~~~\nThe train left at noon yesterday.\n~~~",
        ] {
            assert!(
                diagnostics_for(&format!("{src}{extra}")).is_empty(),
                "{extra}"
            );
        }
    }

    #[test]
    fn requires_english_even_in_the_default_union() {
        let pt = "O trem saiu da estação às oito horas. ".repeat(15);
        for other in [
            &pt,
            &"Der Zug stand in der Halle am Morgen. ".repeat(15),
            &"De trein is vandaag in het station gebleven. ".repeat(15),
        ] {
            assert!(diagnostics_for(other).is_empty(), "{other}");
        }
        assert!(diagnostics_for(&format!("{pt}{}", SIMPLE.repeat(14))).is_empty());
    }
}
