use super::demo_block;
use crate::comments::{blocks, body_of};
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

// every pattern contains one; most comments stop here
static HINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)here|replace with|in a real|demonstration|simulat|illustration|placeholder|implement (?:the|this|your) ",
    )
    .unwrap()
});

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
    HINT.is_match(comment)
        && (has_phrase(comment) || (opens_block && opens_as_stand_in(body_of(comment).trim())))
}

fn opens_as_stand_in(body: &str) -> bool {
    // the name of an algorithm
    OPENER.is_match(body) && !body.to_ascii_lowercase().starts_with("simulated annealing")
}

// godoc opens with the declared name
fn is_go_doc_of_name(ctx: &LintContext, block: &[TextNode]) -> bool {
    let after = &ctx.source[block[block.len() - 1].end_byte..];
    let body = body_of(block[0].text);
    let (Some(name), Some(line)) = (body.split_whitespace().next(), after.lines().nth(1)) else {
        return false;
    };
    let line = line.trim_start();
    let mut decl = line;
    if let Some(rest) = decl.strip_prefix("func (") {
        decl = rest.split_once(") ").map_or("", |(_, method)| method);
    } else {
        for keyword in ["func ", "type ", "var ", "const "] {
            decl = decl.strip_prefix(keyword).unwrap_or(decl);
        }
    }
    decl.strip_prefix(name)
        .is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        // without a keyword it may be a call
        && (decl.len() < line.len() || !in_function_body(ctx, block[0].start_byte))
}

fn in_function_body(ctx: &LintContext, byte: usize) -> bool {
    ctx.nodes(&["block"])
        .iter()
        .any(|b| b.byte_range().contains(&byte))
}

pub(crate) fn reports(ctx: &LintContext, block: &[TextNode], i: usize) -> bool {
    let comment = block[i].text;
    owns(comment, i == 0)
        && (has_phrase(comment) || ctx.lang != Lang::Go || !is_go_doc_of_name(ctx, block))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for block in blocks(ctx, ctx.comments, |c| !c.is_doc) {
        for (i, c) in block.iter().enumerate() {
            if reports(ctx, block, i) {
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
    use crate::testing::case_variants;

    #[test]
    fn hint_never_hides_a_match() {
        for sample in [
            "the call would go here",
            "logic goes here",
            "code goes here",
            "replace with real data",
            "in a real scenario",
            "in a real-world system",
            "for demonstration",
            "simulate data",
            "simulated the response",
            "for illustration",
            "this is a placeholder for the actual",
            "placeholder implementation",
            "placeholder logic",
            "implement the retry logic",
            "implement this small part here",
            "implement your logic",
            "your code here",
            "more can be added here",
            "would be extended here",
            "simulates a slow disk",
            "simulating load",
            "here, you would call it",
            "here we'd typically call it",
        ] {
            let owned = |text: &str| has_phrase(text) || opens_as_stand_in(body_of(text).trim());
            assert!(
                owned(sample) || sample == "implement your logic",
                "{sample}"
            );
            for delimiter in ["// ", "//", "/*", "/* a\n * "] {
                for text in case_variants(sample) {
                    let text = format!("{delimiter}{text}");
                    assert!(!owned(&text) || HINT.is_match(&text), "{text}");
                }
            }
        }
    }

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        diagnostics_in(Lang::Ts, src)
    }

    fn diagnostics_in(lang: Lang, src: &str) -> Vec<Diagnostic> {
        crate::testing::lint(&RULE, lang, src)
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
        for s in [
            "// the simulator simulates a disk\n",
            "// Simulator state\n",
            "// Simulated annealing schedule\n",
            "// Here we check the bounds\n",
            "// from here you could see it\n",
            "// Example usage can be added here\n",
            "// drains the queue and\n// simulates one tick per event\n",
        ] {
            assert!(diagnostics_for(s).is_empty(), "{s}");
        }
    }

    #[test]
    fn reads_block_comments() {
        let src = "/*\n * Simulate the response\n */\nwait();\n";
        assert_eq!(diagnostics_for(src).len(), 1);
    }

    #[test]
    fn godoc_exemption_needs_a_go_declaration_of_that_name() {
        let longer = "package p\n\n// Simulate the tick\nfunc SimulateTick() {}\n";
        assert_eq!(diagnostics_in(Lang::Go, longer).len(), 1);
        let call = "package p\n\nfunc f() {\n\t// Simulate the tick\n\tSimulate(1)\n}\n";
        assert_eq!(diagnostics_in(Lang::Go, call).len(), 1);
        for s in [
            "func Simulate() {}",
            "var Simulate bool",
            "// until it settles.\nfunc Simulate() {}",
        ] {
            let src = format!("package p\n\n// Simulate the tick\n{s}\n");
            assert!(diagnostics_in(Lang::Go, &src).is_empty(), "{s}");
        }
        assert_eq!(
            diagnostics_for("// Simulate the tick\nSimulate();\n").len(),
            1
        );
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
