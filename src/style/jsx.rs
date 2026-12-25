use super::classes::has_template_syntax;
use super::css::{normalize, INLINE};
use super::Decl;
use std::borrow::Cow;
use tree_sitter::Node;

pub(super) fn jsx_style_object<'a>(attr: &Node, source: &'a str, out: &mut Vec<Decl<'a>>) {
    let mut cursor = attr.walk();
    let Some(object) = attr
        .named_children(&mut cursor)
        .find(|n| n.kind() == "jsx_expression")
        .and_then(|e| e.named_child(0))
        .filter(|n| n.kind() == "object")
    else {
        return;
    };
    let mut pairs = object.walk();
    for pair in object
        .named_children(&mut pairs)
        .filter(|n| n.kind() == "pair")
    {
        let (Some(key), Some(value)) = (
            pair.child_by_field_name("key"),
            pair.child_by_field_name("value"),
        ) else {
            continue;
        };
        let key_text = source[key.byte_range()].trim_matches(['"', '\'']);
        let start = match value.kind() {
            "string" | "template_string" => value.start_byte() + 1,
            "number" => value.start_byte(),
            _ => continue,
        };
        let end = match value.kind() {
            "number" => value.end_byte(),
            _ => value.end_byte().saturating_sub(1),
        };
        let Some(text) = source.get(start..end) else {
            continue;
        };
        if has_template_syntax(text) {
            continue;
        }
        out.push(Decl {
            property: Cow::Owned(kebab_case(key_text)),
            value: text,
            normalized: normalize(text),
            value_start: start,
            start: pair.start_byte(),
            block: object.start_byte(),
            selector: INLINE,
        });
    }
}

pub(super) fn kebab_case(camel: &str) -> String {
    let mut out = String::with_capacity(camel.len() + 4);
    // msTransform: React's only lowercase vendor prefix
    if camel.starts_with("ms") && camel[2..].starts_with(|c: char| c.is_ascii_uppercase()) {
        out.push('-');
    }
    for c in camel.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

pub(super) fn lowercase(s: &str) -> Cow<'_, str> {
    if s.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(s.to_ascii_lowercase())
    } else {
        Cow::Borrowed(s)
    }
}
