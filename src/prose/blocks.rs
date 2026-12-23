use super::{CodeSpan, ProseDoc};
use regex::Regex;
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
    let stripped: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    stripped.len() >= 3
        && (stripped.bytes().all(|b| b == b'-')
            || stripped.bytes().all(|b| b == b'*')
            || stripped.bytes().all(|b| b == b'_'))
}

pub(crate) static REF_DEF_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s{0,3}\[[^\]]+\]:\s*\S").unwrap());
pub(crate) static COMMENT_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*<!--.*-->\s*$").unwrap());
pub(crate) static HEADING_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s{0,3}#{1,6}\s+\S").unwrap());
static LIST_ITEM_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s{0,3}(?:[-*+]|\d{1,9}[.)])\s+\S").unwrap());
// directive lines would glue into run-on sentences
static RST_EXPLICIT_MARKUP_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*\.\.(?:\s|$)").unwrap());
// also matches triple blockquotes; build_blocks double-checks
static DOCTEST_PROMPT_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*>>>(?:\s|$)").unwrap());

fn is_table_line(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') || t.matches('|').count() >= 2
}

pub(crate) struct Block {
    pub(crate) text: String,
    pub(crate) first_byte: usize,
    // text is joined, so length misses source span
    pub(crate) end_byte: usize,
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
                || LIST_ITEM_LINE.is_match(l)
                || is_table_line(l)
                || is_horizontal_rule(l)
                || REF_DEF_LINE.is_match(l)
                || COMMENT_LINE.is_match(l)
                || RST_EXPLICIT_MARKUP_LINE.is_match(l)
                || (!all_quoted && DOCTEST_PROMPT_LINE.is_match(l))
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
            })
        })
        .collect()
}

const CODE_PLACEHOLDER: &str = "code";

// blanked code would skew openers and word counts
fn with_code_placeholders(masked: &str, ls: usize, le: usize, code_spans: &[CodeSpan]) -> String {
    let mut out = String::new();
    let mut cursor = ls;
    for span in code_spans {
        if span.end <= ls || span.start >= le {
            continue;
        }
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
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
