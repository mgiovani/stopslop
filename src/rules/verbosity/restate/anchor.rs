use super::exempt::{is_comment_kind, is_leading};
use super::words::split_camel;
use super::Scope;
use crate::context::LintContext;
use crate::lang::Lang;
use tree_sitter::Node;

pub(super) fn find_anchor(
    ctx: &LintContext,
    kids: &[Node],
    i: usize,
    j: usize,
    scope: Scope,
) -> Option<(String, bool)> {
    let head = kids[i];
    let tail = kids[j];
    let is_trailing_position = i > 0 && {
        let prev = kids[i - 1];
        !is_comment_kind(ctx.lang, prev.kind())
            && prev.end_position().row == head.start_position().row
    };
    if is_trailing_position {
        let in_body = match scope.kind {
            "block" | "statement_block" | "statement_list" => !scope.python_class_body,
            "field_declaration_list" => ctx.lang == Lang::Rust,
            "class_body" | "interface_body" => matches!(ctx.lang, Lang::Ts | Lang::Tsx),
            _ => false,
        };
        if !in_body {
            return None;
        }
        // a row can hold several statements
        let prev_text = ctx.node_text(&kids[i - 1]);
        return Some((prev_text.rsplit('\n').next()?.to_string(), false));
    }
    if !is_leading(ctx, head) {
        // comments after an else annotate their own row
        return None;
    }

    let raw_next = *kids.get(j + 1)?;
    if is_comment_kind(ctx.lang, raw_next.kind())
        || raw_next.start_position().row != tail.end_position().row + 1
    {
        return None;
    }
    let next = first_real_statement(ctx.lang, raw_next);
    if !is_statement_like(ctx.lang, next.kind()) {
        return None;
    }
    if is_definition_doc_anchor(ctx.lang, next, scope) {
        return None; // a const/module-level/class-attribute declaration is a doc by convention
    }
    let heads_a_run = DECLARATION_KINDS.contains(&next.kind())
        && kids.get(j + 2).is_some_and(|sib| {
            sib.kind() == next.kind() && sib.start_position().row == next.end_position().row + 1
        });
    if heads_a_run {
        return None;
    }
    let text = ctx.node_text(&next);
    let first_line = text.split('\n').next()?;
    // Python folds decorators into the def node
    if first_line.starts_with('@') || first_line.starts_with("#[") || first_line.starts_with("#!") {
        return None;
    }
    // long statements would explain away any comment
    let rows = next.end_position().row - next.start_position().row;
    let compound = rows > 0 && (rows > 10 || first_line.trim_end().ends_with(['{', ':']));
    let anchor = if compound { first_line } else { text };
    Some((anchor.to_string(), compound))
}

const DECLARATION_KINDS: &[&str] = &[
    "const_item",
    "static_item",
    "field_declaration",
    "public_field_definition",
    "property_signature",
];

// piecewise matches of another identifier are coincidence
pub(super) fn names_other_identifier(body_raw: &str, anchor: &str) -> bool {
    let anchor_idents: Vec<Vec<String>> = anchor
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|s| !s.is_empty())
        .map(ident_tokens)
        .collect();
    body_raw
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_'))
        .filter(|w| w.len() > 1 && looks_like_identifier(w))
        .map(ident_tokens)
        .filter(|needle| !needle.is_empty())
        .any(|needle| {
            !anchor_idents.iter().any(|toks| {
                toks.windows(needle.len())
                    .any(|win| win == needle.as_slice())
            })
        })
}

// token match, not substring: TAG vs voltage
fn ident_tokens(ident: &str) -> Vec<String> {
    ident
        .split('_')
        .filter(|p| !p.is_empty())
        .flat_map(split_camel)
        .map(|t| t.to_lowercase())
        .collect()
}

pub(super) fn looks_like_identifier(w: &str) -> bool {
    let all_caps = w.len() >= 3
        && w.chars().any(|c| c.is_ascii_alphabetic())
        && w.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    let mixed = w.chars().any(|c| c.is_ascii_lowercase())
        && w.chars().skip(1).any(|c| c.is_ascii_uppercase());
    w.contains('_') || all_caps || mixed
}

// skip past the name so -= fails
pub(super) fn is_attribute_assignment(code: &str) -> bool {
    let code = code.trim_start();
    let Some(rest) = code
        .strip_prefix("self.")
        .or_else(|| code.strip_prefix("this."))
    else {
        return false;
    };
    let after_name =
        rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    let mut chars = after_name.trim_start().chars();
    matches!(chars.next(), Some('=')) && !matches!(chars.next(), Some('='))
}

fn is_statement_like(lang: Lang, kind: &str) -> bool {
    match kind {
        "attribute_item" | "inner_attribute_item" => false,
        "field_declaration" => lang == Lang::Rust,
        "public_field_definition" | "property_signature" => matches!(lang, Lang::Ts | Lang::Tsx),
        _ => {
            kind.ends_with("_statement")
                || kind.ends_with("_declaration")
                || kind.ends_with("_definition")
                || kind.ends_with("_item")
        }
    }
}

fn is_definition_doc_anchor(lang: Lang, node: Node, scope: Scope) -> bool {
    lang == Lang::Python
        && node.kind() == "expression_statement"
        && (scope.kind == "module" || scope.python_class_body)
}

// wrapper shares its first child's start line
fn first_real_statement(lang: Lang, node: Node) -> Node {
    let mut n = node;
    while !is_statement_like(lang, n.kind()) {
        let mut c = n.walk();
        let Some(first_child) = n.named_children(&mut c).next() else {
            break;
        };
        if first_child.start_position() != n.start_position() {
            break;
        }
        n = first_child;
    }
    n
}
