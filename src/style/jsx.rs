use super::classes::{class_tokens, has_template_syntax, strings_within, unquote};
use super::css::{lowercase, INLINE};
use super::markup::{Attr, Element, Markup, Text};
use super::Decl;
use crate::context::{NodeIndex, TextNode};
use std::borrow::Cow;
use std::ops::Range;
use tree_sitter::{Node, TreeCursor};

const ELEMENT_KINDS: [&str; 3] = [
    "jsx_element",
    "jsx_self_closing_element",
    // alone only where the parser gave up
    "jsx_opening_element",
];

pub(super) fn jsx_markup<'a>(
    index: &NodeIndex<'_>,
    source: &'a str,
    strings: &[TextNode<'a>],
    decls: &mut Vec<Decl<'a>>,
) -> Markup<'a> {
    let mut elements: Vec<Element> = Vec::new();
    let mut texts = Vec::new();
    let mut inline = Vec::new();
    let mut cursor = None;
    for node in index.nodes(&ELEMENT_KINDS) {
        // the opening tag of the element just read
        if elements
            .last()
            .is_some_and(|e| e.start == node.start_byte())
        {
            continue;
        }
        let open = node.child_by_field_name("open_tag").unwrap_or(node);
        let cursor = cursor.get_or_insert_with(|| node.walk());
        let mut element = Element {
            start: node.start_byte(),
            end: node.end_byte(),
            open_end: open.end_byte(),
            ..Element::default()
        };
        read_open_tag(&open, source, strings, decls, cursor, &mut element);
        elements.push(element);
        if node.kind() == "jsx_element" {
            read_children(&node, source, cursor, &mut texts, &mut inline);
        }
    }
    inline.sort_unstable();
    for element in &mut elements {
        element.is_inline = inline.binary_search(&element.start).is_ok();
    }
    texts.sort_by_key(|t: &Text| t.start);
    Markup::link(elements, texts)
}

fn read_open_tag<'t, 'a>(
    open: &Node<'t>,
    source: &'a str,
    strings: &[TextNode<'a>],
    decls: &mut Vec<Decl<'a>>,
    cursor: &mut TreeCursor<'t>,
    element: &mut Element<'a>,
) {
    let name = open.child_by_field_name("name");
    element.tag = name.map_or("", |n| &source[n.byte_range()]);
    for attr in open.named_children(cursor) {
        match attr.kind() {
            "jsx_expression" => element.has_spread = true,
            "jsx_attribute" => read_attribute(&attr, source, strings, decls, element),
            _ => {}
        }
    }
}

fn read_attribute<'a>(
    attr: &Node,
    source: &'a str,
    strings: &[TextNode<'a>],
    decls: &mut Vec<Decl<'a>>,
    element: &mut Element<'a>,
) {
    let Some(name) = attr.named_child(0).map(|n| &source[n.byte_range()]) else {
        return;
    };
    match name {
        "className" | "class" => {
            element.classes.extend(
                strings_within(strings, attr)
                    .flat_map(|s| class_tokens(unquote(s.text), s.start_byte + 1, s.start_byte)),
            );
        }
        "style" => jsx_style_object(attr, source, decls),
        _ => {}
    }
    let value = attr.named_child(1).map_or("", |n| {
        // `href={"#"}` is `href="#"`
        let quoted = expression(&n).filter(|c| c.kind() == "string");
        let n = quoted.unwrap_or(n);
        let text = &source[n.byte_range()];
        if n.kind() == "string" {
            unquote(text)
        } else {
            text
        }
    });
    element.attrs.push(Attr {
        name,
        value,
        start: attr.start_byte(),
    });
}

fn read_children<'t, 'a>(
    element: &Node<'t>,
    source: &'a str,
    cursor: &mut TreeCursor<'t>,
    texts: &mut Vec<Text<'a>>,
    inline: &mut Vec<usize>,
) {
    for child in element.named_children(cursor) {
        if ELEMENT_KINDS.contains(&child.kind()) {
            // its own opening tag is a child too
            if child.start_byte() > element.start_byte() {
                inline.push(child.start_byte());
            }
            continue;
        }
        let raw = &source[child.byte_range()];
        let (text, is_dynamic) = match child.kind() {
            "jsx_text" | "html_character_reference" => (raw.trim(), false),
            "jsx_expression" => match expression(&child) {
                Some(inner) if inner.kind() == "string" => {
                    (unquote(&source[inner.byte_range()]).trim(), false)
                }
                Some(_) => (raw, true),
                None => continue,
            },
            _ => continue,
        };
        let lead = raw.len() - raw.trim_start().len();
        texts.extend(jsx_text(text, child.start_byte() + lead, is_dynamic));
    }
}

// `{/* why */ value}` holds a comment first
fn expression<'t>(container: &Node<'t>) -> Option<Node<'t>> {
    let mut cursor = container.walk();
    let mut children = container.named_children(&mut cursor);
    children.find(|n| n.kind() != "comment")
}

pub(super) fn jsx_text(raw: &str, start: usize, is_dynamic: bool) -> Option<Text<'_>> {
    let text = raw.trim();
    (!text.is_empty()).then(|| Text {
        text,
        start: start + raw.len() - raw.trim_start().len(),
        is_dynamic,
        owner: None,
    })
}

pub(super) fn jsx_style_object<'a>(attr: &Node, source: &'a str, out: &mut Vec<Decl<'a>>) {
    let mut cursor = attr.walk();
    let Some(object) = attr
        .named_children(&mut cursor)
        .find(|n| n.kind() == "jsx_expression")
        .and_then(|e| expression(&e))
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
        let start = match value.kind() {
            "string" | "template_string" => value.start_byte() + 1,
            "number" => value.start_byte(),
            _ => continue,
        };
        let end = match value.kind() {
            "number" => value.end_byte(),
            _ => value.end_byte().saturating_sub(1),
        };
        let starts = (pair.start_byte(), object.start_byte());
        let key = &source[key.byte_range()];
        out.extend(style_decl(source, key, start..end, starts));
    }
}

pub(super) fn style_decl<'a>(
    source: &'a str,
    key: &str,
    value: Range<usize>,
    (start, block): (usize, usize),
) -> Option<Decl<'a>> {
    let value_start = value.start;
    let text = source.get(value)?;
    (!has_template_syntax(text)).then(|| Decl {
        property: Cow::Owned(kebab_case(key.trim_matches(['"', '\'']))),
        value: text,
        normalized: lowercase(text),
        value_start,
        start,
        block,
        selector: INLINE,
    })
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
