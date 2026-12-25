use crate::comments::{blocks, body_of};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang};
use crate::registry::RuleDef;
use crate::rules::artifact::stand_in;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP068",
    name: "Template phrasing in a Go comment",
    tier: Tier::B,
    langs: &[Lang::Go],
    natlangs: &[NatLang::En],
    default_on: true,
    path_gated: false,
    check,
};

static OPENER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:\w+ initializes a new(?-u:\b)|(?:(?:a|an|the) )?(?:main|helper|utility|wrapper|dummy|mock) function(?: (?:to|that|for|which)(?-u:\b)|[.:]?$))",
    )
    .unwrap()
});

static PADDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)represents the structure of(?-u:\b)").unwrap());

// a pronoun describes a step, not a declaration
fn opens_with_pronoun(body: &str) -> bool {
    body.split_whitespace()
        .next()
        .is_some_and(|w| w.eq_ignore_ascii_case("this") || w.eq_ignore_ascii_case("it"))
}

// the restatement rule defers on these
pub(crate) fn owns(lang: Lang, comment: &str, opens_block: bool) -> bool {
    if lang != Lang::Go {
        return false;
    }
    let body = body_of(comment);
    let body = body.trim();
    PADDING.is_match(body) || (opens_block && !opens_with_pronoun(body) && OPENER.is_match(body))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for block in blocks(ctx, ctx.comments, |_| true) {
        for (i, c) in block.iter().enumerate() {
            if owns(ctx.lang, c.text, i == 0) && !stand_in::reports(ctx, block, i) {
                out.push(Diagnostic::at_fix(
                    rule,
                    ctx,
                    c.line,
                    c.col,
                    "go comment fills a template instead of describing the declaration",
                    "say what it does that its name and signature do not",
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Parser;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(Lang::Go)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, strings, index) = crate::context::extract(&tree, src, Lang::Go);
        let ctx = LintContext {
            display_path: "test.go".to_string(),
            source: src,
            index: Some(&index),
            lang: Lang::Go,
            comments: &comments,
            strings: &strings,
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: None,
            image: None,
            style: None,
            natlangs: crate::lang::ALL_NATLANGS,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    #[test]
    fn flags_template_phrasing() {
        for s in [
            "// NewStore initializes a new Store.\n",
            "// Helper function to reverse a string\n",
            "// main function\n",
            "// The utility function for parsing\n",
            "// User represents the structure of a user.\n",
        ] {
            assert_eq!(diagnostics_for(s).len(), 1, "{s}");
        }
    }

    #[test]
    fn ignores_plain_godoc_and_mid_sentence_mentions() {
        for s in [
            "// NewStore returns a new Store.\n",
            "// Store represents a key-value store.\n",
            "// Init initializes the cache.\n",
            "// Reset initializes a newline buffer.\n",
            "// calls the helper function twice\n",
            "// Helper functions live below\n",
            "// misrepresents the structure of the tree\n",
        ] {
            assert!(diagnostics_for(s).is_empty(), "{s}");
        }
    }

    #[test]
    fn reads_block_comments() {
        for s in [
            "/* main function */\n",
            "/*\n * Helper function to add.\n */\n",
        ] {
            assert_eq!(diagnostics_for(s).len(), 1, "{s}");
        }
    }

    #[test]
    fn keeps_what_the_stand_in_rule_lets_through() {
        let src = "package p\n\n// Simulated initializes a new clock.\nfunc Simulated() {}\n";
        assert_eq!(diagnostics_for(src).len(), 1);
    }

    #[test]
    fn ignores_wrapped_lines_and_ordinary_uses() {
        for s in [
            "// Middleware goes on the\n// wrapper function returned here.\n",
            "// Each\n// shard initializes a new arena lazily.\n",
            "// The wrapper function must be called with the lock held.\n",
            "// Main function values are compared by pointer.\n",
            "// This initializes a new session when the cookie is stale.\n",
            "// It initializes a new session when the cookie is stale.\n",
            "// it initializes a new session on demand\n",
            "// Helper function to simulate the response\n",
        ] {
            assert!(diagnostics_for(s).is_empty(), "{s}");
        }
    }
}
