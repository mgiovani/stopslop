use super::{split_variant, ClassToken};
use crate::context::TextNode;
use tree_sitter::Node;

pub(crate) fn has_template_syntax(s: &str) -> bool {
    ["${", "{{", "{%", "<%", "<?"].iter().any(|t| s.contains(t))
}

pub(super) fn class_tokens(
    text: &str,
    base: usize,
    literal: usize,
) -> impl Iterator<Item = ClassToken<'_>> {
    let mut offset = 0;
    let mut depth = 0usize;
    // `${a ? "b" : "c"}` stays one piece, then drops
    let ends_token = move |c: char| {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && c.is_whitespace()
    };
    text.split_inclusive(ends_token).filter_map(move |piece| {
        let start = offset;
        offset += piece.len();
        let token = piece.trim_end();
        (!token.is_empty() && !token.contains(['{', '}', '$'])).then(|| {
            let (variant, utility) = split_variant(token);
            ClassToken {
                text: token,
                start: base + start,
                variant,
                utility,
                literal,
            }
        })
    })
}

pub(super) fn strings_within<'s, 'a>(
    strings: &'s [TextNode<'a>],
    attr: &Node,
) -> impl Iterator<Item = &'s TextNode<'a>> {
    let from = strings.partition_point(|s| s.start_byte < attr.start_byte());
    let end = attr.end_byte();
    strings[from..]
        .iter()
        .take_while(move |s| s.end_byte <= end)
}

pub(super) fn unquote(raw: &str) -> &str {
    let Some(quote) = raw.chars().next() else {
        return raw;
    };
    let body = &raw[quote.len_utf8()..];
    body.strip_suffix(quote).unwrap_or(body)
}
