use crate::context::{self, LintContext, TextNode};
use crate::lang::Lang;
use crate::suppress::comment_body;
use std::collections::HashSet;

/// Consecutive own-line comments read as one comment, so they are judged as one.
pub(crate) fn blocks<'c, 'a>(
    ctx: &LintContext<'a>,
    comments: &'c [TextNode<'a>],
    keep: impl Fn(&TextNode) -> bool,
) -> Vec<&'c [TextNode<'a>]> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < comments.len() {
        if !keep(&comments[i]) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < comments.len() {
            let next = &comments[j + 1];
            let continues = keep(next)
                && next.line == end_line(&comments[j]) + 1
                && is_leading(ctx, &comments[j])
                && is_leading(ctx, next);
            if !continues {
                break;
            }
            j += 1;
        }
        out.push(&comments[i..=j]);
        i = j + 1;
    }
    out
}

/// The `DO NOT EDIT` / `@generated` marker may follow a license header (protoc-gen-go does), so
/// every comment ahead of the first line of code is checked.
pub(crate) fn is_generated(ctx: &LintContext) -> bool {
    let first_code = first_code_byte(ctx.source);
    ctx.comments
        .iter()
        .take_while(|c| c.start_byte < first_code)
        .any(|c| {
            let t = c.text.to_lowercase();
            t.contains("do not edit") || t.contains("@generated")
        })
}

fn first_code_byte(source: &str) -> usize {
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let t = line.trim_start();
        let header = t.is_empty()
            || t.starts_with("//")
            || t.starts_with('#')
            || t.starts_with("/*")
            || t.starts_with('*');
        if !header {
            return offset;
        }
        offset += line.len();
    }
    offset
}

/// tree-sitter-rust ends a `///` node after its newline, which is not another line of comment.
pub(crate) fn end_line(c: &TextNode) -> usize {
    c.line + c.text.trim_end().matches('\n').count()
}

fn is_leading(ctx: &LintContext, c: &TextNode) -> bool {
    context::is_leading(ctx.source, c.start_byte, c.col - 1)
}

/// Rustdoc ignores `////` banners and the empty `/**/`, though `TextNode::is_doc` is true.
pub(crate) fn is_doc(c: &TextNode) -> bool {
    c.is_doc && !c.text.starts_with("////") && c.text != "/**/"
}

pub(crate) fn is_license_header(block: &[TextNode]) -> bool {
    block[0].line <= 3
        && block.iter().any(|c| {
            let lower = c.text.to_lowercase();
            ["copyright", "license", "spdx"]
                .iter()
                .any(|w| lower.contains(w))
        })
}

const DIRECTIVES: &[&str] = &[
    "ai-slop-ignore",
    "eslint-",
    "prettier-ignore",
    "biome-ignore",
    "@ts-",
    "@type",
    "@satisfies",
    "@import",
    "@jsx",
    "@jest-",
    "@vitest-",
    "<reference",
    "noqa",
    "ruff:",
    "pylint:",
    "mypy:",
    "pyright:",
    "type: ignore",
    "fmt:",
    "pragma:",
    "go:",
    "+build",
    "nolint",
];

pub(crate) fn is_directive(c: &TextNode) -> bool {
    let body = comment_body(c.text);
    DIRECTIVES.iter().any(|d| body.starts_with(d))
}

pub(crate) fn body_of(raw: &str) -> String {
    let body = comment_body(raw);
    if !raw.trim_start().starts_with("/*") {
        return body.to_string();
    }
    body.strip_suffix("*/")
        .unwrap_or(body)
        .lines()
        .map(|l| l.trim().strip_prefix('*').map_or(l.trim(), str::trim))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn word_count(raw: &str) -> usize {
    body_of(raw)
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Go has no doc-comment syntax: godoc is whatever comment touches a top-level declaration.
pub(crate) fn godoc_lines(ctx: &LintContext) -> HashSet<usize> {
    if ctx.lang != Lang::Go {
        return HashSet::new();
    }
    let decls: HashSet<usize> = ctx
        .nodes(&[
            "package_clause",
            "function_declaration",
            "method_declaration",
            "type_declaration",
            "const_declaration",
            "var_declaration",
        ])
        .iter()
        .filter(|n| n.parent().is_some_and(|p| p.kind() == "source_file"))
        .map(|n| n.start_position().row + 1)
        .collect();
    blocks(ctx, ctx.comments, |c| !is_directive(c))
        .into_iter()
        .filter(|b| is_leading(ctx, &b[0]) && decls.contains(&(end_line(&b[b.len() - 1]) + 1)))
        .flatten()
        .map(|c| c.line)
        .collect()
}
