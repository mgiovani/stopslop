use crate::comments;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang;
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "OPN003",
    name: "File over 300 lines",
    tier: Tier::A,
    langs: lang::CODE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MAX_LINES: usize = 300;
const MSG: &str = "file runs over 300 lines";
const FIX: &str = "split it by responsibility, not by line count";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let total = ctx.source.lines().count();
    if total <= MAX_LINES || comments::is_generated(ctx) {
        return;
    }
    if total - inline_test_lines(ctx) > MAX_LINES {
        out.push(Diagnostic::at_fix(rule, ctx, MAX_LINES + 1, 1, MSG, FIX));
    }
}

fn inline_test_lines(ctx: &LintContext) -> usize {
    let mut lines = 0;
    for root in ctx.nodes(&["source_file"]) {
        let mut test_start = None;
        for node in root.named_children(&mut root.walk()) {
            match node.kind() {
                "attribute_item" if ctx.node_text(&node) == "#[cfg(test)]" => {
                    test_start = Some(node.start_position().row);
                }
                "attribute_item" | "line_comment" | "block_comment" => {}
                "mod_item" => {
                    if let Some(start) = test_start.take() {
                        lines += node.end_position().row - start + 1;
                    }
                }
                _ => test_start = None,
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::opinionated::flagged_lines;
    use crate::Lang;

    #[test]
    fn cap_is_inclusive() {
        assert!(flagged_lines(&RULE, Lang::Python, &"x = 1\n".repeat(300)).is_empty());
        let over = "x = 1\n".repeat(301);
        assert_eq!(flagged_lines(&RULE, Lang::Python, &over), vec![301]);
    }

    #[test]
    fn inline_rust_tests_do_not_count() {
        let tests = format!("#[cfg(test)]\nmod tests {{\n{}}}\n", "// x\n".repeat(200));
        let src = format!("{}{tests}", "// x\n".repeat(300));
        assert!(flagged_lines(&RULE, Lang::Rust, &src).is_empty());
        let src = format!("{}{tests}", "// x\n".repeat(301));
        assert_eq!(flagged_lines(&RULE, Lang::Rust, &src), vec![301]);
    }

    #[test]
    fn module_without_the_test_attribute_counts() {
        let src = format!("mod inner {{\n{}}}\n", "// x\n".repeat(300));
        assert_eq!(flagged_lines(&RULE, Lang::Rust, &src), vec![301]);
    }

    #[test]
    fn generated_file_exempt() {
        let src = format!("# @generated\n{}", "x = 1\n".repeat(400));
        assert!(flagged_lines(&RULE, Lang::Python, &src).is_empty());
    }
}
