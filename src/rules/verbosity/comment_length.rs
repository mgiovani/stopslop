use crate::comments::{self, body_of, word_count};
use crate::context::{LintContext, TextNode};
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, Lang};
use crate::registry::RuleDef;

/// Off by default (issue #61): pinned 2019 standard libraries write long rationale comments on
/// purpose, so 20.38% (450/2,208) of verified human files cross the cap against 0.50% (25/5,000)
/// AI, and length-matched codemirage Python inverts the same way (5.80% vs 0.20%).
pub static RULE: RuleDef = RuleDef {
    code: "SLOP043",
    name: "Comment that runs long",
    tier: Tier::B,
    langs: &[Lang::Ts, Lang::Tsx, Lang::Python, Lang::Go, Lang::Rust],
    natlangs: lang::ALL_NATLANGS,
    default_on: false,
    path_gated: true,
    check,
};

// Steidl, Hummel & Jürgens (ICPC 2013): developers keep 30-plus-word inline comments for their
// global information, which belongs in doc comments and READMEs. Measured here: 6-10% of human
// plain comment blocks exceed 40 words; this repo was at 21%.
const MAX_WORDS: usize = 40;
const FIX: &str = "keep the reason in a sentence or two; the rest belongs in a doc comment, the \
README or the commit message";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    if comments::is_generated(ctx) {
        return;
    }
    let bodies = if ctx.lang == Lang::Go {
        function_bodies(ctx)
    } else {
        Vec::new()
    };
    let is_plain = |c: &TextNode| !c.is_doc && (ctx.lang != Lang::Go || inside(&bodies, c));
    for block in comments::blocks(ctx, ctx.comments, is_plain) {
        let words: usize = block.iter().map(|c| word_count(c.text)).sum();
        if words > MAX_WORDS && !is_exempt(block) {
            let (line, col) = (block[0].line, block[0].col);
            let msg = format!("comment runs {words} words");
            out.push(Diagnostic::at_fix(rule, ctx, line, col, msg, FIX));
        }
    }
}

/// Go has no doc-comment syntax: a `//` outside a function body (on a type, a field, a grouped
/// const or var) is godoc, so only comments inside function bodies are judged there.
fn function_bodies(ctx: &LintContext) -> Vec<(usize, usize)> {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for n in ctx.nodes(&["function_declaration", "method_declaration", "func_literal"]) {
        let (start, end) = (n.start_byte(), n.end_byte());
        if ranges.last().is_some_and(|&(_, prev_end)| end <= prev_end) {
            continue;
        }
        ranges.push((start, end));
    }
    ranges
}

fn inside(ranges: &[(usize, usize)], c: &TextNode) -> bool {
    let i = ranges.partition_point(|&(start, _)| start <= c.start_byte);
    i > 0 && c.end_byte <= ranges[i - 1].1
}

/// A license header is boilerplate nobody wrote for this file, and commented-out code isn't
/// prose (it fails the symbol-density test the same way a line of code would).
fn is_exempt(block: &[TextNode]) -> bool {
    let body: String = block
        .iter()
        .map(|c| body_of(c.text))
        .collect::<Vec<_>>()
        .join("\n");
    if comments::is_license_header(block) {
        return true;
    }
    let non_ws: Vec<char> = body.chars().filter(|c| !c.is_whitespace()).collect();
    let symbols = non_ws
        .iter()
        .filter(|c| !(c.is_alphanumeric() || **c == '_'))
        .count();
    symbols * 4 > non_ws.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context;
    use tree_sitter::Parser;

    fn run(lang: Lang, src: &str) -> Vec<Diagnostic> {
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(lang)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, strings, index) = context::extract(&tree, src, lang);
        let ctx = LintContext {
            display_path: "t".into(),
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
        out
    }

    fn words(n: usize) -> String {
        (0..n)
            .map(|i| format!("w{i}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn block_over_the_cap_flagged_once_at_its_first_line() {
        let src = format!(
            "fn f() {{\n    // {}\n    // {}\n    g();\n}}\n",
            words(25),
            words(20)
        );
        let d = run(Lang::Rust, &src);
        assert_eq!(d.len(), 1);
        assert_eq!((d[0].line, d[0].col), (2, 5));
        assert_eq!(d[0].message, "comment runs 45 words");
    }

    #[test]
    fn block_at_the_cap_not_flagged() {
        let src = format!("fn f() {{\n    // {}\n    g();\n}}\n", words(MAX_WORDS));
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn separate_short_blocks_are_not_summed() {
        let src = format!(
            "fn f() {{\n    // {}\n    g();\n    // {}\n    h();\n}}\n",
            words(25),
            words(25)
        );
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn trailing_comment_does_not_merge_with_the_next_line() {
        let src = format!(
            "fn f() {{\n    g(); // {}\n    // {}\n    h();\n}}\n",
            words(25),
            words(25)
        );
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn doc_comments_are_out_of_scope() {
        let src = format!("/// {}\nfn f() {{}}\n", words(60));
        assert!(run(Lang::Rust, &src).is_empty());
        let src = format!("def f():\n    \"\"\"{}\"\"\"\n", words(60));
        assert!(run(Lang::Python, &src).is_empty());
    }

    #[test]
    fn block_comment_counts_its_words_once() {
        let src = format!(
            "fn f() {{\n    /*\n     * {}\n     * {}\n     */\n    g();\n}}\n",
            words(30),
            words(20)
        );
        let d = run(Lang::Rust, &src);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].message, "comment runs 50 words");
    }

    #[test]
    fn license_header_exempt() {
        let src = format!("// Copyright 2024 Someone\n// {}\nfn f() {{}}\n", words(60));
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn commented_out_code_exempt() {
        let code = "// let x = foo(a, b) + bar(c[0], d.e) * 2;\n".repeat(12);
        let src = format!("fn f() {{\n{code}    g();\n}}\n");
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn go_comment_outside_a_function_body_is_godoc() {
        let src = format!(
            "package main\n\nvar (\n\t// {}\n\tErrX = errors.New(\"x\")\n)\n\ntype T struct {{\n\t// {}\n\tF int\n}}\n",
            words(60),
            words(60)
        );
        assert!(run(Lang::Go, &src).is_empty());
        let src = format!(
            "package main\n\nvar f = func() {{\n\t// {}\n\tg()\n}}\n",
            words(60)
        );
        assert_eq!(run(Lang::Go, &src).len(), 1);
    }

    #[test]
    fn generated_file_exempt() {
        let src = format!(
            "// Code generated by gen.go. DO NOT EDIT.\n\npackage main\n\nfunc f() {{\n\t// {}\n\tg()\n}}\n",
            words(60)
        );
        assert!(run(Lang::Go, &src).is_empty());
        let src = format!(
            "// Copyright 2024 Example Corp.\n\n// Code generated by protoc-gen-go. DO NOT EDIT.\n\npackage main\n\nfunc f() {{\n\t// {}\n\tg()\n}}\n",
            words(60)
        );
        assert!(run(Lang::Go, &src).is_empty());
        let src = format!(
            "package main\n\n// DO NOT EDIT this function by hand.\nfunc f() {{\n\t// {}\n\tg()\n}}\n",
            words(60)
        );
        assert_eq!(run(Lang::Go, &src).len(), 1);
    }

    #[test]
    fn python_and_go_blocks_counted() {
        let src = format!(
            "def f():\n    # {}\n    # {}\n    pass\n",
            words(30),
            words(20)
        );
        assert_eq!(run(Lang::Python, &src).len(), 1);
        let src = format!(
            "package main\nfunc f() {{\n\t// {}\n\t// {}\n\tg()\n}}\n",
            words(30),
            words(20)
        );
        assert_eq!(run(Lang::Go, &src).len(), 1);
    }
}
