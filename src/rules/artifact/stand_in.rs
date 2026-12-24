use super::demo_block;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang, CODE_LANGS};
use crate::registry::RuleDef;
use crate::suppress::comment_body;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP050",
    name: "Comment narrates a stand-in",
    tier: Tier::B,
    langs: CODE_LANGS,
    natlangs: &[NatLang::En],
    default_on: true,
    path_gated: false,
    check,
};

static RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(would go (?-u:\b)here(?-u:\b)|(logic|code|implementation) goes (?-u:\b)here(?-u:\b)|replace with (real|actual|your) |in a real(-world)? (scenario|application|world|system)|for demonstration( purposes)?|simulated? (data|response|delay|the (data|response|process))|for illustration|(this is a )?placeholder (for the (actual|real)|implementation|function|(?-u:\b)logic(?-u:\b))|implement (the|this|your) \w+( \w+){0,4} ((?-u:\b)logic(?-u:\b)|(?-u:\b)here(?-u:\b))|your (code|(?-u:\b)logic(?-u:\b)|implementation) (?-u:\b)here(?-u:\b))",
    )
    .unwrap()
});

static INVITATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:(?:can|could|may|would) be (?:added|implemented|placed|inserted|extended) here(?-u:\b)|^here,? (?:you|we)(?:'d|'ll)? (?:would|could|might|typically|normally)(?-u:\b))",
    )
    .unwrap()
});

static SIMULATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^simulat(?:e|es|ed|ing)(?-u:\b)").unwrap());

// the restatement rule defers on these
pub(crate) fn owns(comment: &str) -> bool {
    let body = comment_body(comment);
    RE.is_match(comment)
        || SIMULATION.is_match(body)
        || (INVITATION.is_match(body) && !demo_block::owns(body))
}

// godoc opens with the declared name
fn is_go_doc_of_name(ctx: &LintContext, comment: &str, line: usize) -> bool {
    if ctx.lang != Lang::Go {
        return false;
    }
    let Some(name) = comment_body(comment).split_whitespace().next() else {
        return false;
    };
    let Some(mut decl) = ctx
        .source
        .lines()
        .skip(line)
        .find(|l| !l.trim_start().starts_with("//"))
    else {
        return false;
    };
    if let Some(rest) = decl.strip_prefix("func (") {
        decl = rest.split_once(") ").map_or("", |(_, method)| method);
    } else {
        for keyword in ["func ", "type ", "var ", "const "] {
            decl = decl.strip_prefix(keyword).unwrap_or(decl);
        }
    }
    decl.strip_prefix(name)
        .is_some_and(|r| r.starts_with(['(', '[', ' ']))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for c in ctx.comments {
        if !c.is_doc && owns(c.text) && !is_go_doc_of_name(ctx, c.text, c.line) {
            out.push(Diagnostic::at(
                rule,
                ctx,
                c.line,
                c.col,
                "comment says the code beneath it is a placeholder, simulation or demo",
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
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
    fn flags_stand_in_narration() {
        for s in [
            "// Actual logic would go here\nfunction f() {}\n",
            "// In a real-world scenario this would call the API\nfunction f() {}\n",
            "// Simulate the response\nfunction f() {}\n",
            "// Replace with your actual key\nconst k = 1;\n",
            "// Implement the retry logic here\nfunction f() {}\n",
            "// for demonstration purposes only\nfunction f() {}\n",
        ] {
            assert_eq!(diagnostics_for(s).len(), 1, "{s}");
        }
    }

    #[test]
    fn flags_openers_and_invitations() {
        for s in [
            "// Simulating a slow disk\n",
            "/* Simulated latency */\n",
            "// More fields can be added here\n",
            "// Here you would call the API\n",
            "// Here, we typically save it\n",
        ] {
            assert_eq!(diagnostics_for(s).len(), 1, "{s}");
        }
    }

    #[test]
    fn ignores_openers_elsewhere() {
        let src = "// the simulator simulates a disk\n// Simulator state\n// Here we check the bounds\n// from here you could see it\n// Example usage can be added here\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn ignores_words_containing_here_or_logic() {
        let src = "// thereby closing the socket\n// the logician's proof\n// wherever the cache lives\nfunction f() {}\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn ignores_doc_comments() {
        let src = "/** Logic goes here when the feature flag is set. */\nfunction f() {}\n";
        assert!(diagnostics_for(src).is_empty());
    }
}
