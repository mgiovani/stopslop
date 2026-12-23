use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::registry::RuleDef;

// --- Go ---

pub(super) fn check_go(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for node in ctx.nodes(&["call_expression"]) {
        let Some(func) = node.child_by_field_name("function") else {
            continue;
        };
        if func.kind() != "selector_expression" {
            continue;
        }
        let Some(operand) = func.child_by_field_name("operand") else {
            continue;
        };
        if ctx.node_text(&operand) != "ioutil" {
            continue;
        }
        let Some(field) = func.child_by_field_name("field") else {
            continue;
        };
        let field_text = ctx.node_text(&field);
        if !matches!(
            field_text,
            "ReadFile" | "WriteFile" | "ReadAll" | "TempFile" | "TempDir"
        ) {
            continue;
        }
        let (line, col) = ctx.pos(&node);
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            format!("`ioutil.{field_text}` has a direct `os`/`io` replacement"),
            "use `os.ReadFile`, `os.WriteFile`, `io.ReadAll`, or `os.CreateTemp`",
        ));
    }
}
