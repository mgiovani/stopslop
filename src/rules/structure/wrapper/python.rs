use super::{non_comment_children, try_flag};
use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::registry::RuleDef;
use tree_sitter::Node;

// --- Python ---

pub(super) fn check_python(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for node in ctx.nodes(&["function_definition"]) {
        if node
            .parent()
            .is_some_and(|p| p.kind() == "decorated_definition")
        {
            continue; // decorated forwarder is doing something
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
        let Some(params) = python_params(ctx, params_node) else {
            continue;
        };
        // forwarding self or cls is an adapter
        if params.first().is_some_and(|&p| p == "self" || p == "cls") {
            continue;
        }
        let Some(call) = python_sole_return_call(body_node) else {
            continue;
        };
        try_flag(rule, ctx, node, wrapper_name, &params, call, out);
    }
}

fn python_params<'a>(ctx: &LintContext<'a>, params_node: Node<'a>) -> Option<Vec<&'a str>> {
    let mut cursor = params_node.walk();
    let mut out = Vec::new();
    for child in params_node.named_children(&mut cursor) {
        match child.kind() {
            "identifier" => out.push(ctx.node_text(&child)),
            "typed_parameter" => {
                let ident = child.named_child(0)?;
                if ident.kind() != "identifier" {
                    return None;
                }
                out.push(ctx.node_text(&ident));
            }
            // default_parameter / typed_default_parameter / *args / **kwargs / tuple params: bail
            _ => return None,
        }
    }
    Some(out)
}

fn python_sole_return_call(body: Node) -> Option<Node> {
    let stmts = non_comment_children(body);
    if stmts.len() != 1 || stmts[0].kind() != "return_statement" {
        return None;
    }
    let expr = stmts[0].named_child(0)?;
    (expr.kind() == "call").then_some(expr)
}
