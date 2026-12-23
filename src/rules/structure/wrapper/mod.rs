mod go;
mod python;
mod rust;
mod typescript;

use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang;
use crate::lang::{Lang, CODE_LANGS};
use crate::registry::RuleDef;
use go::check_go;
use python::check_python;
use rust::check_rust;
use tree_sitter::Node;
use typescript::check_ts;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP039",
    name: "Pass-through wrapper function",
    tier: Tier::B,
    langs: CODE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: true,
    check,
};

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    match ctx.lang {
        Lang::Ts | Lang::Tsx => check_ts(rule, ctx, out),
        Lang::Python => check_python(rule, ctx, out),
        Lang::Go => check_go(rule, ctx, out),
        Lang::Rust => check_rust(rule, ctx, out),
        Lang::Md | Lang::Mdx | Lang::Txt | Lang::Rst | Lang::Html | Lang::Css | Lang::Image => {} // rule.langs excludes prose, css and images; never reached
    }
}

// all grammars share function and arguments fields
fn call_matches_forward<'a>(
    ctx: &LintContext<'a>,
    call: Node<'a>,
    wrapper_name: &str,
    params: &[&str],
) -> Option<&'a str> {
    let func = call.child_by_field_name("function")?;
    if func.kind() != "identifier" {
        return None; // method call / member access: not a plain forward
    }
    let callee = ctx.node_text(&func);
    if callee == wrapper_name {
        return None; // recursion, not a forward
    }
    let args_node = call.child_by_field_name("arguments")?;
    let mut cursor = args_node.walk();
    let args: Vec<Node> = args_node.named_children(&mut cursor).collect();
    if args.len() != params.len() {
        return None;
    }
    for (a, p) in args.iter().zip(params.iter()) {
        if a.kind() != "identifier" || ctx.node_text(a) != *p {
            return None;
        }
    }
    Some(callee)
}

fn non_comment_children<'a>(node: Node<'a>) -> Vec<Node<'a>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|c| !matches!(c.kind(), "comment" | "line_comment" | "block_comment"))
        .collect()
}

fn try_flag(
    rule: &'static RuleDef,
    ctx: &LintContext,
    def_node: Node,
    wrapper_name: &str,
    params: &[&str],
    call: Node,
    out: &mut Vec<Diagnostic>,
) {
    let Some(callee) = call_matches_forward(ctx, call, wrapper_name, params) else {
        return;
    };
    let (line, col) = ctx.pos(&def_node);
    out.push(Diagnostic::at_fix(
        rule,
        ctx,
        line,
        col,
        format!("`{wrapper_name}` only forwards to `{callee}`"),
        format!("call `{callee}` directly and delete the wrapper"),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context;
    use tree_sitter::Parser;

    fn lint(lang: Lang, src: &str) -> Vec<Diagnostic> {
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

    // --- TS ---

    #[test]
    fn ts_function_wrapper_flagged() {
        let diags = lint(Lang::Ts, "function f(a, b) { return g(a, b); }\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].message, "`f` only forwards to `g`");
    }

    #[test]
    fn ts_arrow_wrapper_flagged() {
        assert_eq!(lint(Lang::Ts, "const f = (a, b) => g(a, b);\n").len(), 1);
    }

    #[test]
    fn ts_reordered_args_clean() {
        assert_eq!(
            lint(Lang::Ts, "function f(a, b) { return g(b, a); }\n").len(),
            0
        );
    }

    #[test]
    fn ts_extra_arg_clean() {
        assert_eq!(
            lint(Lang::Ts, "function f(a, b) { return g(a, b, 1); }\n").len(),
            0
        );
    }

    #[test]
    fn ts_default_param_clean() {
        assert_eq!(
            lint(Lang::Ts, "function f(a, b = 1) { return g(a, b); }\n").len(),
            0
        );
    }

    #[test]
    fn ts_body_does_real_work_clean() {
        let src = "function f(a, b) { const c = a + b; return g(c); }\n";
        assert_eq!(lint(Lang::Ts, src).len(), 0);
    }

    #[test]
    fn ts_trailing_comment_on_brace_line_still_flagged() {
        let src = "function f(a, b) { // note\n  return g(a, b);\n}\n";
        assert_eq!(lint(Lang::Ts, src).len(), 1);
    }

    #[test]
    fn ts_recursive_clean() {
        assert_eq!(
            lint(Lang::Ts, "function f(a, b) { return f(a, b); }\n").len(),
            0
        );
    }

    // --- Python ---

    #[test]
    fn python_wrapper_flagged() {
        let diags = lint(Lang::Python, "def f(a, b):\n    return g(a, b)\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].message, "`f` only forwards to `g`");
    }

    #[test]
    fn python_decorated_clean() {
        let src = "@lru_cache\ndef f(a, b):\n    return g(a, b)\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_self_forward_method_clean() {
        let src = "def f(self, x):\n    return g(self, x)\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_star_args_clean() {
        let src = "def f(*args, **kwargs):\n    return g(*args, **kwargs)\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_first_def_fails_guard_second_still_flagged() {
        let src =
            "def helper(a):\n    x = a + 1\n    return x\n\ndef wrap(a, b):\n    return g(a, b)\n";
        let diags = lint(Lang::Python, src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 5);
    }

    // --- Go ---

    #[test]
    fn go_wrapper_flagged() {
        let src = "package main\nfunc F(a int) int {\n\treturn g(a)\n}\n";
        assert_eq!(lint(Lang::Go, src).len(), 1);
    }

    #[test]
    fn go_grouped_params_flagged() {
        let src = "package main\nfunc F(a, b int) int {\n\treturn g(a, b)\n}\n";
        assert_eq!(lint(Lang::Go, src).len(), 1);
    }

    #[test]
    fn go_trailing_comment_on_brace_line_still_flagged() {
        let src = "package main\nfunc F(a int) int { // note\n\treturn g(a)\n}\n";
        assert_eq!(lint(Lang::Go, src).len(), 1);
    }

    #[test]
    fn go_extra_logic_clean() {
        let src = "package main\nfunc F(a int) int {\n\tlog.Println(a)\n\treturn g(a)\n}\n";
        assert_eq!(lint(Lang::Go, src).len(), 0);
    }

    // --- Rust ---

    #[test]
    fn rust_tail_expr_wrapper_flagged() {
        let diags = lint(Lang::Rust, "fn f(a: A, b: B) -> R { g(a, b) }\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].message, "`f` only forwards to `g`");
    }

    #[test]
    fn rust_explicit_return_wrapper_flagged() {
        assert_eq!(
            lint(Lang::Rust, "fn f(a: A, b: B) -> R { return g(a, b); }\n").len(),
            1
        );
    }

    #[test]
    fn rust_trailing_comment_on_brace_line_still_flagged() {
        let src = "fn f(a: A, b: B) -> R { // note\n    g(a, b)\n}\n";
        assert_eq!(lint(Lang::Rust, src).len(), 1);
    }

    #[test]
    fn rust_semicolon_discarded_call_clean() {
        assert_eq!(lint(Lang::Rust, "fn f(a: A, b: B) { g(a, b); }\n").len(), 0);
    }

    #[test]
    fn rust_attribute_exempt() {
        let src = "#[inline]\nfn f(a: A) -> R { g(a) }\n";
        assert_eq!(lint(Lang::Rust, src).len(), 0);
    }

    #[test]
    fn rust_pub_visibility_still_flagged() {
        assert_eq!(lint(Lang::Rust, "pub fn f(a: A) -> R { g(a) }\n").len(), 1);
    }

    #[test]
    fn rust_ref_type_still_flagged() {
        assert_eq!(lint(Lang::Rust, "fn f(a: &A) -> R { g(a) }\n").len(), 1);
    }
}
