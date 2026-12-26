use super::lexicon::{WHY_MARKERS, WHY_MARKERS_PT_BR};
use super::words::words_of;
use crate::context;
use crate::context::LintContext;
use crate::lang::Lang;
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

const PRAGMA_PREFIXES: &[&str] = &[
    "type:",
    "noqa",
    "pylint",
    "flake8",
    "mypy",
    "pyright",
    "ruff",
    "isort",
    "fmt:",
    "rustfmt",
    "clippy",
    "eslint",
    "prettier",
    "@ts-",
    "ts-",
    "biome",
    "nolint",
    "go:",
    "nosec",
    "pragma",
    "ai-slop-ignore",
    "#!",
    "-*-",
    "coverage",
    "istanbul",
    "safety:",
    "lint:",
];

const REGEX_MARKERS: &[&str] = &[
    "Regex::new",
    "re.compile",
    "regexp.",
    "new RegExp",
    " = /",
    "(/",
    "r\"",
    "r#\"",
    "r'",
];

const CLARIFICATION_SYMBOLS: &[char] = &[
    '=', '<', '>', '+', '*', '{', '}', '[', ']', '|', '&', '^', '%', '\\', '~', '$', '@', '"', '`',
];

const BANNER_PREFIXES: &[char] = &['-', '=', '*', '#', '~', '_', '+', '|'];

static URL_OR_ISSUE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://|www\.|#\d+").unwrap());

pub(super) fn skips_anchor(anchor: &str) -> bool {
    is_symbol_dense(anchor) || REGEX_MARKERS.iter().any(|m| anchor.contains(m))
}

pub(super) fn should_skip(body: &str, raw_head: &str, pt_br: bool) -> bool {
    let body = body.trim();
    if body.ends_with('?') {
        return true;
    }
    // camelCase splitting would fake a multiword sentence
    if body.split_whitespace().count() < 2 {
        return true;
    }
    let words = words_of(body);
    if words.len() > 12 || !words.iter().any(|w| w.chars().any(|c| c.is_alphabetic())) {
        return true;
    }
    if body.starts_with(BANNER_PREFIXES) {
        return true;
    }
    if body.contains(CLARIFICATION_SYMBOLS) || body.contains("()") || has_quote_apostrophe(body) {
        return true;
    }
    if PRAGMA_PREFIXES
        .iter()
        .any(|p| body.starts_with(p) || raw_head.starts_with(p))
    {
        return true;
    }
    if words
        .iter()
        .any(|w| WHY_MARKERS.contains(w) || (pt_br && WHY_MARKERS_PT_BR.contains(w)))
    {
        return true;
    }
    body.contains("n't") || body.contains("n\u{2019}t") || names_url_or_issue(body)
}

// the literals spare most files the regex compile
fn names_url_or_issue(body: &str) -> bool {
    ["://", "www.", "#"].iter().any(|l| body.contains(l)) && URL_OR_ISSUE_RE.is_match(body)
}

fn has_quote_apostrophe(s: &str) -> bool {
    let chars: Vec<char> = s.chars().collect();
    (0..chars.len()).any(|i| {
        matches!(chars[i], '\'' | '\u{2019}')
            && !(i > 0
                && chars[i - 1].is_alphabetic()
                && i + 1 < chars.len()
                && chars[i + 1].is_alphabetic())
    })
}

pub(super) fn is_comment_kind(lang: Lang, kind: &str) -> bool {
    match lang {
        Lang::Rust => kind == "line_comment" || kind == "block_comment",
        Lang::Ts | Lang::Tsx | Lang::Python | Lang::Go => kind == "comment",
        // unreachable: langs is CODE_LANGS only
        Lang::Md | Lang::Mdx | Lang::Txt | Lang::Rst | Lang::Html | Lang::Css | Lang::Image => {
            false
        }
    }
}

// column is a byte offset, so O(1)
pub(super) fn is_leading(ctx: &LintContext, node: Node) -> bool {
    context::is_leading(ctx.source, node.start_byte(), node.start_position().column)
}

pub(super) fn is_symbol_dense(line: &str) -> bool {
    let non_ws: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    if non_ws.is_empty() {
        return false;
    }
    let symbols = non_ws
        .iter()
        .filter(|c| !(c.is_ascii_alphanumeric() || **c == '_'))
        .count();
    symbols * 2 > non_ws.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_guard_agrees_with_the_bare_regex() {
        for body in [
            "see http://a.b",
            "see https://a.b",
            "ftp://a.b",
            "www.a.b",
            "www a",
            "fixes #12",
            "fixes #\u{0663}",
            "issue # 12",
            "plain words",
        ] {
            assert_eq!(
                names_url_or_issue(body),
                URL_OR_ISSUE_RE.is_match(body),
                "{body}"
            );
        }
    }
}
