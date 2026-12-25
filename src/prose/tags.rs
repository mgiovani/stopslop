use super::lines::compute_line_col;
use crate::context::TextNode;
use crate::lang::NatLang;
use std::ops::Range;
use std::sync::LazyLock;
use tree_sitter::Node;

pub(super) const SKIP_TAGS: &[&str] = &[
    "pre", "code", "textarea", "template", "svg", "math", "noscript", "script", "style",
];

// allowlist: unknown tags become boundaries, not glue
pub(super) const INLINE_TAGS: &[&str] = &[
    "a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "data", "del", "dfn", "em", "i", "img",
    "ins", "kbd", "mark", "picture", "q", "rp", "rt", "ruby", "s", "samp", "small", "source",
    "span", "strong", "sub", "sup", "time", "u", "var", "wbr",
];

static TEMPLATE_RE: LazyLock<regex::bytes::Regex> = LazyLock::new(|| {
    regex::bytes::Regex::new(r"\{\{[\s\S]*?\}\}|\{%[\s\S]*?%\}|\{#[\s\S]*?#\}").unwrap()
});

// blank templates first: a <b there opens tags
pub(super) fn blank_template_syntax(source: &str) -> String {
    let mut bytes = source.as_bytes().to_vec();
    for m in TEMPLATE_RE.find_iter(source.as_bytes()) {
        for b in &mut bytes[m.range()] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    }
    String::from_utf8(bytes).expect("matches start and end on ASCII delimiters")
}

pub(super) const NON_PARAGRAPH_TAGS: &[&str] = &[
    "li", "ul", "ol", "dl", "dt", "menu", "table", "thead", "tbody", "tfoot", "tr", "td", "th",
    "caption", "option", "optgroup", "select", "button", "label", "legend", "nav", "title", "h1",
    "h2", "h3", "h4", "h5", "h6",
];

pub(super) const FOOTER_TAGS: &[&str] = &["footer", "aside", "nav"];

// read the tree: comments can hold decoy <html>
pub(super) fn detect_html_lang(root: Node, src: &str) -> Option<NatLang> {
    let mut cursor = root.walk();
    let html = root
        .children(&mut cursor)
        .find(|c| c.kind() == "element" && tag_name(*c, src).eq_ignore_ascii_case("html"))?;
    let mut cursor = html.walk();
    let start_tag = html
        .children(&mut cursor)
        .find(|c| matches!(c.kind(), "start_tag" | "self_closing_tag"))?;
    let mut cursor = start_tag.walk();
    let (_, (s, e)) = start_tag
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "attribute")
        .find_map(|attr| {
            attribute_parts(attr, src).filter(|(name, _)| name.eq_ignore_ascii_case("lang"))
        })?;
    NatLang::from_tag(&src[s..e])
}

pub(super) fn tag_name<'s>(element: Node, src: &'s str) -> &'s str {
    let mut cursor = element.walk();
    let tag = element
        .children(&mut cursor)
        .find(|c| matches!(c.kind(), "start_tag" | "self_closing_tag"));
    tag.and_then(|tag| tag.named_child(0))
        .filter(|n| n.kind() == "tag_name")
        .map(|n| &src[n.byte_range()])
        .unwrap_or_default()
}

pub(super) fn has_tag(set: &[&str], tag: &str) -> bool {
    set.iter().any(|t| t.eq_ignore_ascii_case(tag))
}

pub(super) fn heading_level(tag: &str) -> Option<usize> {
    match tag.as_bytes() {
        [b'h' | b'H', d @ b'1'..=b'6'] => Some(usize::from(d - b'0')),
        _ => None,
    }
}

// an empty value has no value node
pub(super) fn attribute_parts<'s>(attr: Node, src: &'s str) -> Option<(&'s str, (usize, usize))> {
    let mut cursor = attr.walk();
    let mut name = "";
    let mut value = None;
    for child in attr.named_children(&mut cursor) {
        match child.kind() {
            "attribute_name" => name = &src[child.byte_range()],
            "attribute_value" => value = Some(child.byte_range()),
            "quoted_attribute_value" => {
                value = child
                    .named_child(0)
                    .filter(|v| v.kind() == "attribute_value")
                    .map(|v| v.byte_range());
            }
            _ => {}
        }
    }
    value.map(|r| (name, (r.start, r.end)))
}

pub(crate) fn html_comments(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        let start = at + text[at..].find("<!--")?;
        let body = start + "<!--".len();
        at = body + text[body..].find("-->")? + "-->".len();
        Some(start..at)
    })
}

// bytes changed by masking mean a code example
pub(super) fn scan_visible_comments<'a>(
    source: &'a str,
    masked: &str,
    line_starts: &[usize],
) -> Vec<TextNode<'a>> {
    let mut out = Vec::new();
    for whole in html_comments(source) {
        if masked[whole.clone()] == source[whole.clone()] {
            let (line, col) = compute_line_col(line_starts, source, whole.start);
            out.push(TextNode {
                text: &source[whole.clone()],
                start_byte: whole.start,
                end_byte: whole.end,
                line,
                col,
                is_doc: false,
            });
        }
    }
    out
}
