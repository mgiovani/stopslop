use crate::comments::{body_of, opens_block};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang};
use crate::registry::RuleDef;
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
        r"(?i)^(?:import(?:ing)?|load(?:ing)?|require|include)\s+(?:the\s+|all\s+)?(?:necessary|required|needed)\s+(?:librar(?:y|ies)|modules?|dependenc(?:y|ies)|packages?|components?|imports?)(?-u:\b)",
    )
    .unwrap()
});

// the tail then explains, not announces
static REASON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[;?]|(?-u:\b)(?:to|because|so|or)(?-u:\b)").unwrap());

fn sits_on_import(ctx: &LintContext, comment_end: usize) -> bool {
    ctx.source[comment_end..]
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//"))
        .is_some_and(|l| l.contains("import") || l.contains("require"))
}

// the restatement rule defers on these
pub(crate) fn owns(ctx: &LintContext, comment: &str, comment_end: usize) -> bool {
    if !RULE.langs.contains(&ctx.lang) {
        return false;
    }
    let body = body_of(comment);
    let body = body.trim();
    RE.find(body)
        .is_some_and(|m| !REASON.is_match(&body[m.end()..]))
        && sits_on_import(ctx, comment_end)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for (i, c) in ctx.comments.iter().enumerate() {
        if !c.is_doc && opens_block(ctx, i) && owns(ctx, c.text, c.end_byte) {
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
            "// Import necessary libraries",
            "// Importing the required modules",
            "/* Load all needed dependencies */",
            "/*\n * Import necessary libraries\n */",
            "// include necessary components for VR",
            "// Import required modules from the Esri library",
        ] {
            let src = format!("{s}\nimport x from 'x';\n");
            assert_eq!(diagnostics_for(&src).len(), 1, "{s}");
        }
        let src = "// Load required modules\n\nconst x = require('x');\n";
        assert_eq!(diagnostics_for(src).len(), 1);
    }

    #[test]
    fn flags_a_later_comment_on_its_own_line() {
        for (src, line) in [
            ("let a = 1;\n\n// load the data\nlet b = 2;\n\n// Import necessary libraries\nimport x from 'x';\n", 6),
            ("let a = 1; // ttl\n// Import necessary libraries\nimport x from 'x';\n", 2),
        ] {
            let lines: Vec<usize> = diagnostics_for(src).iter().map(|d| d.line).collect();
            assert_eq!(lines, [line], "{src}");
        }
    }

    #[test]
    fn ignores_mentions_doc_comments_and_other_objects() {
        for s in [
            "// we import the required modules lazily",
            "// Load the required data",
            "// Import order matters",
            "/** Import required modules before calling. */",
            "// Load the necessary component_id from storage",
        ] {
            let src = format!("{s}\nimport x from 'x';\n");
            assert!(diagnostics_for(&src).is_empty(), "{s}");
        }
    }

    #[test]
    fn ignores_comments_above_other_code() {
        let src = "// Load necessary components\nfunction loadComponents() {}\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn ignores_wrapped_lines_and_reasons() {
        for s in [
            "// Each plugin file is free-standing and has to\n// import the required modules on its own.",
            "// Load required components on demand to keep the bundle small.",
            "// Include needed modules or tree-shaking drops them.",
            "// Import required packages? No, the CDN ships them.",
            "// Import required modules; order matters.",
            "// Load required packages because the CDN is down.",
            "// Include needed modules so the build passes.",
        ] {
            let src = format!("{s}\nimport x from 'x';\n");
            assert!(diagnostics_for(&src).is_empty(), "{s}");
        }
    }
}
