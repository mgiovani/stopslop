use super::{non_comment_children, try_flag};
use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::registry::RuleDef;
use tree_sitter::Node;

// --- Rust ---

pub(super) fn check_rust(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for node in ctx.nodes(&["function_item"]) {
        if has_attribute(node) {
            continue; // attribute macro other than visibility: doing something
        }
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
        let Some(params) = rust_params(ctx, params_node) else {
            continue;
        };
        let Some(call) = rust_sole_return_call(body_node) else {
            continue;
        };
        try_flag(rule, ctx, node, wrapper_name, &params, call, out);
    }
}

// pub is a child node, not a sibling
fn has_attribute(node: Node) -> bool {
    node.prev_sibling()
        .is_some_and(|s| s.kind() == "attribute_item")
}

fn rust_params<'a>(ctx: &LintContext<'a>, params_node: Node<'a>) -> Option<Vec<&'a str>> {
    let mut cursor = params_node.walk();
    let mut out = Vec::new();
    for child in params_node.named_children(&mut cursor) {
        if child.kind() != "parameter" {
            return None; // self_parameter / variadic_parameter / attribute_item: bail
        }
        let pattern = child.child_by_field_name("pattern")?;
        if pattern.kind() != "identifier" {
            return None; // ref/tuple/mut-binding pattern beyond a plain name: bail
        }
        out.push(ctx.node_text(&pattern));
    }
    Some(out)
}

fn rust_sole_return_call(body: Node) -> Option<Node> {
    let stmts = non_comment_children(body);
    if stmts.len() != 1 {
        return None;
    }
    match stmts[0].kind() {
        "call_expression" => Some(stmts[0]),
        // without return, a semicolon discards the value
        "expression_statement" => {
            let inner = stmts[0].named_child(0)?;
            if inner.kind() != "return_expression" {
                return None;
            }
            let call = inner.named_child(0)?;
            (call.kind() == "call_expression").then_some(call)
        }
        _ => None,
    }
}
