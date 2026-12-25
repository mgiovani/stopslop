use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, PROSE_LANGS};
use crate::prose::hits::earliest_qualifying;
use crate::prose::Block;
use crate::registry::RuleDef;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP030",
    name: "Dramatic fragmentation / robotic rhythm",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

static STOCK_FRAGMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:that'?s it|that'?s the whole thing|simple as that|full stop|period|end of story)[.!]?$")
        .unwrap()
});
const STOCK_FRAGMENT_WORDS: usize = 4;

const RHYTHM_SPREAD: usize = 2;

// pronouns stay in: that repetition is anaphora
const OPENER_FUNCTION_WORDS: &[&str] = &[
    // English
    "the", "a", "an", "in", "on", "at", "of", "to", "for", "by", "with", "from", "as", "into",
    "over", "under", "i", "if", // Portuguese
    "o", "a", "os", "as", "um", "uma", "uns", "umas", "em", "no", "na", "nos", "nas", "de", "do",
    "da", "dos", "das", "ao", "à", "aos", "às", "com", "por", "para", "pelo", "pela", "pelos",
    "pelas", "sem", "sob", "sobre", "entre",
];

fn is_lone_initial(s: &str) -> bool {
    let t = s.trim();
    let core = t.strip_suffix('.').unwrap_or(t);
    let mut chars = core.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if c.is_alphabetic())
}

fn is_dialogue_turn(s: &str) -> bool {
    s.trim_start().starts_with(['—', '–'])
}

// language-neutral: abbreviation periods never end sentences
const ABBREVIATIONS: &[&str] = &[
    // no stays out: it ends ordinary sentences
    "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc", "approx", "inc", "corp", "ltd",
    "co", "fig", "e.g", "e.g.", "i.e", "i.e.", "cf", "al", "sra", "srta", "dra", "profa", "eng",
    "séc", "sec", "a.c", "d.c", "p.ex", "pág", "ed", "ex", "nº",
];

fn preceding_token(text: &str, i: usize) -> &str {
    let start = text[..i].rfind(char::is_whitespace).map_or(0, |p| {
        p + text[p..].chars().next().map_or(1, char::len_utf8)
    });
    text[start..i].trim_start_matches(|c: char| !c.is_alphanumeric())
}

const LONGEST_ABBREVIATION: usize = 6;

fn is_abbreviation(token: &str) -> bool {
    (1..=LONGEST_ABBREVIATION).contains(&token.len())
        && ABBREVIATIONS.contains(&token.to_lowercase().as_str())
}

pub(crate) fn split_sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if matches!(bytes[i], b'.' | b'!' | b'?') {
            let mut j = i + 1;
            while j < bytes.len() && matches!(bytes[j], b'.' | b'!' | b'?') {
                j += 1;
            }
            let at_boundary = j >= bytes.len() || bytes[j] == b' ' || bytes[j] == b'\t';
            let after_abbreviation =
                bytes[i] == b'.' && j == i + 1 && is_abbreviation(preceding_token(text, i));
            if at_boundary && !after_abbreviation {
                let sentence = text[start..j].trim();
                if !sentence.is_empty() {
                    out.push(sentence);
                }
                start = j;
            }
            i = j;
            continue;
        }
        i += 1;
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

pub(crate) fn word_count(s: &str) -> usize {
    s.split_whitespace().count()
}

// sentences of a block with word counts
pub(crate) fn sentences(block: &Block) -> impl Iterator<Item = (&str, usize)> {
    let ranges = block.sentences.get_or_init(|| {
        let from = |s: &str| s.as_ptr() as usize - block.text.as_ptr() as usize;
        let split = split_sentences(&block.text).into_iter();
        split
            .map(|s| (from(s)..from(s) + s.len(), word_count(s)))
            .collect()
    });
    ranges.iter().map(|(r, n)| (&block.text[r.clone()], *n))
}

fn opens_with_conjunction(s: &str) -> bool {
    ["and", "but", "or"].iter().any(|word| {
        let opening = s.as_bytes().get(..word.len());
        opening.is_some_and(|o| o.eq_ignore_ascii_case(word.as_bytes()))
            && !s[word.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn dramatic_fragmentation(sentences: &[(&str, usize)]) -> Option<&'static str> {
    for (s, words) in sentences {
        if *words <= STOCK_FRAGMENT_WORDS && STOCK_FRAGMENT.is_match(s) {
            return Some("dramatic fragmentation: stock mic-drop fragment");
        }
    }
    let mut run = 0usize;
    for (s, words) in sentences {
        if is_lone_initial(s) || is_dialogue_turn(s) {
            continue;
        }
        if *words <= 5 {
            run += 1;
            if run >= 3 {
                return Some(
                    "dramatic fragmentation: three or more consecutive very short sentences",
                );
            }
        } else {
            run = 0;
        }
    }
    let mut conj_run = 0usize;
    for (s, _) in sentences {
        if opens_with_conjunction(s) {
            conj_run += 1;
            if conj_run >= 2 {
                return Some(
                    "dramatic fragmentation: consecutive sentences opening with And/But/Or",
                );
            }
        } else {
            conj_run = 0;
        }
    }
    None
}

fn robotic_rhythm(sentences: &[(&str, usize)]) -> Option<String> {
    if sentences.len() < 3 {
        return None;
    }
    let mut openers: HashMap<String, (usize, usize)> = HashMap::new();
    for (idx, (s, _)) in sentences.iter().enumerate() {
        if let Some(w) = s.split_whitespace().next() {
            let key = w
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase();
            if !key.is_empty() && !OPENER_FUNCTION_WORDS.contains(&key.as_str()) {
                openers.entry(key).or_insert((0, idx)).0 += 1;
            }
        }
    }
    if let Some(word) = earliest_qualifying(&openers, 3) {
        return Some(format!(
            "robotic rhythm: three or more sentences open with \"{word}\""
        ));
    }

    if sentences.len() >= 4 {
        let counts = sentences.iter().map(|&(_, words)| words);
        let max = counts.clone().max().unwrap();
        let min = counts.min().unwrap();
        if max - min <= RHYTHM_SPREAD {
            return Some(
                "robotic rhythm: sentence lengths in this paragraph barely vary".to_string(),
            );
        }
    }
    None
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    for block in doc.paragraph_blocks() {
        let sentences: Vec<_> = sentences(block).collect();
        if sentences.is_empty() {
            continue;
        }
        if let Some(msg) = dramatic_fragmentation(&sentences) {
            let (line, col) = doc.line_col(block.first_byte);
            out.push(Diagnostic::at(rule, ctx, line, col, msg));
            continue;
        }
        if let Some(msg) = robotic_rhythm(&sentences) {
            let (line, col) = doc.line_col(block.first_byte);
            out.push(Diagnostic::at(rule, ctx, line, col, msg));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::prose::ProseDoc;
    use crate::testing::lint;

    fn counted<'s>(sentences: &[&'s str]) -> Vec<(&'s str, usize)> {
        sentences.iter().map(|s| (*s, word_count(s))).collect()
    }

    #[test]
    fn conjunction_openers_match_their_plain_regex() {
        let plain = Regex::new(r"(?i)^(and|but|or)(?-u:\b)").unwrap();
        for s in [
            "And",
            "and so",
            "BUT, no",
            "Or\u{E9}al",
            "or_",
            "Order",
            "or-else",
            "an",
            "",
            "\u{E9}or",
            "b\u{E9}",
            "but1",
            "Butter",
            "or\u{201D}",
        ] {
            assert_eq!(opens_with_conjunction(s), plain.is_match(s), "{s:?}");
        }
    }

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        lint(&RULE, Lang::Md, src)
    }

    fn diagnostics_for_html(src: &str) -> Vec<Diagnostic> {
        lint(&RULE, Lang::Html, src)
    }

    #[test]
    fn html_paragraphs_are_one_element_each() {
        assert!(diagnostics_for_html("<p>Fast.</p>\n<p>Simple.</p>\n<p>Free.</p>\n").is_empty());
        let diags = diagnostics_for_html("<h2>Why</h2>\n<p>Fast. Simple. Free.</p>\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 2);
    }

    #[test]
    fn html_code_only_paragraph_anchors_on_the_code_span() {
        let src = "<p><code>a b c</code></p>\n";
        let doc = ProseDoc::parse_html(src);
        let blocks = doc.paragraph_blocks();
        assert_eq!(blocks[0].first_byte, src.find("<code>").unwrap());
    }

    #[test]
    fn html_inline_code_counts_as_words_in_its_sentence() {
        let doc = ProseDoc::parse_html(
            "<p>Run <code>stopslop --fix .</code> now. Then <b>read</b> the output.</p>\n",
        );
        let blocks = doc.paragraph_blocks();
        assert_eq!(blocks.len(), 1);
        assert_eq!(
            blocks[0].text,
            "Run code code code now. Then read the output."
        );
    }

    #[test]
    fn flags_three_consecutive_short_sentences() {
        let src = "It works. It scales. It ships. The rest of the rollout needs no further changes from anyone on the team this quarter.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP030");
    }

    #[test]
    fn inline_code_is_not_read_as_absent() {
        let openers = "`select` and `ignore` follow Ruff's composition rules here. `extend-select` and `extend-ignore` never replace anything at all.\n";
        assert!(diagnostics_for(openers).is_empty());

        let counts = "Run `stopslop --format json .` now. Then read `target/release/output.json` carefully. Finally pipe `jq '.runs[0].results'` through less.\n";
        assert!(diagnostics_for(counts).is_empty());
    }

    #[test]
    fn code_span_contributes_its_own_token_count() {
        let one_word_each = "Run `a` now. Then `b` too. Also `c` here. The rollout needs no further changes from anyone on the team this quarter.\n";
        let diags = diagnostics_for(one_word_each);
        assert_eq!(diags.len(), 1, "genuinely short sentences must still fire");
        assert_eq!(diags[0].code, "SLOP030");
    }

    #[test]
    fn clean_varied_sentence_lengths() {
        let src = "The team shipped the update on Friday afternoon after a short review cycle. Only one small bug turned up during testing, and it was fixed within the hour. Rollback was never needed because the new version behaved exactly as expected in staging.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_stock_mic_drop_fragment() {
        let src = "The rollout took months of careful planning and testing across every region. That's it.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn clean_no_stock_fragment() {
        let src = "The rollout took months of careful planning and testing across every region.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_consecutive_and_but_openers() {
        let src = "We tried the change on staging first. And it worked well there. But nothing changed for the production dashboard afterward, oddly enough.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn clean_conjunction_mid_sentence_not_opener() {
        let src = "We tried the change on staging and it worked well there, but nothing changed for the production dashboard afterward.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_same_opening_word_three_times() {
        let src = "It starts quickly. It scales well. It costs little to run every month for most teams.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP030");
    }

    #[test]
    fn clean_varied_opening_words() {
        let src = "The service starts quickly. Most teams find it easy to run. Costs stay low for typical workloads across the board.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_repeated_determiner_opener_is_not_robotic_rhythm() {
        let src = "The service starts quickly. The service scales well. The service costs little to run every month for most teams.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_repeated_i_opener_is_not_robotic_rhythm() {
        let src = "I started the migration last week. I tested every downstream consumer myself. I shipped the change to production this morning.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_repeated_if_opener_is_not_robotic_rhythm() {
        let src = "If the build fails, check the logs first. If the tests pass, merge without waiting. If a reviewer objects, open a follow-up discussion instead.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_repeated_pt_br_preposition_opener_is_not_robotic_rhythm() {
        let src = "Em Roma, o clima era ameno. Em Atenas, o debate seguia forte. Em Cartago, o comércio prosperava havia décadas inteiras.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn lone_initials_do_not_count_toward_or_break_a_short_sentence_run() {
        let src = "It works. A. M. It scales. It ships. The rest of the rollout needs no further changes from anyone on the team this quarter.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP030");
    }

    #[test]
    fn dialogue_turns_do_not_count_toward_or_break_a_short_sentence_run() {
        let src = "It works. — Sim. It scales. It ships. The rest of the rollout needs no further changes from anyone on the team this quarter.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP030");
    }

    #[test]
    fn a_lone_initial_alone_does_not_manufacture_a_run() {
        let src = "It works. A. M. It ships. The rest of the rollout needs no further changes from anyone on the team this quarter.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_four_sentences_with_uniform_length() {
        let src = "The cache module holds the hottest keys in memory. A disk layer holds every remaining key on disk. One background timer moves stale entries out nightly. Another small job promotes fresh entries back in.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP030");
    }

    #[test]
    fn clean_four_sentences_with_varied_length() {
        let src = "The cache holds hot keys. The disk-backed layer behind it holds the much larger set of cold keys that rarely get touched. A background timer moves stale entries out. Fresh writes go straight to the fast tier first.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn list_items_are_not_treated_as_sentences() {
        let src = "- Ship it.\n- Test it.\n- Tag it.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn table_rows_are_not_treated_as_sentences() {
        let src = "| Name | Value |\n| ---- | ----- |\n| a | 1 |\n| b | 2 |\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn headings_are_not_treated_as_sentences() {
        let src = "# Ship it. Test it. Tag it.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn split_sentences_keeps_abbreviation_periods_inside_the_sentence() {
        let text = "We compared Acme Inc. vs. Beta Corp. and found the results close.";
        assert_eq!(split_sentences(text), vec![text]);
    }

    #[test]
    fn split_sentences_splits_after_a_sentence_ending_in_no() {
        let text = "The answer was no. We moved on.";
        assert_eq!(
            split_sentences(text),
            vec!["The answer was no.", "We moved on."]
        );
    }

    #[test]
    fn split_sentences_still_splits_after_a_sentence_that_contains_an_abbreviation() {
        let text =
            "We compared Acme Inc. and Beta Corp. before choosing a vendor. It works. It scales. It ships.";
        assert_eq!(
            split_sentences(text),
            vec![
                "We compared Acme Inc. and Beta Corp. before choosing a vendor.",
                "It works.",
                "It scales.",
                "It ships.",
            ]
        );
    }

    #[test]
    fn robotic_rhythm_names_the_earliest_qualifying_opener() {
        let sentences = [
            "Firstly the team reviewed the design document together.",
            "Meanwhile the client tested the staging build overnight.",
            "Firstly the team scheduled a follow-up review for Monday.",
            "Meanwhile the client reported no new issues since then.",
            "Firstly the team merged the change after final approval.",
            "Meanwhile the client confirmed the rollout plan for release.",
        ];
        let msg = robotic_rhythm(&counted(&sentences)).unwrap();
        assert!(msg.contains("\"firstly\""), "message was: {msg}");
    }

    #[test]
    fn robotic_rhythm_opener_selection_is_deterministic_across_runs() {
        let sentences = [
            "Firstly the team reviewed the design document together.",
            "Meanwhile the client tested the staging build overnight.",
            "Firstly the team scheduled a follow-up review for Monday.",
            "Meanwhile the client reported no new issues since then.",
            "Firstly the team merged the change after final approval.",
            "Meanwhile the client confirmed the rollout plan for release.",
        ];
        let first = robotic_rhythm(&counted(&sentences));
        for _ in 0..50 {
            assert_eq!(robotic_rhythm(&counted(&sentences)), first);
        }
    }
}
