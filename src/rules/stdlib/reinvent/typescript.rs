use super::{byte_pos, line_starts, masked_spans};
use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::prose;
use crate::registry::RuleDef;
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

// --- TypeScript / TSX ---

static JSON_CLONE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"JSON\.parse\s*\(\s*JSON\.stringify\s*\(").unwrap());
static RANDOM_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Math\.random\s*\(\s*\)\s*\.\s*toString\s*\(\s*36\s*\)").unwrap());
static SPLIT_AMP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\.split\s*\(\s*['"]&['"]\s*\)"#).unwrap());
static SPLIT_EQ_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\.split\s*\(\s*['"]=['"]\s*\)"#).unwrap());
static LEFT_PAD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"while\s*\(\s*(\w+)\.length\s*<[^)]*\)\s*\{([^{}]*)\}").unwrap());

pub(super) fn check_ts(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let source = ctx.source;
    let spans = std::cell::OnceCell::new();
    let masked = |byte: usize| prose::span_contains(spans.get_or_init(|| masked_spans(ctx)), byte);
    let starts = std::cell::OnceCell::new();
    let starts_of =
        |re: &Regex| -> Vec<usize> { re.find_iter(source).map(|m| m.start()).collect() };
    let text_tells = [
        (
            starts_of(&JSON_CLONE_RE),
            "hand-rolled deep clone via a JSON round-trip",
            "use `structuredClone(value)`",
        ),
        (
            starts_of(&RANDOM_ID_RE),
            "id generated from a stringified random float",
            "use `crypto.randomUUID()`",
        ),
        (
            query_splits(source, &masked),
            "hand-parsed query string",
            "use `new URLSearchParams(search)`",
        ),
        (
            left_pads(source),
            "manual left-pad loop",
            "use `String.prototype.padStart`",
        ),
    ];
    for (bytes, message, fix) in text_tells {
        for byte in bytes.into_iter().filter(|&b| !masked(b)) {
            let starts = starts.get_or_init(|| line_starts(source));
            let (line, col) = byte_pos(source, starts, byte);
            out.push(Diagnostic::at_fix(rule, ctx, line, col, message, fix));
        }
    }

    for node in ctx.nodes(&["new_expression"]) {
        let Some(ctor) = node.child_by_field_name("constructor") else {
            continue;
        };
        if ctx.node_text(&ctor) != "Promise" {
            continue;
        }
        if contains_call_named(ctx, node, "setTimeout") {
            let (line, col) = ctx.pos(&node);
            out.push(Diagnostic::at_fix(
                rule,
                ctx,
                line,
                col,
                "promise-wrapped `setTimeout` used as a sleep",
                "use `setTimeout` from `node:timers/promises`",
            ));
        }
    }
}

fn query_splits(source: &str, masked: &impl Fn(usize) -> bool) -> Vec<usize> {
    SPLIT_AMP_RE
        .find_iter(source)
        // masked matches must never reach the slice
        .filter(|m| !masked(m.start()))
        .filter(|m| {
            let window_end = (m.end() + 400).min(source.len());
            SPLIT_EQ_RE.is_match(&source[m.end()..window_end])
        })
        .map(|m| m.start())
        .collect()
}

fn left_pads(source: &str) -> Vec<usize> {
    LEFT_PAD_RE
        .captures_iter(source)
        .filter(|caps| caps[2].contains("+=") || concat_reassigns(&caps[1], &caps[2]))
        .map(|caps| caps.get(0).unwrap().start())
        .collect()
}

// textual check avoids compiling regex per call
fn concat_reassigns(ident: &str, body: &str) -> bool {
    let Some(after_ident) = body.split_once(ident).map(|(_, rest)| rest) else {
        return false;
    };
    let Some(rhs) = after_ident.split_once('=').map(|(_, rest)| rest) else {
        return false;
    };
    let stop = rhs.find(';').unwrap_or(rhs.len());
    rhs[..stop].contains('+')
}

fn contains_call_named(ctx: &LintContext, node: Node, name: &str) -> bool {
    if node.kind() == "call_expression" {
        if let Some(f) = node.child_by_field_name("function") {
            if ctx.node_text(&f) == name {
                return true;
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if contains_call_named(ctx, child, name) {
            return true;
        }
    }
    false
}
