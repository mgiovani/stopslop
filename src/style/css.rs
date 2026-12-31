use super::classes::{class_tokens, has_template_syntax, unquote};
use super::{ClassToken, Decl};
use std::borrow::Cow;
use std::ops::Range;

// no page or theme selector matches it
pub(super) const INLINE: &str = "[style]";
const BOM: char = '\u{feff}';

#[derive(Default)]
pub(super) struct Sheet<'a> {
    pub(super) decls: Vec<Decl<'a>>,
    pub(super) comments: Vec<Range<usize>>,
    pub(super) strings: Vec<Range<usize>>,
}

#[derive(Clone, Copy)]
struct Block<'a> {
    start: usize,
    selector: &'a str,
    keyframes: bool,
}

struct Scanner<'a, 's> {
    source: &'a str,
    sheet: &'s mut Sheet<'a>,
    blocks: Vec<Block<'a>>,
    outer: Block<'a>,
    // first byte of the pending declaration or prelude
    segment: Option<usize>,
    // end of its last byte outside a comment
    tail: usize,
    parens: usize,
}

pub(super) fn scan<'a>(
    source: &'a str,
    range: Range<usize>,
    selector: &'a str,
    block: usize,
    sheet: &mut Sheet<'a>,
) {
    let mut scanner = Scanner {
        source,
        sheet,
        blocks: Vec::new(),
        outer: Block {
            start: block,
            selector,
            keyframes: false,
        },
        segment: None,
        tail: range.start,
        parens: 0,
    };
    let has_bom = source[range.clone()].starts_with(BOM);
    let mut at = range.start + if has_bom { BOM.len_utf8() } else { 0 };
    while at < range.end {
        at = scanner.step(at, range.end);
    }
    scanner.flush();
}

impl<'a> Scanner<'a, '_> {
    fn step(&mut self, at: usize, end: usize) -> usize {
        let bytes = self.source.as_bytes();
        match bytes[at] {
            b'/' if bytes[at + 1..end].first() == Some(&b'*') => {
                let close = self.source[at + 2..end].find("*/");
                let stop = close.map_or(end, |n| at + n + 4);
                self.sheet.comments.push(at..stop);
                return stop;
            }
            b'/' if self.opens_line_comment(at, end) => {
                let stop = line_end(bytes, at, end);
                self.sheet
                    .comments
                    .push(at..at + self.source[at..stop].trim_end().len());
                return stop;
            }
            quote @ (b'"' | b'\'') => {
                let (stop, closed) = string_end(bytes, at, end, quote);
                if closed {
                    self.sheet.strings.push(at..stop);
                }
                return self.extend(at, stop);
            }
            b'#' if bytes[at + 1..end].first() == Some(&b'{') => {
                return self.extend(at, interpolation_end(bytes, at, end));
            }
            b'\\' => {
                let escaped = self.source[at + 1..end].chars().next();
                return self.extend(at, at + 1 + escaped.map_or(0, char::len_utf8));
            }
            b'(' if is_bare_url(bytes, at, end) => {
                return self.extend(at, bare_url_end(bytes, at, end));
            }
            b'(' => self.parens += 1,
            b')' => self.parens = self.parens.saturating_sub(1),
            b'{' => {
                self.open(at);
                return at + 1;
            }
            b'}' => {
                self.flush();
                self.blocks.pop();
                return at + 1;
            }
            b';' if self.parens == 0 => {
                self.flush();
                return at + 1;
            }
            _ => {}
        }
        if bytes[at].is_ascii_whitespace() {
            return at + 1;
        }
        self.extend(at, at + 1)
    }

    fn extend(&mut self, at: usize, stop: usize) -> usize {
        self.segment.get_or_insert(at);
        self.tail = stop;
        stop
    }

    // `a//b` is not a comment
    fn opens_line_comment(&self, at: usize, end: usize) -> bool {
        let bytes = self.source.as_bytes();
        let is_spaced = bytes[..at].last().is_some_and(u8::is_ascii_whitespace);
        bytes[at + 1..end].first() == Some(&b'/') && (self.segment.is_none() || is_spaced)
    }

    fn block(&self) -> Block<'a> {
        self.blocks.last().copied().unwrap_or(self.outer)
    }

    fn open(&mut self, brace: usize) {
        // an unclosed paren must not hide the block
        self.parens = 0;
        let segment = self.segment.take();
        let prelude = segment.map_or("", |start| &self.source[start..self.tail]);
        let parent = self.block();
        let is_at_rule = prelude.starts_with('@');
        self.blocks.push(Block {
            start: brace,
            // a nested @media keeps its rule's selector
            selector: match (is_at_rule, parent.keyframes) {
                (true, _) => parent.selector,
                (false, true) => "",
                (false, false) => prelude,
            },
            keyframes: is_at_rule && prelude.contains("keyframes"),
        });
    }

    fn flush(&mut self) {
        self.parens = 0;
        let Some(start) = self.segment.take() else {
            return;
        };
        let text = &self.source[start..self.tail];
        let Some(colon) = text.find(':') else { return };
        let property = text[..colon].split("/*").next().unwrap_or_default().trim();
        let raw = &text[colon + 1..];
        let value = raw.trim_start();
        let value_start = self.tail - value.len();
        if value.is_empty() || !is_property(property) {
            return;
        }
        let Block {
            start: block,
            selector,
            ..
        } = self.block();
        self.sheet.decls.push(Decl {
            property: lowercase(property),
            value,
            normalized: blank_comments(value, value_start, &self.sheet.comments),
            value_start,
            start,
            block,
            selector,
        });
    }
}

// rejects `$variables`, at-rules and stray markup
fn is_property(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '-' || c == '_')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn line_end(bytes: &[u8], at: usize, end: usize) -> usize {
    let newline = bytes[at..end].iter().position(|&b| b == b'\n');
    newline.map_or(end, |n| at + n)
}

// an unclosed string ends with its line
fn string_end(bytes: &[u8], open: usize, end: usize, quote: u8) -> (usize, bool) {
    let mut at = open + 1;
    while at < end {
        match bytes[at] {
            b'\\' if bytes[at + 1..end].starts_with(b"\r\n") => at += 2,
            b'\\' => at += 1,
            b'\n' => return (at, false),
            b if b == quote => return (at + 1, true),
            _ => {}
        }
        at += 1;
    }
    (end, false)
}

// quoted urls are plain strings
fn is_bare_url(bytes: &[u8], paren: usize, end: usize) -> bool {
    let is_url = paren >= 3 && bytes[paren - 3..paren].eq_ignore_ascii_case(b"url");
    let mut inside = bytes[paren + 1..end].iter();
    let first = inside.find(|b| !b.is_ascii_whitespace());
    is_url && first.is_some_and(|b| !matches!(b, b'"' | b'\''))
}

// an unclosed url ends with its line
fn bare_url_end(bytes: &[u8], paren: usize, end: usize) -> usize {
    let mut at = paren + 1;
    while at < end {
        at = match bytes[at] {
            b'\\' => at + 2,
            b'#' if bytes[at + 1..end].first() == Some(&b'{') => interpolation_end(bytes, at, end),
            b'\n' => return at,
            b')' => return at + 1,
            _ => at + 1,
        };
    }
    end
}

fn interpolation_end(bytes: &[u8], hash: usize, end: usize) -> usize {
    let mut depth = 0;
    for (n, byte) in bytes[hash..end].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' if depth == 1 => return hash + n + 1,
            b'}' => depth -= 1,
            b'\n' => break,
            _ => {}
        }
    }
    hash + 1
}

pub(super) fn lowercase(s: &str) -> Cow<'_, str> {
    if s.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(s.to_ascii_lowercase())
    } else {
        Cow::Borrowed(s)
    }
}

fn blank_comments<'v>(value: &'v str, start: usize, comments: &[Range<usize>]) -> Cow<'v, str> {
    let inside = comments.iter().rev().take_while(|c| c.start >= start);
    let mut normalized = lowercase(value);
    for comment in inside.filter(|c| c.end <= start + value.len()) {
        let blank = " ".repeat(comment.len());
        let span = comment.start - start..comment.end - start;
        normalized.to_mut().replace_range(span, &blank);
    }
    normalized
}

pub(super) fn html_attribute<'a>(
    source: &'a str,
    span: Range<usize>,
    sheet: &mut Sheet<'a>,
    class_lists: &mut Vec<Vec<ClassToken<'a>>>,
) {
    let attr = &source[span.clone()];
    let Some((name, raw)) = attr.split_once('=') else {
        return;
    };
    let name = name.trim();
    let is_class = name.eq_ignore_ascii_case("class");
    if !is_class && !name.eq_ignore_ascii_case("style") {
        return;
    }
    let raw = raw.trim_start();
    let quoted = raw.starts_with(['"', '\'']);
    let value = if quoted { unquote(raw) } else { raw };
    let value_start = span.end - raw.len() + usize::from(quoted);
    if is_class {
        class_lists.push(class_tokens(value, value_start).collect());
    } else if !has_template_syntax(value) {
        let body = value_start..value_start + value.len();
        scan(source, body, INLINE, span.start, sheet);
    }
}
