use super::code::{decoded, literals};
use super::{accepted, Candidate, ENTITY, MAX_ENTITY_BYTES, MIN_MATCHES};
use crate::context::LintContext;
use crate::lang::Lang;
use crate::prose::{decode_entity, merge_overlapping, span_contains, ProseDoc};
use regex::Regex;
use std::sync::LazyLock;

static IMAGE_ALT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!\[(?:\\.|[^\[\]\\]|\[[^\[\]]*\])*\]").unwrap());
static LINK_METADATA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)(?:\]\(\s*|^ {0,3}\[[^\]\n]+\]:[ \t]*)(?:<[^<>\n]*>|[^()\s]+)(?:\s+(?:"[^"]*"|'[^']*'|\([^)]*\)))?"#).unwrap()
});

static CODE_DELIMITER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"`+|\n[ \t\r]*\n|\n[ \t]*(?:[-*+|]|#{1,6}|\d{1,9}[.)])[ \t]").unwrap()
});

static HTML_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[A-Za-z][^<>]*>").unwrap());

static MDX_MODULE_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(?:import|export) .*$").unwrap());

fn delimited(text: &str, open: &str, close: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(start) = text[at..].find(open).map(|i| at + i) {
        let Some(end) = text[start..].find(close).map(|i| start + i + close.len()) else {
            break;
        };
        spans.push((start, end));
        at = end;
    }
    spans
}

fn rst_literal_lines(doc: &ProseDoc) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut directive: Option<usize> = None;
    let mut doctest = false;
    for &(start, end) in &doc.line_spans {
        let line = &doc.masked[start..end];
        let text = line.trim_start();
        if text.is_empty() {
            doctest = false;
            continue;
        }
        let indent = line.len() - text.len();
        if directive.is_some_and(|outer| indent <= outer) {
            directive = None;
        }
        if directive.is_none() && (text == ".." || text.starts_with(".. ")) {
            directive = Some(indent);
        }
        doctest |= text.starts_with(">>> ");
        if doctest || directive.is_some() {
            spans.push((start, end));
        }
    }
    spans
}

fn multiline_code_spans(source: &str, doc: &ProseDoc) -> Vec<(usize, usize)> {
    if !doc.masked.contains('`') {
        return Vec::new();
    }
    let mut masked = doc.masked.clone();
    // multiline openers can claim already-paired delimiters
    for span in &doc.code_spans {
        masked.replace_range(span.start..span.end, &source[span.start..span.end]);
    }
    let runs: Vec<_> = CODE_DELIMITER.find_iter(&masked).collect();
    let mut spans = Vec::new();
    for paragraph in runs.split(|m| m.as_str().starts_with('\n')) {
        let mut next = std::collections::HashMap::new();
        let mut closes = vec![None; paragraph.len()];
        for (i, run) in paragraph.iter().enumerate().rev() {
            closes[i] = next.insert(run.len(), i);
        }
        let mut i = 0;
        while i < paragraph.len() {
            let start = paragraph[i].start();
            let escapes = masked[..start]
                .bytes()
                .rev()
                .take_while(|&b| b == b'\\')
                .count();
            if escapes % 2 == 0 {
                if let Some(end) = closes[i] {
                    spans.push((start, paragraph[end].end()));
                    i = end;
                }
            }
            i += 1;
        }
    }
    spans
}

fn hidden_spans(ctx: &LintContext, doc: &ProseDoc) -> Vec<(usize, usize)> {
    let mut hidden = Vec::new();
    if ctx.lang != Lang::Html {
        hidden.extend(multiline_code_spans(ctx.source, doc));
        hidden.extend_from_slice(&doc.url_spans);
        for re in [&*IMAGE_ALT, &*LINK_METADATA, &*HTML_TAG] {
            hidden.extend(
                re.find_iter(&doc.masked)
                    .filter(|m| !m.as_str().contains("\n\n"))
                    .map(|m| (m.start(), m.end())),
            );
        }
        for (open, close) in [("<pre", "</pre>"), ("<code", "</code>")] {
            hidden.extend(delimited(&doc.masked, open, close));
        }
    }
    if ctx.lang == Lang::Mdx {
        hidden.extend(delimited(&doc.masked, "{/*", "*/}"));
        let lines = MDX_MODULE_LINE.find_iter(&doc.masked);
        hidden.extend(lines.map(|m| (m.start(), m.end())));
    }
    if ctx.lang == Lang::Rst {
        hidden.extend(rst_literal_lines(doc));
    }
    hidden.extend(doc.frontmatter);
    hidden.extend(doc.comments.iter().map(|c| (c.start_byte, c.end_byte)));
    hidden.sort_unstable();
    merge_overlapping(hidden)
}

pub(super) fn prose_glyphs(ctx: &LintContext) -> Vec<(usize, char)> {
    let Some(doc) = ctx.prose else {
        return Vec::new();
    };
    let mut in_text: Vec<Candidate> = literals(&doc.masked, 0).collect();
    let mut candidates = Vec::new();
    for attr in &doc.attr_values {
        candidates.extend(literals(attr.text, attr.start_byte));
        candidates.extend(decoded(&ENTITY, attr.text, attr.start_byte, decode_entity));
    }
    for &(byte, glyph) in &doc.entities {
        let len = ctx.source.as_bytes()[byte..]
            .iter()
            .take(MAX_ENTITY_BYTES)
            .position(|&b| b == b';')
            .map_or(1, |i| i + 1);
        candidates.push((byte, byte + len, Some(glyph)));
    }
    let all = [in_text.as_slice(), &candidates].concat();
    if accepted(ctx.source, all).len() < MIN_MATCHES {
        return Vec::new();
    }
    // masked keeps comment text, so filter it
    let hidden = hidden_spans(ctx, doc);
    in_text.retain(|&(from, ..)| {
        !span_contains(&hidden, from) && (ctx.lang == Lang::Html || !opens_block(ctx.source, from))
    });
    candidates.extend(in_text);
    accepted(ctx.source, candidates)
}

static BLOCK_MARKERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|\|)[ \t\x{A0}]*(?:(?:>|[-*+]|#{1,6}|\d{1,9}[.)])[ \t\x{A0}]*)*$").unwrap()
});

fn opens_block(source: &str, byte: usize) -> bool {
    let line = source[..byte].rfind('\n').map_or(0, |i| i + 1);
    BLOCK_MARKERS.is_match(&source[line..byte])
}
