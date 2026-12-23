use super::{accepted, Candidate};
use crate::context::LintContext;
use crate::prose::{decode_entity, span_contains};
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

static LITERAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[·•→]").unwrap());

static ESCAPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\u([0-9a-fA-F]{4})|\\u\{([0-9a-fA-F]{1,6})\}|\\x([0-9a-fA-F]{2})").unwrap()
});

pub(super) fn typescript_glyphs(ctx: &LintContext) -> Vec<(usize, char)> {
    let mut candidates: Vec<Candidate> = Vec::new();
    let jsx_attr_strings = jsx_attribute_strings(ctx);
    for s in ctx.strings {
        candidates.extend(literals(s.text, s.start_byte));
        if !jsx_attr_strings.contains(&s.start_byte) {
            candidates.extend(decoded(&ESCAPE, s.text, s.start_byte, decode_escape));
        }
    }
    for n in ctx.nodes(&["jsx_text"]) {
        candidates.extend(literals(ctx.node_text(&n), n.start_byte()));
    }
    for n in ctx.nodes(&["html_character_reference"]) {
        candidates.push((
            n.start_byte(),
            n.end_byte(),
            decode_entity(ctx.node_text(&n)),
        ));
    }
    accepted(ctx.source, candidates)
}

// JSX attribute strings are verbatim, no escapes
fn jsx_attribute_strings(ctx: &LintContext) -> BTreeSet<usize> {
    ctx.nodes(&["jsx_attribute"])
        .into_iter()
        .flat_map(|attr| {
            let mut cursor = attr.walk();
            attr.named_children(&mut cursor)
                .filter(|c| c.kind() == "string")
                .map(|c| c.start_byte())
                .collect::<Vec<_>>()
        })
        .collect()
}

pub(super) fn string_glyphs(ctx: &LintContext) -> Vec<(usize, char)> {
    let docstrings: Vec<(usize, usize)> = ctx
        .strings
        .iter()
        .filter(|s| s.is_doc)
        .map(|s| (s.start_byte, s.end_byte))
        .collect();
    let mut candidates = Vec::new();
    for node in ctx.nodes(&[
        "string_content",
        "interpreted_string_literal_content",
        "raw_string_literal_content",
    ]) {
        if !span_contains(&docstrings, node.start_byte()) {
            candidates.extend(literals(ctx.node_text(&node), node.start_byte()));
        }
    }
    accepted(ctx.source, candidates)
}

pub(super) fn literals(text: &str, offset: usize) -> impl Iterator<Item = Candidate> + '_ {
    LITERAL.find_iter(text).map(move |m| {
        (
            offset + m.start(),
            offset + m.end(),
            m.as_str().chars().next(),
        )
    })
}

pub(super) fn decoded<'a>(
    re: &'a Regex,
    text: &'a str,
    offset: usize,
    decode: fn(&str) -> Option<char>,
) -> impl Iterator<Item = Candidate> + 'a {
    re.find_iter(text)
        .map(move |m| (offset + m.start(), offset + m.end(), decode(m.as_str())))
}

fn decode_escape(escape: &str) -> Option<char> {
    let hex = escape
        .trim_start_matches(['\\', 'u', 'x'])
        .trim_matches(['{', '}']);
    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
}
