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
    let starts = std::cell::OnceCell::new();
    let pos = |byte: usize| {
        byte_pos(
            ctx.source,
            starts.get_or_init(|| line_starts(ctx.source)),
            byte,
        )
    };
    let spans = std::cell::OnceCell::new();
    let masked = |byte: usize| prose::span_contains(spans.get_or_init(|| masked_spans(ctx)), byte);
    for m in JSON_CLONE_RE.find_iter(ctx.source) {
        if masked(m.start()) {
            continue;
        }
        let (line, col) = pos(m.start());
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            "hand-rolled deep clone via a JSON round-trip",
            "use `structuredClone(value)`",
        ));
    }

    for m in RANDOM_ID_RE.find_iter(ctx.source) {
        if masked(m.start()) {
            continue;
        }
        let (line, col) = pos(m.start());
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            "id generated from a stringified random float",
            "use `crypto.randomUUID()`",
        ));
    }

    for m in SPLIT_AMP_RE.find_iter(ctx.source) {
        if masked(m.start()) {
            continue;
        }
        let window_end = (m.end() + 400).min(ctx.source.len());
        if SPLIT_EQ_RE.is_match(&ctx.source[m.end()..window_end]) {
            let (line, col) = pos(m.start());
            out.push(Diagnostic::at_fix(
                rule,
                ctx,
                line,
                col,
                "hand-parsed query string",
                "use `new URLSearchParams(search)`",
            ));
        }
    }

    for caps in LEFT_PAD_RE.captures_iter(ctx.source) {
        let whole = caps.get(0).unwrap();
        if masked(whole.start()) {
            continue;
        }
        let ident = &caps[1];
        let body = &caps[2];
        if body.contains("+=") || concat_reassigns(ident, body) {
            let (line, col) = pos(whole.start());
            out.push(Diagnostic::at_fix(
                rule,
                ctx,
                line,
                col,
                "manual left-pad loop",
                "use `String.prototype.padStart`",
            ));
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
