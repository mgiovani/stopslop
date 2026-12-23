use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, CODE_LANGS};
use crate::registry::RuleDef;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP060",
    name: "Prose line outside a comment",
    tier: Tier::B,
    langs: CODE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

// indented prose is usually JSX text
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^\p{Lu}[\p{L}'\u{2019}]*,?(?: +[(`*]*[\p{L}\p{N}][^\s={}\[\]"<>|&\\;]*){3,}[.:!?]\s*$"#,
    )
    .unwrap()
});

// pre-order start rows ascend, so nested errors dedupe
fn error_rows(ctx: &LintContext) -> Vec<usize> {
    ctx.nodes(&["ERROR"])
        .iter()
        .fold(Vec::new(), |mut rows, node| {
            let unseen = rows.last().map_or(0, |last| last + 1);
            rows.extend(node.start_position().row.max(unseen)..=node.end_position().row);
            rows
        })
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let rows = error_rows(ctx);
    if rows.is_empty() {
        return;
    }
    let mut line_start = 0usize;
    let mut previous_was_prose = false;
    for (row, line) in ctx.source.split('\n').enumerate() {
        let is_prose = rows.binary_search(&row).is_ok()
            && SENTENCE.is_match(line)
            && !ctx.in_comment_or_string(line_start);
        if is_prose && !previous_was_prose {
            out.push(Diagnostic::at_fix(
                rule,
                ctx,
                row + 1,
                1,
                "prose sentence sits in source outside any comment or string",
                "delete it, or make it a comment",
            ));
        }
        previous_was_prose = is_prose;
        line_start += line.len() + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use tree_sitter::Parser;

    fn lines_flagged(src: &str, lang: Lang) -> Vec<usize> {
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(lang)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, strings, index) = crate::context::extract(&tree, src, lang);
        let ctx = LintContext {
            display_path: "test".to_string(),
            source: src,
            index: Some(&index),
            lang,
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
        out.iter().map(|d| d.line).collect()
    }

    #[test]
    fn flags_a_chat_sentence_in_every_code_lang() {
        for (lang, code) in [
            (Lang::Python, "x = 1\n"),
            (Lang::Ts, "const x = 1;\n"),
            (Lang::Tsx, "const x = 1;\n"),
            (Lang::Go, "package main\n"),
            (Lang::Rust, "fn main() {}\n"),
        ] {
            let lead_in = format!("Here is the fixed code:\n{code}");
            assert_eq!(lines_flagged(&lead_in, lang), [1], "{lang:?} lead-in");
            let sign_off = format!("{code}\nThis code reads the file, then prints it.\n");
            assert_eq!(lines_flagged(&sign_off, lang), [3], "{lang:?} sign-off");
        }
    }

    #[test]
    fn flags_a_portuguese_sentence() {
        let src = "x = 1\n\nEste código lê o arquivo e imprime o resultado.\n";
        assert_eq!(lines_flagged(src, Lang::Python), [3]);
    }

    #[test]
    fn consecutive_prose_lines_give_one_finding() {
        let src = "x = 1\n\nThis code reads the file.\nIt then prints every line.\n";
        assert_eq!(lines_flagged(src, Lang::Python), [3]);
    }

    #[test]
    fn ignores_prose_in_comments_and_strings_inside_an_error() {
        for (lang, src) in [
            (
                Lang::Python,
                "f(\n\"\"\"\nThis code reads the file.\n\"\"\",\n",
            ),
            (Lang::Ts, "f(\n/*\nThis code reads the file.\n*/\n"),
        ] {
            assert!(lines_flagged(src, lang).is_empty(), "{lang:?}");
        }
    }

    #[test]
    fn flags_a_sentence_that_quotes_code() {
        let src = "const x = 1;\n\nThis function calls `add` and returns the sum.\n";
        assert_eq!(lines_flagged(src, Lang::Ts), [3]);
    }

    #[test]
    fn ignores_prose_on_lines_the_parser_understood() {
        let src =
            "const a = (\n<p>\nPlease check the address and try again.\n</p>\n);\n\nlet = = 2;\n";
        assert!(lines_flagged(src, Lang::Tsx).is_empty());
    }

    #[test]
    fn ignores_indented_jsx_text_in_a_ts_file() {
        let src = "const a = (\n  <p>\n    Please check the address and try again.\n  </p>\n);\n";
        assert!(lines_flagged(src, Lang::Ts).is_empty());
    }

    #[test]
    fn ignores_broken_code_that_is_not_a_sentence() {
        for src in [
            "def f(:\n    pass\n",
            "Foo bar\n",
            "All sum to magic number 65\n",
            "Result = Foo bar baz qux.\n",
            "This works well.\n",
            "this code reads the file.\n",
        ] {
            assert!(lines_flagged(src, Lang::Python).is_empty(), "{src}");
        }
    }
}
