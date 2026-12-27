use super::classes::{class_tokens, has_template_syntax, unquote};
use super::jsx::lowercase;
use super::{ClassToken, Decl};
use regex::{Captures, Regex};
use std::borrow::Cow;
use std::ops::Range;
use std::sync::LazyLock;

// no page or theme selector matches it
pub(super) const INLINE: &str = "[style]";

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
    parens: usize,
    // data URIs hold whole stylesheets
    braces_in_parens: usize,
}

pub(super) fn scan_stylesheet<'a>(source: &'a str, range: Range<usize>, sheet: &mut Sheet<'a>) {
    scan(source, range, "", 0, sheet);
}

fn scan<'a>(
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
        parens: 0,
        braces_in_parens: 0,
    };
    let mut at = range.start;
    while at < range.end {
        at = scanner.step(at, range.end);
    }
    scanner.flush(range.end);
}

impl<'a> Scanner<'a, '_> {
    fn step(&mut self, at: usize, end: usize) -> usize {
        let bytes = self.source.as_bytes();
        match bytes[at] {
            b'/' if bytes[at + 1..end].first() == Some(&b'*') => {
                let body = &bytes[at + 2..end];
                let close = body.windows(2).position(|w| w == b"*/");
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
                self.segment.get_or_insert(at);
                let (stop, closed) = string_end(bytes, at, end, quote);
                if closed {
                    self.sheet.strings.push(at..stop);
                }
                return stop;
            }
            b'#' if bytes[at + 1..end].first() == Some(&b'{') => {
                self.segment.get_or_insert(at);
                let close = bytes[at..end].iter().position(|&b| b == b'}');
                return close.map_or(at + 1, |n| at + n + 1);
            }
            b'(' => self.parens += 1,
            b')' => self.parens = self.parens.saturating_sub(1),
            b'{' if self.parens > 0 => self.braces_in_parens += 1,
            b'}' if self.braces_in_parens > 0 => self.braces_in_parens -= 1,
            b'{' => {
                self.open(at);
                return at + 1;
            }
            b'}' => {
                self.flush(at);
                self.blocks.pop();
                return at + 1;
            }
            b';' if self.parens == 0 => {
                self.flush(at);
                return at + 1;
            }
            _ => {}
        }
        if !bytes[at].is_ascii_whitespace() {
            self.segment.get_or_insert(at);
        }
        at + 1
    }

    // `url(//cdn)` and `a//b` are not comments
    fn opens_line_comment(&self, at: usize, end: usize) -> bool {
        let bytes = self.source.as_bytes();
        let boundary = |b: &u8| b.is_ascii_whitespace() || matches!(b, b';' | b'{' | b'}');
        self.parens == 0
            && bytes[at + 1..end].first() == Some(&b'/')
            && bytes[..at].last().is_none_or(boundary)
    }

    fn block(&self) -> Block<'a> {
        self.blocks.last().copied().unwrap_or(self.outer)
    }

    fn open(&mut self, brace: usize) {
        let prelude = self
            .segment
            .take()
            .map_or("", |start| self.source[start..brace].trim_end());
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

    fn flush(&mut self, end: usize) {
        self.parens = 0;
        self.braces_in_parens = 0;
        let Some(start) = self.segment.take() else {
            return;
        };
        let text = &self.source[start..end];
        let Some(colon) = text.find(':') else { return };
        let property = text[..colon].split("/*").next().unwrap_or_default().trim();
        let raw = &text[colon + 1..];
        let value = raw.trim();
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
            normalized: normalize(value),
            value_start: start + colon + 1 + (raw.len() - raw.trim_start().len()),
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
            b'\\' => at += 1,
            b'\n' => return (at, false),
            b if b == quote => return (at + 1, true),
            _ => {}
        }
        at += 1;
    }
    (end, false)
}

// strings may hold a comment opener
static QUOTED_OR_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)"[^"]*"|'[^']*'|/\*.*?(?:\*/|\z)"#).unwrap());

pub(super) fn normalize(value: &str) -> Cow<'_, str> {
    if !value.contains("/*") {
        return lowercase(value);
    }
    let blanked = QUOTED_OR_COMMENT.replace_all(value, |c: &Captures| {
        if c[0].starts_with("/*") {
            " ".repeat(c[0].len())
        } else {
            c[0].to_string()
        }
    });
    Cow::Owned(blanked.to_ascii_lowercase())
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
