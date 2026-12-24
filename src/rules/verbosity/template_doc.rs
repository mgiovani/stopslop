use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang};
use crate::registry::RuleDef;
use crate::suppress::comment_body;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP068",
    name: "Template phrasing in a Go doc comment",
    tier: Tier::B,
    langs: &[Lang::Go],
    natlangs: &[NatLang::En],
    default_on: true,
    path_gated: false,
    check,
};

static RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^\w+ initializes a new(?-u:\b)|^(?:(?:a|an|the) )?(?:main|helper|utility|wrapper|dummy|mock) function(?-u:\b)|(?-u:\b)represents the structure of(?-u:\b))",
    )
    .unwrap()
});

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for c in ctx.comments {
        if RE.is_match(comment_body(c.text)) {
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
        let src = "// NewStore returns a new Store.\n// Store represents a key-value store.\n// Init initializes the cache.\n// it then initializes a new one\n// calls the helper function twice\n// Helper functions live below\n// misrepresents the structure of the tree\n";
        assert!(diagnostics_for(src).is_empty());
    }
}
