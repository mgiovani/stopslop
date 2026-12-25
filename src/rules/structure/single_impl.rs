use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, Lang};
use crate::registry::RuleDef;
use tree_sitter::Node;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP040",
    name: "Single-implementation interface / abstract",
    tier: Tier::B,
    langs: &[Lang::Ts, Lang::Tsx, Lang::Python],
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: true,
    check,
};

type Abstractions<'a, 't> = Vec<(&'a str, Node<'t>)>;
struct Reference<'a> {
    base: String,
    implementor: &'a str,
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let (abstractions, refs) = match ctx.lang {
        Lang::Ts | Lang::Tsx => collect_ts(ctx),
        Lang::Python => collect_python(ctx),
        Lang::Go
        | Lang::Rust
        | Lang::Md
        | Lang::Mdx
        | Lang::Txt
        | Lang::Rst
        | Lang::Html
        | Lang::Css
        | Lang::Image => return, // rule.langs excludes these; never reached
    };
    for (name, def_node) in &abstractions {
        let Some(only) = sole_implementor(name, &refs) else {
            continue;
        };
        let (line, col) = ctx.pos(def_node);
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            format!("`{name}` has a single implementation (`{only}`)"),
            "inline it; reintroduce the abstraction when a second implementation exists",
        ));
    }
}

fn sole_implementor<'a>(name: &str, refs: &[Reference<'a>]) -> Option<&'a str> {
    let mut matches = refs
        .iter()
        .filter(|r| r.base == name && r.implementor != name)
        .map(|r| r.implementor);
    matches.next().filter(|_| matches.next().is_none())
}

// --- TypeScript / TSX ---

fn collect_ts<'a, 't>(ctx: &LintContext<'a>) -> (Abstractions<'a, 't>, Vec<Reference<'a>>)
where
    'a: 't,
{
    let mut abstractions = Vec::new();
    for node in ctx.nodes(&["interface_declaration", "abstract_class_declaration"]) {
        if let Some(name) = node.child_by_field_name("name") {
            abstractions.push((ctx.node_text(&name), node));
        }
    }
    if abstractions.is_empty() {
        return Default::default();
    }

    let mut refs = Vec::new();
    for node in ctx.nodes(&["class_declaration", "abstract_class_declaration"]) {
        let Some(impl_name_node) = node.child_by_field_name("name") else {
            continue;
        };
        let impl_name = ctx.node_text(&impl_name_node);
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() != "class_heritage" {
                continue;
            }
            let mut hc = child.walk();
            for h in child.children(&mut hc) {
                match h.kind() {
                    "extends_clause" => {
                        if let Some(v) = h.named_child(0) {
                            refs.push(Reference {
                                base: ts_base_name(ctx, v),
                                implementor: impl_name,
                            });
                        }
                    }
                    "implements_clause" => {
                        let mut ic = h.walk();
                        for t in h.named_children(&mut ic) {
                            refs.push(Reference {
                                base: ts_base_name(ctx, t),
                                implementor: impl_name,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    (abstractions, refs)
}

fn ts_base_name(ctx: &LintContext, node: Node) -> String {
    let text = ctx.node_text(&node);
    text.split('<').next().unwrap_or(text).trim().to_string()
}

// --- Python ---

fn collect_python<'a>(ctx: &LintContext<'a>) -> (Abstractions<'a, 'a>, Vec<Reference<'a>>) {
    let mut abstractions = Vec::new();
    for node in ctx.nodes(&["class_definition"]) {
        if python_is_abstraction(ctx, node) {
            if let Some(name) = node.child_by_field_name("name") {
                abstractions.push((ctx.node_text(&name), node));
            }
        }
    }
    if abstractions.is_empty() {
        return Default::default();
    }

    let mut refs = Vec::new();
    for node in ctx.nodes(&["class_definition"]) {
        let Some(name_node) = node.child_by_field_name("name") else {
            continue;
        };
        let impl_name = ctx.node_text(&name_node);
        let Some(sc) = node.child_by_field_name("superclasses") else {
            continue;
        };
        let mut cursor = sc.walk();
        for base in sc.named_children(&mut cursor) {
            if base.kind() == "keyword_argument" {
                continue; // e.g. `metaclass=ABCMeta`: not a base-class reference
            }
            refs.push(Reference {
                base: python_base_name(ctx, base),
                implementor: impl_name,
            });
        }
    }

    (abstractions, refs)
}

fn python_is_abstraction(ctx: &LintContext, class_node: Node) -> bool {
    if let Some(sc) = class_node.child_by_field_name("superclasses") {
        if ctx.node_text(&sc).contains("ABC") {
            return true;
        }
    }
    let Some(body) = class_node.child_by_field_name("body") else {
        return false;
    };
    let mut cursor = body.walk();
    for child in body.named_children(&mut cursor) {
        if child.kind() != "decorated_definition" {
            continue;
        }
        let mut dc = child.walk();
        for d in child.children(&mut dc) {
            if d.kind() == "decorator" && ctx.node_text(&d).contains("abstractmethod") {
                return true;
            }
        }
    }
    false
}

fn python_base_name(ctx: &LintContext, node: Node) -> String {
    if node.kind() == "subscript" {
        if let Some(v) = node.child_by_field_name("value") {
            return ctx.node_text(&v).to_string();
        }
    }
    ctx.node_text(&node).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lint(lang: Lang, src: &str) -> Vec<Diagnostic> {
        crate::testing::lint(&RULE, lang, src)
    }

    // --- TS ---

    #[test]
    fn ts_interface_single_impl_flagged() {
        let src = "interface Storage { get(k: string): string; }\nclass MemStorage implements Storage { get(k: string) { return k; } }\n";
        let diags = lint(Lang::Ts, src);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].message,
            "`Storage` has a single implementation (`MemStorage`)"
        );
    }

    #[test]
    fn ts_interface_zero_impls_clean() {
        let src = "interface Storage { get(k: string): string; }\n";
        assert_eq!(lint(Lang::Ts, src).len(), 0);
    }

    #[test]
    fn ts_interface_two_impls_clean() {
        let src = "interface Storage { get(k: string): string; }\nclass A implements Storage { get(k: string) { return k; } }\nclass B implements Storage { get(k: string) { return k; } }\n";
        assert_eq!(lint(Lang::Ts, src).len(), 0);
    }

    #[test]
    fn ts_abstract_class_single_impl_flagged() {
        let src =
            "abstract class Base { abstract run(): void; }\nclass Impl extends Base { run() {} }\n";
        let diags = lint(Lang::Ts, src);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].message,
            "`Base` has a single implementation (`Impl`)"
        );
    }

    #[test]
    fn ts_generic_implements_matches_base_name() {
        let src = "interface Repo<T> { get(): T; }\nclass UserRepo implements Repo<User> { get() { return null as unknown as User; } }\n";
        assert_eq!(lint(Lang::Ts, src).len(), 1);
    }

    // --- Python ---

    #[test]
    fn python_abc_single_impl_flagged() {
        let src = "from abc import ABC\nclass Storage(ABC):\n    pass\nclass MemStorage(Storage):\n    pass\n";
        let diags = lint(Lang::Python, src);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].message,
            "`Storage` has a single implementation (`MemStorage`)"
        );
    }

    #[test]
    fn python_abstractmethod_single_impl_flagged() {
        let src = "class Storage:\n    @abstractmethod\n    def get(self):\n        pass\nclass MemStorage(Storage):\n    def get(self):\n        return None\n";
        assert_eq!(lint(Lang::Python, src).len(), 1);
    }

    #[test]
    fn python_zero_impls_clean() {
        let src = "from abc import ABC\nclass Storage(ABC):\n    pass\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_two_impls_clean() {
        let src = "from abc import ABC\nclass Storage(ABC):\n    pass\nclass A(Storage):\n    pass\nclass B(Storage):\n    pass\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_plain_base_not_abstraction_clean() {
        let src = "class Base:\n    pass\nclass Impl(Base):\n    pass\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }
}
