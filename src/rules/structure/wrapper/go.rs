use super::{non_comment_children, try_flag};
use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::registry::RuleDef;
use tree_sitter::Node;

// --- Go ---

pub(super) fn check_go(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for node in ctx.nodes(&["function_declaration"]) {
        let Some(name_node) = node.child_by_field_name("name") else {
            continue;
        };
        let Some(params_node) = node.child_by_field_name("parameters") else {
            continue;
        };
        let Some(body_node) = node.child_by_field_name("body") else {
            continue;
        };
        let wrapper_name = ctx.node_text(&name_node);
        let Some(params) = go_params(ctx, params_node) else {
            continue;
        };
        let Some(call) = go_sole_return_call(body_node) else {
            continue;
        };
        try_flag(rule, ctx, node, wrapper_name, &params, call, out);
    }
}

fn go_params<'a>(ctx: &LintContext<'a>, params_node: Node<'a>) -> Option<Vec<&'a str>> {
    let mut cursor = params_node.walk();
    let mut out = Vec::new();
    for child in params_node.named_children(&mut cursor) {
        if child.kind() != "parameter_declaration" {
            return None; // variadic_parameter_declaration: bail
        }
        let mut nc = child.walk();
        for name in child.children_by_field_name("name", &mut nc) {
            if name.kind() != "identifier" {
                return None;
            }
            out.push(ctx.node_text(&name));
        }
    }
    Some(out)
}

fn go_sole_return_call(body: Node) -> Option<Node> {
    let top = non_comment_children(body);
    if top.len() != 1 || top[0].kind() != "statement_list" {
        return None;
    }
    let stmts = non_comment_children(top[0]);
    if stmts.len() != 1 || stmts[0].kind() != "return_statement" {
        return None;
    }
    let els = non_comment_children(stmts[0]);
    if els.len() != 1 || els[0].kind() != "expression_list" {
        return None;
    }
    let items = non_comment_children(els[0]);
    if items.len() != 1 || items[0].kind() != "call_expression" {
        return None;
    }
    Some(items[0])
}
