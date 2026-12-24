use crate::context::{self, LintContext, TextNode};
use crate::lang::Lang;
use crate::suppress::comment_body;
use std::collections::HashSet;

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
            if !keep(next) || !continues(ctx, &comments[j], next) {
                break;
            }
            j += 1;
        }
        out.push(&comments[i..=j]);
        i = j + 1;
    }
    out
}

fn continues(ctx: &LintContext, prev: &TextNode, next: &TextNode) -> bool {
    next.line == end_line(prev) + 1 && is_leading(ctx, prev) && is_leading(ctx, next)
}

// a wrapped line starts mid-sentence
pub(crate) fn opens_block(ctx: &LintContext, i: usize) -> bool {
    i == 0 || !continues(ctx, &ctx.comments[i - 1], &ctx.comments[i])
}

// generated marker may follow a license header
pub(crate) fn is_generated(ctx: &LintContext) -> bool {
    let first_code = first_code_byte(ctx.source);
    let header: String = ctx
        .comments
        .iter()
        .take_while(|c| c.start_byte < first_code)
        .map(|c| c.text)
        .collect();
    let lower = header.to_lowercase();
    header.contains("DO NOT EDIT")
        || lower.contains("@generated")
        || (lower.contains("do not edit") && lower.contains("generated"))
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

// Rust doc nodes include the trailing newline
pub(crate) fn end_line(c: &TextNode) -> usize {
    c.line + c.text.trim_end().matches('\n').count()
}

pub(crate) fn is_leading(ctx: &LintContext, c: &TextNode) -> bool {
    context::is_leading(ctx.source, c.start_byte, c.col - 1)
}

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
    "stylelint-",
    "tslint:",
    "oxlint-",
    "istanbul ignore",
    "c8 ignore",
    "v8 ignore",
    "webpackChunkName",
    "webpackIgnore",
    "webpackMode",
    "webpackPrefetch",
    "webpackPreload",
    "@vite-ignore",
    "@__PURE__",
    "#__PURE__",
    "@flow",
    "$Flow",
    "@format",
    "@ts-",
    "@type",
    "@satisfies",
    "@import",
    "@jsx",
    "@jest-",
    "@vitest-",
    "<reference",
    "-*-",
    "noqa",
    "ruff:",
    "flake8:",
    "isort:",
    "yapf:",
    "nosec",
    "pylint:",
    "mypy:",
    "pyright:",
    "pytype:",
    "pyre-",
    "cython:",
    "type: ignore",
    "type:ignore",
    "type: (",
    "fmt:",
    "pragma:",
    "go:",
    "+build",
    "nolint",
];

// tools read these only without a space
const TIGHT_DIRECTIVES: &[&str] = &["#!", "//export ", "//extern ", "//line ", "//lint:"];

pub(crate) fn is_directive(c: &TextNode) -> bool {
    let body = body_of(c.text);
    let body = body.trim_start();
    DIRECTIVES.iter().any(|d| body.starts_with(d))
        || TIGHT_DIRECTIVES.iter().any(|d| c.text.starts_with(d))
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

// godoc is any comment touching a top-level declaration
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
    lines_above(ctx, &decls)
}

// the comment above `import "C"` is C code
pub(crate) fn cgo_preamble_lines(ctx: &LintContext) -> HashSet<usize> {
    if ctx.lang != Lang::Go {
        return HashSet::new();
    }
    let imports: HashSet<usize> = ctx
        .nodes(&["import_spec"])
        .iter()
        .filter(|n| ctx.node_text(n) == "\"C\"")
        .map(|n| n.start_position().row + 1)
        .collect();
    lines_above(ctx, &imports)
}

fn lines_above(ctx: &LintContext, targets: &HashSet<usize>) -> HashSet<usize> {
    blocks(ctx, ctx.comments, |_| true)
        .into_iter()
        .filter(|b| is_leading(ctx, &b[0]) && targets.contains(&(end_line(&b[b.len() - 1]) + 1)))
        .flatten()
        .map(|c| c.line)
        .collect()
}
