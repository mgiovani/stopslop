use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang};
use crate::registry::RuleDef;
use crate::suppress::comment_body;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP062",
    name: "Comment narrates the imports",
    tier: Tier::B,
    langs: &[Lang::Ts, Lang::Tsx],
    natlangs: &[NatLang::En],
    default_on: true,
    path_gated: false,
    check,
};

static RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:import(?:ing)?|load(?:ing)?|require|include)\s+(?:the\s+|all\s+)?(?:necessary|required|needed)\s+(?:librar|module|dependenc|package|component|import)",
    )
    .unwrap()
});

// the restatement rule defers on these
pub(crate) fn owns(lang: Lang, comment: &str) -> bool {
    RULE.langs.contains(&lang) && RE.is_match(comment_body(comment))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for c in ctx.comments {
        if !c.is_doc && owns(ctx.lang, c.text) {
            out.push(Diagnostic::at_fix(
                rule,
                ctx,
                c.line,
                c.col,
                "comment announces the imports beneath it",
                "delete it; the import lines say what they load",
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
        p.set_language(&crate::lang::ts_language(Lang::Ts)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, strings, index) = crate::context::extract(&tree, src, Lang::Ts);
        let ctx = LintContext {
            display_path: "test.ts".to_string(),
            source: src,
            index: Some(&index),
            lang: Lang::Ts,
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
    fn flags_import_narration() {
        for s in [
            "// Import necessary libraries\n",
            "// Importing the required modules\n",
            "/* Load all needed dependencies */\n",
            "// include necessary components for VR\n",
        ] {
            assert_eq!(diagnostics_for(s).len(), 1, "{s}");
        }
    }

    #[test]
    fn ignores_mentions_doc_comments_and_other_objects() {
        let src = "// we import the required modules lazily\n// Load the required data\n// Import order matters\n/** Import required modules before calling. */\nfunction f() {}\n";
        assert!(diagnostics_for(src).is_empty());
    }
}
