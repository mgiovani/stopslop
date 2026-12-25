use super::classes::{class_tokens, has_template_syntax, unquote};
use super::jsx::lowercase;
use super::{ClassToken, Decl};
use crate::lang::{ts_language, Lang};
use std::borrow::Cow;
use tree_sitter::{Node, Parser, Range};

// no page or theme selector matches it
pub(super) const INLINE: &str = "[style]";

// a stray quote would swallow later stylesheets
pub(super) fn css_trees(source: &str, ranges: &[Range]) -> Vec<tree_sitter::Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&ts_language(Lang::Css))
        .expect("bundled css grammar");
    ranges
        .iter()
        .filter_map(|range| {
            parser
                .set_included_ranges(std::slice::from_ref(range))
                .ok()?;
            parser.parse(source, None)
        })
        .collect()
}

// semicolons inside url() or quotes never split
pub(super) fn split_declarations(text: &str, base: usize) -> Vec<(&str, &str, usize, usize)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quote = None;
    let mut seg_start = 0;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, ';') if depth == 0 => {
                out.extend(declaration(&text[seg_start..i], seg_start, base));
                seg_start = i + 1;
            }
            _ => {}
        }
    }
    out.extend(declaration(&text[seg_start..], seg_start, base));
    out
}

pub(super) fn declaration(
    seg: &str,
    seg_start: usize,
    base: usize,
) -> Option<(&str, &str, usize, usize)> {
    let colon = seg.find(':')?;
    let property = seg[..colon].trim();
    let raw = &seg[colon + 1..];
    let value = raw.trim();
    if property.is_empty() || value.is_empty() {
        return None;
    }
    let lead = seg[..colon].len() - seg[..colon].trim_start().len();
    let value_start = seg_start + colon + 1 + (raw.len() - raw.trim_start().len());
    Some((property, value, base + value_start, base + seg_start + lead))
}

pub(super) fn push_css_decl<'a>(node: &Node, source: &'a str, out: &mut Vec<Decl<'a>>) {
    let Some(name) = node.named_child(0).filter(|n| n.kind() == "property_name") else {
        return;
    };
    let text = &source[node.byte_range()];
    let after_name = name.end_byte() - node.start_byte();
    let Some(colon) = text[after_name..].find(':') else {
        return;
    };
    let raw = &text[after_name + colon + 1..];
    let value = raw.trim().trim_end_matches(';').trim_end();
    if value.is_empty() {
        return;
    }
    let value_start =
        node.start_byte() + after_name + colon + 1 + (raw.len() - raw.trim_start().len());
    out.push(Decl {
        property: lowercase(&source[name.byte_range()]),
        value,
        normalized: normalize(value),
        value_start,
        start: node.start_byte(),
        block: node.parent().map_or(0, |p| p.start_byte()),
        selector: selector(node).map_or("", |s| &source[s.byte_range()]),
    });
}

// a nested @media keeps its rule's selector
fn selector<'t>(declaration: &Node<'t>) -> Option<Node<'t>> {
    std::iter::successors(declaration.parent(), Node::parent)
        .find(|n| n.kind() == "rule_set")?
        .named_child(0)
        .filter(|n| n.kind() == "selectors")
}

pub(super) fn normalize(value: &str) -> Cow<'_, str> {
    if !value.contains("/*") {
        return lowercase(value);
    }
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(open) = rest.find("/*") {
        let close = rest[open..].find("*/").map_or(rest.len(), |e| open + e + 2);
        out.push_str(&rest[..open]);
        out.extend(std::iter::repeat_n(' ', close - open));
        rest = &rest[close..];
    }
    out.push_str(rest);
    out.make_ascii_lowercase();
    Cow::Owned(out)
}

pub(super) fn html_attribute<'a>(
    attr: &'a str,
    attr_start: usize,
    decls: &mut Vec<Decl<'a>>,
    class_lists: &mut Vec<Vec<ClassToken<'a>>>,
) {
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
    let value_start = attr_start + (attr.len() - raw.len()) + usize::from(quoted);
    if is_class {
        class_lists.push(class_tokens(value, value_start).collect());
    } else if !has_template_syntax(value) {
        for (property, value, value_start, start) in split_declarations(value, value_start) {
            decls.push(Decl {
                property: lowercase(property),
                value,
                normalized: normalize(value),
                value_start,
                start,
                block: attr_start,
                selector: INLINE,
            });
        }
    }
}
