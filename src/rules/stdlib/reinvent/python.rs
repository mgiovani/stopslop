use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::registry::RuleDef;
use tree_sitter::Node;

// --- Python ---

pub(super) fn check_python(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    for node in ctx.nodes(&["for_statement"]) {
        check_python_range_len(rule, ctx, node, out);
    }
    for node in ctx.nodes(&["call"]) {
        check_python_open_chain(rule, ctx, node, out);
    }
    for node in ctx.nodes(&["function_definition"]) {
        check_python_deepcopy_def(rule, ctx, node, out);
    }
    for node in ctx.nodes(&["if_statement"]) {
        check_python_defaultdict(rule, ctx, node, out);
    }
}

fn check_python_range_len(
    rule: &'static RuleDef,
    ctx: &LintContext,
    node: Node,
    out: &mut Vec<Diagnostic>,
) {
    let Some(right) = node.child_by_field_name("right") else {
        return;
    };
    if right.kind() != "call" {
        return;
    }
    let Some(func) = right.child_by_field_name("function") else {
        return;
    };
    if ctx.node_text(&func) != "range" {
        return;
    }
    let Some(args) = right.child_by_field_name("arguments") else {
        return;
    };
    let mut cursor = args.walk();
    let named: Vec<Node> = args.named_children(&mut cursor).collect();
    if named.len() != 1 || named[0].kind() != "call" {
        return;
    }
    let Some(inner_func) = named[0].child_by_field_name("function") else {
        return;
    };
    if ctx.node_text(&inner_func) != "len" {
        return;
    }
    let (line, col) = ctx.pos(&node);
    out.push(Diagnostic::at_fix(
        rule,
        ctx,
        line,
        col,
        "manual index loop over `range(len(...))`",
        "iterate directly, or use `enumerate` when you need the index",
    ));
}

fn check_python_open_chain(
    rule: &'static RuleDef,
    ctx: &LintContext,
    node: Node,
    out: &mut Vec<Diagnostic>,
) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    if func.kind() != "attribute" {
        return;
    }
    let Some(attr) = func.child_by_field_name("attribute") else {
        return;
    };
    let attr_text = ctx.node_text(&attr);
    if attr_text != "read" && attr_text != "write" {
        return;
    }
    let Some(object) = func.child_by_field_name("object") else {
        return;
    };
    if object.kind() != "call" {
        return;
    }
    let Some(obj_func) = object.child_by_field_name("function") else {
        return;
    };
    if ctx.node_text(&obj_func) != "open" {
        return;
    }
    let (line, col) = ctx.pos(&node);
    out.push(Diagnostic::at_fix(
        rule,
        ctx,
        line,
        col,
        "file opened and used without a context manager",
        "use `pathlib.Path.read_text`/`write_text`, or a `with` block",
    ));
}

fn check_python_deepcopy_def(
    rule: &'static RuleDef,
    ctx: &LintContext,
    node: Node,
    out: &mut Vec<Diagnostic>,
) {
    let Some(name) = node.child_by_field_name("name") else {
        return;
    };
    let text = ctx.node_text(&name);
    if text != "deep_copy" && text != "deepcopy" {
        return;
    }
    let (line, col) = ctx.pos(&node);
    out.push(Diagnostic::at_fix(
        rule,
        ctx,
        line,
        col,
        "hand-written deep copy",
        "use `copy.deepcopy`",
    ));
}

fn check_python_defaultdict(
    rule: &'static RuleDef,
    ctx: &LintContext,
    node: Node,
    out: &mut Vec<Diagnostic>,
) {
    let Some(cond) = node.child_by_field_name("condition") else {
        return;
    };
    if cond.kind() != "comparison_operator" || !ctx.node_text(&cond).contains("not in") {
        return;
    }
    let mut cursor = cond.walk();
    let operands: Vec<Node> = cond.named_children(&mut cursor).collect();
    if operands.len() != 2 {
        return;
    }
    let k_text = ctx.node_text(&operands[0]);
    let d_text = ctx.node_text(&operands[1]);

    let Some(body) = node.child_by_field_name("consequence") else {
        return;
    };
    let mut bc = body.walk();
    let stmts: Vec<Node> = body.named_children(&mut bc).collect();
    let Some(first) = stmts.first() else {
        return;
    };
    if first.kind() != "expression_statement" {
        return;
    }
    let Some(assign) = first.named_child(0) else {
        return;
    };
    if assign.kind() != "assignment" {
        return;
    }
    let Some(left) = assign.child_by_field_name("left") else {
        return;
    };
    if left.kind() != "subscript" {
        return;
    }
    let Some(value_node) = left.child_by_field_name("value") else {
        return;
    };
    if ctx.node_text(&value_node) != d_text {
        return;
    }
    let mut sc = left.walk();
    let subs: Vec<Node> = left.children_by_field_name("subscript", &mut sc).collect();
    if subs.len() != 1 || ctx.node_text(&subs[0]) != k_text {
        return;
    }
    let Some(right) = assign.child_by_field_name("right") else {
        return;
    };
    let is_empty_list = right.kind() == "list" && right.named_child_count() == 0;
    let is_zero = right.kind() == "integer" && ctx.node_text(&right) == "0";
    if !is_empty_list && !is_zero {
        return;
    }
    let (line, col) = ctx.pos(&node);
    out.push(Diagnostic::at_fix(
        rule,
        ctx,
        line,
        col,
        "manual accumulator init guarded by a membership check",
        "use `collections.defaultdict` or `collections.Counter`",
    ));
}
