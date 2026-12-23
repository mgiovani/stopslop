use super::{non_comment_children, try_flag};
use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::registry::RuleDef;
use tree_sitter::Node;

// --- TypeScript / TSX ---

pub(super) fn check_ts(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for node in ctx.nodes(&["function_declaration"]) {
        check_ts_function_declaration(rule, ctx, node, out);
    }
    for node in ctx.nodes(&["arrow_function"]) {
        check_ts_arrow(rule, ctx, node, out);
    }
}

fn check_ts_function_declaration(
    rule: &'static RuleDef,
    ctx: &LintContext,
    node: Node,
    out: &mut Vec<Diagnostic>,
) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let Some(params_node) = node.child_by_field_name("parameters") else {
        return;
    };
    let Some(body_node) = node.child_by_field_name("body") else {
        return;
    };
    let wrapper_name = ctx.node_text(&name_node);
    let Some(params) = ts_params(ctx, params_node) else {
        return;
    };
    let Some(call) = ts_sole_return_call(body_node) else {
        return;
    };
    try_flag(rule, ctx, node, wrapper_name, &params, call, out);
}

fn check_ts_arrow(
    rule: &'static RuleDef,
    ctx: &LintContext,
    node: Node,
    out: &mut Vec<Diagnostic>,
) {
    let Some(parent) = node.parent() else {
        return;
    };
    if parent.kind() != "variable_declarator" {
        return;
    }
    let Some(name_node) = parent.child_by_field_name("name") else {
        return;
    };
    if name_node.kind() != "identifier" {
        return;
    }
    let wrapper_name = ctx.node_text(&name_node);

    let params: Vec<&str> = if let Some(p) = node.child_by_field_name("parameter") {
        if p.kind() != "identifier" {
            return;
        }
        vec![ctx.node_text(&p)]
    } else if let Some(params_node) = node.child_by_field_name("parameters") {
        let Some(list) = ts_params(ctx, params_node) else {
            return;
        };
        list
    } else {
        Vec::new()
    };

    let Some(body) = node.child_by_field_name("body") else {
        return;
    };
    let call = if body.kind() == "call_expression" {
        Some(body)
    } else {
        ts_sole_return_call(body)
    };
    let Some(call) = call else {
        return;
    };
    try_flag(rule, ctx, node, wrapper_name, &params, call, out);
}

fn ts_params<'a>(ctx: &LintContext<'a>, params_node: Node<'a>) -> Option<Vec<&'a str>> {
    let mut cursor = params_node.walk();
    let mut out = Vec::new();
    for child in params_node.named_children(&mut cursor) {
        if child.kind() != "required_parameter" {
            return None; // optional_parameter (has a default): bail
        }
        let mut c2 = child.walk();
        let core: Vec<Node> = child
            .named_children(&mut c2)
            .filter(|n| !matches!(n.kind(), "decorator" | "type_annotation"))
            .collect();
        if core.len() != 1 || core[0].kind() != "identifier" {
            return None; // destructured/rest/defaulted param: bail
        }
        out.push(ctx.node_text(&core[0]));
    }
    Some(out)
}

fn ts_sole_return_call(body: Node) -> Option<Node> {
    if body.kind() != "statement_block" {
        return None;
    }
    let stmts = non_comment_children(body);
    if stmts.len() != 1 || stmts[0].kind() != "return_statement" {
        return None;
    }
    let arg = stmts[0].named_child(0)?;
    (arg.kind() == "call_expression").then_some(arg)
}
