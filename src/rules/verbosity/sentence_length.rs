use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, NatLang, PROSE_LANGS};
use crate::prose::ProseDoc;
use crate::registry::RuleDef;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP033",
    name: "Overlong sentence",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

static WORD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\S+").unwrap());

const TRAILING_CLOSERS: &[char] = &['"', '\'', '\u{201D}', '\u{2019}', ')', ']'];

const OVERLONG_WORDS: usize = 50;

// matches the English cap's trip rate
const OVERLONG_WORDS_PT_BR: usize = 57;

fn skip_lines(doc: &ProseDoc, spans: &[(usize, usize)]) -> HashSet<usize> {
    let mut skip = HashSet::new();
    for (idx, &(ls, le)) in spans.iter().enumerate() {
        let trimmed = doc.masked[ls..le].trim();
        let is_table = trimmed.starts_with('|');
        if doc.in_frontmatter(ls) || doc.in_heading(ls) || is_table {
            skip.insert(idx + 1);
        }
    }
    skip
}

fn marker_bytes(doc: &ProseDoc) -> HashSet<usize> {
    doc.list_blocks
        .iter()
        .flat_map(|b| b.items.iter().map(|i| i.marker_byte))
        .collect()
}

#[derive(Default)]
struct Sentence {
    start: Option<usize>,
    words: usize,
    last_url_span: Option<(usize, usize)>,
}

impl Sentence {
    fn push(&mut self, byte: usize, url_span: Option<(usize, usize)>) {
        self.start.get_or_insert(byte);
        if url_span.is_none() || url_span != self.last_url_span {
            self.words += 1;
        }
        self.last_url_span = url_span;
    }

    fn close(&mut self, cap: usize, long: &mut Vec<Overlong>) {
        let done = std::mem::take(self);
        if let Some(start) = done.start {
            if done.words > cap {
                long.push(Overlong {
                    start,
                    words: done.words,
                });
            }
        }
    }
}

struct Overlong {
    start: usize,
    words: usize,
}

fn overlong_sentences(doc: &ProseDoc, cap: usize) -> Vec<Overlong> {
    let skip = skip_lines(doc, &doc.line_spans);
    let markers = marker_bytes(doc);
    let mut long = Vec::new();
    let mut sentence = Sentence::default();
    let mut prev_line: Option<usize> = None;
    let mut next_block = 0usize;

    for m in WORD_RE.find_iter(&doc.masked) {
        let byte = m.start();
        let line = doc.line_col(byte).0;

        let crossed = doc.block_starts[next_block..].partition_point(|&b| b <= byte);
        if crossed > 0 {
            sentence.close(cap, &mut long);
            next_block += crossed;
        }
        if skip.contains(&line) {
            sentence.close(cap, &mut long);
            prev_line = None;
            continue;
        }
        if let Some(pl) = prev_line {
            if line > pl + 1 {
                sentence.close(cap, &mut long);
            }
        }
        if markers.contains(&byte) {
            // marker is a boundary, not a word
            sentence.close(cap, &mut long);
            prev_line = Some(line);
            continue;
        }

        sentence.push(byte, doc.url_span_at(byte));
        prev_line = Some(line);

        if m.as_str()
            .trim_end_matches(TRAILING_CLOSERS)
            .ends_with(['.', '!', '?'])
        {
            sentence.close(cap, &mut long);
        }
    }
    sentence.close(cap, &mut long);
    long
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    // mixed-language runs keep the English cap
    let cap = if ctx.natlangs.len() == 1 && ctx.natlangs[0] == NatLang::PtBr {
        OVERLONG_WORDS_PT_BR
    } else {
        OVERLONG_WORDS
    };
    for Overlong { start, words } in overlong_sentences(doc, cap) {
        let (line, col) = doc.line_col(start);
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            format!("sentence runs {words} words; split it"),
            "split into two sentences at the first clause boundary",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::testing::{lint, lint_natlangs};

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        lint(&RULE, Lang::Md, src)
    }

    fn diagnostics_for_html(src: &str) -> Vec<Diagnostic> {
        lint(&RULE, Lang::Html, src)
    }

    fn diagnostics_for_natlangs(src: &str, natlangs: &[NatLang]) -> Vec<Diagnostic> {
        lint_natlangs(&RULE, Lang::Md, src, natlangs)
    }

    #[test]
    fn html_block_boundaries_split_sentences() {
        let options: String = (0..60)
            .map(|i| format!("<option>item{i}</option>"))
            .collect();
        assert!(diagnostics_for_html(&format!("<select>{options}</select>\n")).is_empty());
        let long: Vec<String> = (0..60).map(|i| format!("w{i}")).collect();
        let src = format!("<p>{}</p>\n", long.join(" "));
        assert_eq!(diagnostics_for_html(&src).len(), 1);
    }

    fn words(n: usize, tail: &str) -> String {
        let mut s = String::new();
        for i in 0..n {
            if i > 0 {
                s.push(' ');
            }
            s.push_str("word");
        }
        s.push_str(tail);
        s
    }

    #[test]
    fn flags_overlong_sentence() {
        let src = format!("{}\n", words(OVERLONG_WORDS + 1, "."));
        let diags = diagnostics_for(&src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP033");
        assert!(diags[0].message.contains("split it"));
    }

    #[test]
    fn clean_sentence_at_threshold() {
        let src = format!("{}\n", words(OVERLONG_WORDS, "."));
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn trailing_closing_quote_does_not_hide_the_terminator() {
        let src = format!(
            "He said \"stop.\" Then {}.\n",
            words(OVERLONG_WORDS - 2, "")
        );
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn clean_short_sentences() {
        let src = "The cache expires after sixty seconds. The client retries once on a timeout.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn heading_breaks_a_run_on_sentence() {
        let mut src = words(OVERLONG_WORDS - 5, "");
        src.push_str("\n\n# Heading\n\n");
        src.push_str(&words(OVERLONG_WORDS - 5, "."));
        src.push('\n');
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn list_item_boundary_does_not_merge_with_previous_paragraph() {
        let mut src = words(OVERLONG_WORDS - 5, ".");
        src.push('\n');
        src.push_str("- ");
        src.push_str(&words(OVERLONG_WORDS - 5, "."));
        src.push('\n');
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn table_row_is_skipped_and_does_not_count_as_words() {
        let src = "| a | b | c |\n| - | - | - |\n\nShort sentence here.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn url_span_collapses_to_a_single_word() {
        let mut src = words(OVERLONG_WORDS - 1, "");
        src.push_str(" https://rust-lang.org/a/very/long/path/that/is/many/tokens.\n");
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn pt_br_only_cap_raises_the_threshold() {
        let src = format!("{}\n", words(54, "."));
        assert_eq!(
            diagnostics_for_natlangs(&src, crate::lang::ALL_NATLANGS).len(),
            1
        );
        assert_eq!(diagnostics_for_natlangs(&src, &[NatLang::En]).len(), 1);
        assert!(diagnostics_for_natlangs(&src, &[NatLang::PtBr]).is_empty());
    }

    #[test]
    fn sixty_words_fires_under_every_natlang_setting() {
        let src = format!("{}\n", words(60, "."));
        assert_eq!(
            diagnostics_for_natlangs(&src, crate::lang::ALL_NATLANGS).len(),
            1
        );
        assert_eq!(diagnostics_for_natlangs(&src, &[NatLang::En]).len(), 1);
        assert_eq!(diagnostics_for_natlangs(&src, &[NatLang::PtBr]).len(), 1);
    }
}
