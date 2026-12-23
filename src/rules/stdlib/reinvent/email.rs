use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::lang::Lang;
use crate::registry::RuleDef;
use regex::Regex;
use std::sync::LazyLock;

// --- All languages: bespoke email-validation regex ---

// A hand-character-classed `@`-matcher, e.g. `[^\s@]+@[^\s@]+` or `[A-Za-z0-9._%+-]+@...`.
static CHAR_CLASS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\^?[^\]\r\n]{1,40}\]").unwrap());

fn looks_like_email_regex(text: &str) -> bool {
    if !text.contains('@') {
        return false;
    }
    CHAR_CLASS_RE
        .find_iter(text)
        .any(|m| m.as_str().contains("\\s@") || m.as_str().contains("A-Za-z0-9"))
}

// in_comment_or_string would reject every string literal
pub(super) fn check_email_regex(
    rule: &'static RuleDef,
    ctx: &LintContext,
    out: &mut Vec<Diagnostic>,
) {
    for s in ctx.strings {
        if s.is_doc {
            continue;
        }
        if looks_like_email_regex(s.text) {
            out.push(Diagnostic::at_fix(
                rule,
                ctx,
                s.line,
                s.col,
                "bespoke email-validation regex",
                "check for a single `@`, then confirm by sending mail",
            ));
        }
    }
    if matches!(ctx.lang, Lang::Ts | Lang::Tsx) {
        for node in ctx.nodes(&["regex"]) {
            if looks_like_email_regex(ctx.node_text(&node)) {
                let (line, col) = ctx.pos(&node);
                out.push(Diagnostic::at_fix(
                    rule,
                    ctx,
                    line,
                    col,
                    "bespoke email-validation regex",
                    "check for a single `@`, then confirm by sending mail",
                ));
            }
        }
    }
}
