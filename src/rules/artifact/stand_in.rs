use super::demo_block;
use crate::comments::blocks;
use crate::context::{LintContext, TextNode};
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
        r"(?i)(?:can|could|may|would) be (?:added|implemented|placed|inserted|extended) here(?-u:\b)",
    )
    .unwrap()
});

static OPENER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:simulat(?:e|es|ed|ing)|here,? (?:you|we)(?:'d|'ll)? (?:would|could|might|typically|normally))(?-u:\b)",
    )
    .unwrap()
});

fn has_phrase(comment: &str) -> bool {
    RE.is_match(comment)
        || (INVITATION.is_match(comment) && !demo_block::owns(comment_body(comment)))
}

// the restatement rule defers on these
pub(crate) fn owns(comment: &str, opens_block: bool) -> bool {
    has_phrase(comment) || (opens_block && OPENER.is_match(comment_body(comment)))
}

// godoc opens with the declared name
fn is_go_doc_of_name(ctx: &LintContext, block: &[TextNode]) -> bool {
    let after = &ctx.source[block[block.len() - 1].end_byte..];
    let (Some(name), Some(line)) = (
        comment_body(block[0].text).split_whitespace().next(),
        after.lines().nth(1),
    ) else {
        return false;
    };
    let mut decl = line.trim_start();
    if let Some(rest) = decl.strip_prefix("func (") {
        decl = rest.split_once(") ").map_or("", |(_, method)| method);
    } else {
        for keyword in ["func ", "type ", "var ", "const "] {
            decl = decl.strip_prefix(keyword).unwrap_or(decl);
        }
    }
    decl.strip_prefix(name)
        .is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for block in blocks(ctx, ctx.comments, |c| !c.is_doc) {
        for (i, c) in block.iter().enumerate() {
            let godoc = || ctx.lang == Lang::Go && is_go_doc_of_name(ctx, block);
            if owns(c.text, i == 0) && (has_phrase(c.text) || !godoc()) {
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
        let src = "// the simulator simulates a disk\n// Simulator state\n// Here we check the bounds\n// from here you could see it\n// Example usage can be added here\n// drains the queue and\n// simulates one tick per event\n";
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
