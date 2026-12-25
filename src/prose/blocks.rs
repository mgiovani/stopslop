use super::{CodeSpan, ProseDoc};
use regex::Regex;
use std::borrow::Cow;
use std::cell::OnceCell;
use std::ops::Range;
use std::sync::LazyLock;

impl<'a> ProseDoc<'a> {
    pub(crate) fn paragraph_blocks(&self) -> &[Block] {
        self.blocks.get_or_init(|| build_blocks(self))
    }
}

pub(crate) fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

pub(crate) fn is_horizontal_rule(line: &str) -> bool {
    let mut marks = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next().filter(|c| matches!(c, '-' | '*' | '_')) else {
        return false;
    };
    let mut rest = 0;
    marks.all(|c| {
        rest += 1;
        c == first
    }) && rest >= 2
}

static NUMBERED_ITEM_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s{0,3}\d{1,9}[.)]\s+\S").unwrap());

// past an indent of at most three
fn unindented(line: &str) -> Option<&str> {
    let text = line.trim_start();
    let indent = &line[..line.len() - text.len()];
    (indent.chars().count() <= 3).then_some(text)
}

fn gap_then_text(rest: &str) -> bool {
    rest.starts_with(char::is_whitespace) && !is_blank(rest)
}

fn ends_or_gap(rest: &str) -> bool {
    rest.chars().next().is_none_or(char::is_whitespace)
}

pub(crate) fn is_ref_def_line(line: &str) -> bool {
    let label = unindented(line).and_then(|text| text.strip_prefix('['));
    label
        .and_then(|l| l.split_once(']'))
        .is_some_and(|(name, rest)| {
            !name.is_empty()
                && rest
                    .strip_prefix(':')
                    .is_some_and(|target| !is_blank(target))
        })
}

pub(crate) fn is_comment_line(line: &str) -> bool {
    let body = line.trim().strip_prefix("<!--");
    body.is_some_and(|body| body.ends_with("-->") && !body.contains('\n'))
}

pub(crate) fn is_heading_line(line: &str) -> bool {
    let text = unindented(line).unwrap_or_default();
    let rest = text.trim_start_matches('#');
    (1..=6).contains(&(text.len() - rest.len())) && gap_then_text(rest)
}

fn is_bullet_line(line: &str) -> bool {
    let rest = unindented(line).and_then(|text| text.strip_prefix(['-', '*', '+']));
    rest.is_some_and(gap_then_text)
}

fn is_table_line(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') || t.matches('|').count() >= 2
}

// the first character rules out most checks
fn opens_non_prose(line: &str, all_quoted: bool) -> bool {
    let text = line.trim_start();
    match text.chars().next() {
        Some('[') => is_ref_def_line(line),
        Some('<') => is_comment_line(line),
        // directive lines would glue into run-on sentences
        Some('.') => text.strip_prefix("..").is_some_and(ends_or_gap),
        // also matches triple blockquotes; build_blocks double-checks
        Some('>') => !all_quoted && text.strip_prefix(">>>").is_some_and(ends_or_gap),
        Some('-' | '*' | '+') => is_bullet_line(line),
        Some(c) if c.is_numeric() => NUMBERED_ITEM_LINE.is_match(line),
        _ => false,
    }
}

pub(crate) struct Block {
    pub(crate) text: String,
    pub(crate) first_byte: usize,
    // text is joined, so length misses source span
    pub(crate) end_byte: usize,
    // ranges in text, with word counts
    pub(crate) sentences: OnceCell<Vec<(Range<usize>, usize)>>,
}

fn build_blocks(doc: &ProseDoc) -> Vec<Block> {
    if let Some(ranges) = &doc.paragraphs {
        return html_blocks(doc, ranges);
    }
    let masked = &doc.masked;
    let spans = &doc.line_spans;
    let mut blocks = Vec::new();
    let mut i = 0usize;
    while i < spans.len() {
        if is_blank(&masked[spans[i].0..spans[i].1]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < spans.len() && !is_blank(&masked[spans[i].0..spans[i].1]) {
            i += 1;
        }
        let end = i;
        let lines: Vec<&str> = (start..end)
            .map(|j| &masked[spans[j].0..spans[j].1])
            .collect();
        let all_quoted = lines.iter().all(|l| l.trim_start().starts_with('>'));
        let disqualified = lines.iter().enumerate().any(|(k, l)| {
            doc.in_heading(spans[start + k].0)
                || opens_non_prose(l, all_quoted)
                || is_table_line(l)
                || is_horizontal_rule(l)
                || doc.in_frontmatter(spans[start + k].0)
        });
        if disqualified {
            continue;
        }
        let mut text = String::new();
        let first_byte = spans[start].0 + (lines[0].len() - lines[0].trim_start().len());
        for (k, _) in lines.iter().enumerate() {
            let (ls, le) = spans[start + k];
            let line = with_code_placeholders(&doc.masked, ls, le, &doc.code_spans);
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(line);
        }
        blocks.push(Block {
            text,
            first_byte,
            end_byte: spans[end - 1].1,
            sentences: OnceCell::new(),
        });
    }
    blocks
}

// blank tags would glue every paragraph together
fn html_blocks(doc: &ProseDoc, ranges: &[(usize, usize)]) -> Vec<Block> {
    ranges
        .iter()
        .filter_map(|&(s, e)| {
            let raw = with_code_placeholders(&doc.masked, s, e, &doc.code_spans);
            let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.is_empty() {
                return None;
            }
            let first_byte = doc.masked[s..e]
                .find(|c: char| !c.is_whitespace())
                .map(|i| s + i)
                .into_iter()
                .chain(
                    doc.code_spans
                        .iter()
                        .map(|c| c.start)
                        .filter(|c| (s..e).contains(c)),
                )
                .min()
                .unwrap_or(s);
            Some(Block {
                text,
                first_byte,
                end_byte: e,
                sentences: OnceCell::new(),
            })
        })
        .collect()
}

const CODE_PLACEHOLDER: &str = "code";

// blanked code would skew openers and word counts
fn with_code_placeholders<'m>(
    masked: &'m str,
    ls: usize,
    le: usize,
    code_spans: &[CodeSpan],
) -> Cow<'m, str> {
    let mut cursor = ls;
    debug_assert!(code_spans.is_sorted_by_key(|s| s.start));
    let first = code_spans.partition_point(|s| s.end <= ls);
    if code_spans.get(first).is_none_or(|s| s.start >= le) {
        return Cow::Borrowed(&masked[ls..le]);
    }
    let mut out = String::new();
    for span in code_spans[first..].iter().take_while(|s| s.start < le) {
        let (cs, ce) = (span.start.max(ls), span.end.min(le));
        out.push_str(&masked[cursor..cs]);
        for i in 0..span.words {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(CODE_PLACEHOLDER);
        }
        cursor = ce;
    }
    out.push_str(&masked[cursor..le]);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use regex::Regex;

    #[test]
    fn line_openers_agree_with_every_line_regex() {
        let leads = ["", " ", "   ", "    ", "\t", "\u{A0}"];
        let openers = [
            "- a",
            "* a",
            "+ a",
            "-a",
            "1. a",
            "12) a",
            "\u{663}. a",
            "\u{BD} a",
            "[a]: b",
            "[a] b",
            "<!-- a -->",
            "<b>",
            "..",
            ".. a",
            "...",
            ">>>",
            ">>> a",
            ">> a",
            "a",
            "",
            "\u{E9}",
            "[]: b",
            "[a]:",
            "[a]b]: c",
            "<!-->",
            "<!---->",
            "<!-- a --> b",
            "-\u{A0}a",
            "- ",
            "1000000000. a",
            "1. ",
            ">>>a",
            "# a",
            "###### a",
            "####### a",
            "#a",
            "# ",
        ];
        let line_regex = |pattern: &str| Regex::new(pattern).unwrap();
        let list_item = line_regex(r"^\s{0,3}(?:[-*+]|\d{1,9}[.)])\s+\S");
        let ref_def = line_regex(r"^\s{0,3}\[[^\]]+\]:\s*\S");
        let comment = line_regex(r"^\s*<!--.*-->\s*$");
        let markup = line_regex(r"^\s*\.\.(?:\s|$)");
        let prompt = line_regex(r"^\s*>>>(?:\s|$)");
        let heading = line_regex(r"^\s{0,3}#{1,6}\s+\S");
        for (lead, opener) in leads
            .iter()
            .flat_map(|l| openers.iter().map(move |o| (l, o)))
        {
            let line = format!("{lead}{opener}");
            assert_eq!(is_heading_line(&line), heading.is_match(&line), "{line:?}");
            for all_quoted in [false, true] {
                let plain = list_item.is_match(&line)
                    || ref_def.is_match(&line)
                    || comment.is_match(&line)
                    || markup.is_match(&line)
                    || (!all_quoted && prompt.is_match(&line));
                assert_eq!(opens_non_prose(&line, all_quoted), plain, "{line:?}");
            }
        }
    }

    #[test]
    fn horizontal_rules_need_three_equal_marks() {
        for rule in ["---", " * * *", "___ ", "-\u{A0}--"] {
            assert!(is_horizontal_rule(rule), "{rule:?}");
        }
        for text in ["", "--", "-*-", "--- a", "\u{2014}\u{2014}\u{2014}", "==="] {
            assert!(!is_horizontal_rule(text), "{text:?}");
        }
    }

    #[test]
    fn block_with_a_directive_line_is_dropped() {
        let src = "Sentence one. Sentence two.\n\n.. note::\n   Sentence one. Sentence two. Sentence three.\n";
        let doc = ProseDoc::parse(src);
        let blocks = build_blocks(&doc);
        assert!(
            blocks.iter().all(|b| !b.text.contains("Sentence three")),
            "block containing a directive line must be dropped: {:?}",
            blocks.iter().map(|b| &b.text).collect::<Vec<_>>()
        );
    }

    #[test]
    fn block_with_a_doctest_prompt_is_dropped() {
        let src =
            "Sentence one. Sentence two.\n\n>>> x = 1\n>>> x\n1\n\nOrdinary prose stays kept.\n";
        let doc = ProseDoc::parse(src);
        let blocks = build_blocks(&doc);
        assert!(blocks
            .iter()
            .any(|b| b.text.contains("Ordinary prose stays kept")));
        assert!(blocks.iter().all(|b| !b.text.contains(">>> x")));
    }

    #[test]
    fn triple_nested_blockquote_is_not_read_as_a_doctest() {
        let src = ">>> Quoted reply from the thread.\n>>> It spans two lines.\n";
        let doc = ProseDoc::parse(src);
        assert!(build_blocks(&doc)
            .iter()
            .any(|b| b.text.contains("Quoted reply")));
    }

    #[test]
    fn ordinary_prose_block_is_still_kept() {
        let src = "This is a perfectly ordinary paragraph with several words in it.\n";
        let doc = ProseDoc::parse(src);
        let blocks = build_blocks(&doc);
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].text.contains("ordinary paragraph"));
    }

    #[test]
    fn paragraph_blocks_memo_equals_a_cold_build() {
        let md = "# Heading\n\nFirst para.\n\n- item\n\nSecond para\nspans two lines.\n";
        let html = "<p>Run <code>a b</code> now.</p>\n<ul><li>skip</li></ul>\n<p>Tail.</p>\n";
        for doc in [ProseDoc::parse(md), ProseDoc::parse_html(html)] {
            let cold = build_blocks(&doc);
            let memo = doc.paragraph_blocks();
            assert_eq!(memo.len(), cold.len());
            for (m, c) in memo.iter().zip(&cold) {
                assert_eq!(
                    (&m.text, m.first_byte, m.end_byte),
                    (&c.text, c.first_byte, c.end_byte)
                );
            }
            assert!(
                std::ptr::eq(memo, doc.paragraph_blocks()),
                "second call must reuse the memo"
            );
        }
    }
}
