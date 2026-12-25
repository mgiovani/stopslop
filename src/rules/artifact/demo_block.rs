use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, CODE_LANGS};
use crate::registry::RuleDef;
use crate::suppress::comment_body;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP051",
    name: "Comment announces demo code",
    tier: Tier::B,
    langs: CODE_LANGS,
    natlangs: &[NatLang::En],
    default_on: true,
    path_gated: false,
    check,
};

// both patterns open like this; cheaper to compile
static HINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?:creat|generat|defin|build|initiali[sz]|instantiat|mak)(?:e|ing) )?(?:some |a |an |the )?(?:sample|example|dummy|mock|synthetic|test) ",
    )
    .unwrap()
});

static USAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:(?:example|sample|test) usage|example \d+:)").unwrap());

static DATA_ANNOUNCEMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?:(?:creat|generat|defin|build|initiali[sz]|instantiat|mak)(?:e|ing) )?(?:some |a |an |the )?(?:sample|example|dummy|mock|synthetic) (?:data|dataset|dataframe|input|inputs|values|records|users|payload|response|responses|config|configuration|entries|database)|(?:creat|generat|defin|build|initiali[sz]|instantiat|mak)(?:e|ing) (?:some |a |an |the )?(?:sample|example|dummy|mock|synthetic) )",
    )
    .unwrap()
});

pub(crate) fn owns(body: &str) -> bool {
    HINT.is_match(body) && (USAGE.is_match(body) || DATA_ANNOUNCEMENT.is_match(body))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for c in ctx.comments {
        if c.is_doc {
            continue;
        }
        if owns(comment_body(c.text)) {
            out.push(Diagnostic::at(
                rule,
                ctx,
                c.line,
                c.col,
                "comment opens with an example-usage or sample-data announcement",
            ));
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
        let matches = |text: &str| USAGE.is_match(text) || DATA_ANNOUNCEMENT.is_match(text);
        let mut samples = ["example usage", "sample usage", "test usage", "example 1:"]
            .map(String::from)
            .to_vec();
        for verb in [
            "",
            "create ",
            "generating ",
            "define ",
            "building ",
            "initialise ",
            "initializing ",
            "instantiate ",
            "making ",
        ] {
            for article in ["", "some ", "a ", "an ", "the "] {
                for kind in ["sample", "example", "dummy", "mock", "synthetic"] {
                    samples.push(format!("{verb}{article}{kind} records"));
                }
            }
        }
        for sample in samples {
            assert!(matches(&sample), "{sample}");
            for text in case_variants(&sample) {
                assert!(!matches(&text) || HINT.is_match(&text), "{text}");
            }
        }
    }

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        crate::testing::lint(&RULE, Lang::Ts, src)
    }

    #[test]
    fn flags_usage_and_data_announcements() {
        for s in [
            "// Example usage:\nfoo();\n",
            "// sample usage\n",
            "// Example 2: two users\nfoo();\n",
            "// Create sample data\nconst d = [];\n",
            "// Mock response\nconst r = {};\n",
            "// Generating a dummy dataset\nconst d = [];\n",
        ] {
            assert_eq!(diagnostics_for(s).len(), 1, "{s}");
        }
    }

    #[test]
    fn ignores_mid_comment_mentions_and_doc_comments() {
        let src = "// see the example usage in the README\n// fixtures hold the mock data\n/** Example usage: call f() */\nfunction f() {}\n";
        assert!(diagnostics_for(src).is_empty());
    }
}
