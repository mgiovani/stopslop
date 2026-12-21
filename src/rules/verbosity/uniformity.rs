//! SLOP041 measures document-wide sentence-length variation and repeated word trigrams.
//! Requiring both signals avoids flagging narrow technical prose solely for its vocabulary
//! and distinguishes document-level repetition from SLOP030's paragraph-level rhythm check.

use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, PROSE_LANGS};
use crate::prose::ProseDoc;
use crate::registry::RuleDef;
use crate::rules::rhetoric::fragmentation;
use std::collections::HashSet;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP041",
    name: "Mechanical uniformity (templated prose)",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_DOC_WORDS: usize = 200;
/// Lexical diversity is omitted because its direction varies across corpora and models
/// (Kendro et al., 2026, https://doi.org/10.1111/ijal.70115).
const BURSTINESS_THRESHOLD: f64 = 0.45;
const TRIGRAM_REPETITION_THRESHOLD: f64 = 0.04;
// Cap the sample to bound the trigram set's memory on large documents.
const TRIGRAM_WORD_WINDOW: usize = 30_000;

/// Word counts of every sentence in the document, sourced from `ProseDoc::paragraph_blocks`
/// so headings/lists/tables/code are excluded exactly as SLOP030 excludes them.
fn all_sentence_word_counts(doc: &ProseDoc) -> Vec<usize> {
    doc.paragraph_blocks()
        .iter()
        .flat_map(|b| fragmentation::split_sentences(&b.text))
        .map(fragmentation::word_count)
        .collect()
}

/// stddev(counts) / mean(counts), population variance (no compelling reason to prefer the
/// sample correction here — this is a descriptive ratio, not an inferential estimate). `None`
/// when there are fewer than 2 samples or the mean is 0 (nothing to divide by).
///
/// Shared with SLOP045, which measures the same dispersion over code line and block lengths.
/// One implementation, so the population-vs-sample choice cannot drift apart between the prose
/// rule and its code twin. SLOP041's messages still call the result "burstiness"; that is this
/// rule's name for the statistic, not the statistic's own name.
pub(crate) fn coefficient_of_variation(counts: &[usize]) -> Option<f64> {
    if counts.len() < 2 {
        return None;
    }
    let n = counts.len() as f64;
    let mean = counts.iter().sum::<usize>() as f64 / n;
    if mean == 0.0 {
        return None;
    }
    let variance = counts
        .iter()
        .map(|&c| {
            let d = c as f64 - mean;
            d * d
        })
        .sum::<f64>()
        / n;
    Some(variance.sqrt() / mean)
}

/// Lowercased word forms from `doc.masked`, frontmatter excluded — same source `doc.words`
/// itself uses, so fenced/inline code is already blanked out. Punctuation is trimmed off each
/// token's edges (not the middle, so "team's"/"low-latency" stay one token). HTML reads its
/// paragraphs instead: the masked stream also carries nav links, buttons, comments, and `href`
/// values, and a footer that repeats the nav is trigram repetition by construction, not a tell.
/// Stops at `TRIGRAM_WORD_WINDOW` to avoid materializing lowercase copies beyond the sample.
fn masked_words(doc: &ProseDoc) -> Vec<String> {
    let fm_end = doc.frontmatter.map(|(_, e)| e).unwrap_or(0);
    let prose: String;
    let text = if doc.paragraphs.is_some() {
        prose = doc
            .paragraph_blocks()
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        prose.as_str()
    } else {
        &doc.masked[fm_end..]
    };
    text.split_whitespace()
        .filter_map(|tok| {
            let trimmed = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-');
            (!trimmed.is_empty()).then(|| trimmed.to_lowercase())
        })
        .take(TRIGRAM_WORD_WINDOW)
        .collect()
}

// Borrow trigram tuples to avoid allocating a String for every sampled window.
fn trigram_repetition(words: &[String]) -> f64 {
    let window = &words[..words.len().min(TRIGRAM_WORD_WINDOW)];
    if window.len() < 3 {
        return 0.0;
    }
    let total = window.len() - 2;
    let unique: HashSet<(&str, &str, &str)> = window
        .windows(3)
        .map(|w| (w[0].as_str(), w[1].as_str(), w[2].as_str()))
        .collect();
    (total - unique.len()) as f64 / total as f64
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    if doc.words < MIN_DOC_WORDS {
        return;
    }

    let Some(burst) = coefficient_of_variation(&all_sentence_word_counts(doc)) else {
        return;
    };
    if burst >= BURSTINESS_THRESHOLD {
        return;
    }
    let trigram = trigram_repetition(&masked_words(doc));
    if trigram > TRIGRAM_REPETITION_THRESHOLD {
        let message = format!(
            "mechanical uniformity: 2 signals tripped (burstiness {burst:.2} (< {BURSTINESS_THRESHOLD}), trigram repetition {trigram:.2} (> {TRIGRAM_REPETITION_THRESHOLD}))"
        );
        out.push(Diagnostic::at(rule, ctx, 1, 1, message));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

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

    #[test]
    fn burstiness_matches_hand_computed_value() {
        // counts: 4, 4, 4, 4 -> mean 4, variance 0 -> burstiness 0.0
        assert_eq!(coefficient_of_variation(&[4, 4, 4, 4]), Some(0.0));
        // counts: 2, 4, 6, 8 -> mean 5, population variance = ((3)^2+(1)^2+(1)^2+(3)^2)/4 = 5,
        // stddev = sqrt(5) ~= 2.236..., burstiness = 2.236/5 ~= 0.447
        let b = coefficient_of_variation(&[2, 4, 6, 8]).unwrap();
        assert!((b - 0.4472136).abs() < 1e-6, "got {b}");
    }

    #[test]
    fn burstiness_none_below_two_sentences() {
        assert_eq!(coefficient_of_variation(&[]), None);
        assert_eq!(coefficient_of_variation(&[5]), None);
    }

    #[test]
    fn trigram_repetition_matches_hand_computed_value() {
        let words: Vec<String> = "a b c a b c a b c"
            .split_whitespace()
            .map(String::from)
            .collect();
        // trigrams: "a b c", "b c a", "c a b", "a b c", "b c a", "c a b", "a b c" (7 total)
        // unique: "a b c", "b c a", "c a b" (3) -> repeats = 7 - 3 = 4 -> 4/7
        let r = trigram_repetition(&words);
        assert!((r - (4.0 / 7.0)).abs() < 1e-9, "got {r}");
    }

    #[test]
    fn trigram_repetition_zero_below_three_words() {
        let words: Vec<String> = vec!["a".to_string(), "b".to_string()];
        assert_eq!(trigram_repetition(&words), 0.0);
    }

    #[test]
    fn trigram_repetition_windowed_to_first_window_words() {
        // Every word beyond TRIGRAM_WORD_WINDOW is fresh and unique; if it leaked into the
        // computation it would pull the ratio down. It must not: only the first
        // TRIGRAM_WORD_WINDOW words are counted, same idea as the TTR window test above.
        let mut words: Vec<String> =
            std::iter::repeat_n("same".to_string(), TRIGRAM_WORD_WINDOW).collect();
        let without_tail = trigram_repetition(&words);
        words.extend((0..5_000).map(|i| format!("word{i}")));
        let with_tail = trigram_repetition(&words);
        assert_eq!(without_tail, with_tail);
        // Every trigram in the all-"same" window is "same same same": one unique trigram.
        assert!(with_tail > 0.99, "got {with_tail}");
    }

    #[test]
    fn short_document_stays_silent_even_if_templated() {
        // Same templated sentence repeated: would trip both signals, but the document is
        // nowhere near MIN_DOC_WORDS, so the length floor must keep it silent.
        let src = "The tool helps teams ship code. The tool helps teams ship code. The tool helps teams ship code.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn exactly_one_tripped_signal_stays_silent() {
        // A long (>=200 word), lexically ordinary document, but with every sentence built to
        // the same word count so ONLY burstiness trips. If the gate required either signal instead of
        // both signals, this fixture would fire; it must not.
        let sentences = [
            "The server logs every request that arrives at the edge.",
            "The client sends a token with every call it makes today.",
            "The queue holds messages until a worker picks them up soon.",
            "The cache stores results so repeat lookups return much faster.",
            "The scheduler runs each job once its dependencies have finished.",
            "The database keeps a copy of every row that changes here.",
            "The gateway checks a signature before it forwards any traffic.",
            "The monitor pages an engineer once error rates climb too high.",
            "The archive stores old records for auditors who need them later.",
            "The backup process copies fresh snapshots to a separate region.",
            "The router picks a healthy node before it sends a request out.",
            "The compiler flags a warning when a variable goes unused for long.",
            "The linter blocks a merge until every open issue gets resolved.",
            "The dashboard shows a graph of latency across the whole fleet.",
            "The pipeline waits for every test suite to finish running clean.",
            "The registry stores a manifest for every image that gets pushed.",
            "The proxy strips a header before it forwards the request along.",
            "The tracer records a span for every hop a request takes here.",
            "The sampler drops some spans once the trace volume grows large.",
            "The exporter ships metrics to a backend every fifteen seconds flat.",
        ];
        let src = sentences.join(" ");
        assert!(
            src.split_whitespace().count() >= MIN_DOC_WORDS,
            "fixture too short"
        );
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn trigram_repetition_without_burstiness_stays_silent() {
        // Alternating very short and very long sentences (huge sentence-length spread, so
        // burstiness must NOT trip) built from a 5-word cycling vocabulary so trigram repetition trips.
        const CYCLE: [&str; 5] = ["alpha", "beta", "gamma", "delta", "epsilon"];
        let mut words = (0..300usize).map(|i| CYCLE[i % 5]);
        let mut src = String::new();
        'outer: loop {
            for &len in &[2usize, 58] {
                let mut sentence = Vec::new();
                for _ in 0..len {
                    match words.next() {
                        Some(w) => sentence.push(w),
                        None => break 'outer,
                    }
                }
                src.push_str(&sentence.join(" "));
                src.push_str(". ");
            }
        }

        let doc = ProseDoc::parse(&src);
        let burst = coefficient_of_variation(&all_sentence_word_counts(&doc)).unwrap();
        assert!(
            burst >= BURSTINESS_THRESHOLD,
            "fixture must not trip burstiness: {burst}"
        );
        let masked = masked_words(&doc);
        assert!(
            trigram_repetition(&masked) > TRIGRAM_REPETITION_THRESHOLD,
            "fixture must trip trigram repetition"
        );

        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn low_diversity_with_uniform_lengths_but_distinct_trigrams_stays_silent() {
        let triples: Vec<String> = (0..10)
            .flat_map(|i| (0..10).map(move |j| format!("anchor first{i} second{j}")))
            .collect();
        let src = triples
            .chunks(4)
            .map(|group| group.join(" ") + ".")
            .collect::<Vec<_>>()
            .join(" ");
        let doc = ProseDoc::parse(&src);
        let words = masked_words(&doc);
        assert!(doc.words >= MIN_DOC_WORDS);
        assert_eq!(
            coefficient_of_variation(&all_sentence_word_counts(&doc)),
            Some(0.0)
        );
        assert!(trigram_repetition(&words) <= TRIGRAM_REPETITION_THRESHOLD);
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn two_tripped_signals_fires_and_names_them() {
        let sentence = "Our platform helps teams ship faster and monitor systems better";
        let src = std::iter::repeat_n(sentence, 30)
            .collect::<Vec<_>>()
            .join(". ")
            + ".";
        let diags = diagnostics_for(&src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP041");
        assert_eq!((diags[0].line, diags[0].col), (1, 1));
        assert!(diags[0].message.contains("burstiness"));
        assert!(diags[0].message.contains("trigram repetition"));
    }
}
