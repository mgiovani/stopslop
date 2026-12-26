use crate::image::ImageDoc;
use crate::imports_data::DepIndex; // re-exported via rules::imports_data
use crate::lang::{Lang, NatLang};
use crate::prose::ProseDoc;
use crate::style::StyleDoc;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use tree_sitter::{LanguageRef, Node, Tree, TreeCursor};

#[derive(Debug, Clone)]
pub struct TextNode<'a> {
    pub text: &'a str,
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: usize,  // 1-based start line
    pub col: usize,   // 1-based start col
    pub is_doc: bool, // Rust /// //! /** /*! ; TS /** JSDoc ; Python docstring
}

pub struct LintContext<'a> {
    pub display_path: String,
    pub source: &'a str,
    pub index: Option<&'a NodeIndex<'a>>, // None for prose langs (no tree)
    pub lang: Lang,
    pub comments: &'a [TextNode<'a>],
    pub strings: &'a [TextNode<'a>],
    pub is_test_path: bool,
    pub is_stub_file: bool,              // .pyi
    pub deps: Option<&'a DepIndex>,      // Some only under --check-imports
    pub prose: Option<&'a ProseDoc<'a>>, // Some only for prose langs (see lang::Lang::is_prose)
    pub image: Option<&'a ImageDoc>,     // Some only for image langs (see lang::Lang::is_image)
    pub style: Option<&'a StyleDoc<'a>>, // Some only for lang::STYLE_LANGS
    pub natlangs: &'a [NatLang],
}

impl<'a> LintContext<'a> {
    pub fn nodes(&self, kinds: &[&'static str]) -> Vec<Node<'a>> {
        self.index.map_or_else(Vec::new, |index| index.nodes(kinds))
    }
    pub fn pos(&self, node: &Node) -> (usize, usize) {
        let p = node.start_position();
        (p.row + 1, p.column + 1)
    }
    pub fn node_text(&self, node: &Node) -> &'a str {
        &self.source[node.byte_range()]
    }
    pub fn in_comment_or_string(&self, byte: usize) -> bool {
        self.comments
            .iter()
            .chain(self.strings.iter())
            .any(|n| byte >= n.start_byte && byte < n.end_byte)
    }
}

// col is 0-based; TextNode columns are 1-based
pub(crate) fn is_leading(source: &str, start_byte: usize, col: usize) -> bool {
    let line_start = start_byte - col;
    source[line_start..start_byte].trim().is_empty()
}

thread_local! {
    // tree-sitter compares against every kind name
    static KIND_IDS: RefCell<HashMap<(Lang, &'static str), u16>> = RefCell::default();
}

pub struct NodeIndex<'t> {
    lang: Lang,
    grammar: LanguageRef<'t>,
    all: Vec<Node<'t>>,
    by_kind: Vec<Vec<usize>>,  // kind slot -> positions in `all`
    commented: HashSet<usize>, // ids of nodes with a comment child
}

impl<'t> NodeIndex<'t> {
    pub fn nodes(&self, kinds: &[&'static str]) -> Vec<Node<'t>> {
        let ids = kinds.iter().filter_map(|k| self.kind_id(k));
        let found: Vec<&Vec<usize>> = ids
            .map(|id| &self.by_kind[self.slot(id)])
            .filter(|positions| !positions.is_empty())
            .collect();
        let mut positions: Vec<usize> = found.iter().copied().flatten().copied().collect();
        if found.len() > 1 {
            positions.sort_unstable();
            positions.dedup();
        }
        positions.into_iter().map(|i| self.all[i]).collect()
    }

    // ERROR's id lies far past the grammar's kinds
    fn slot(&self, id: u16) -> usize {
        usize::from(id).min(self.by_kind.len() - 1)
    }

    pub(crate) fn has_comment_child(&self, node: &Node) -> bool {
        self.commented.contains(&node.id())
    }

    fn kind_id(&self, kind: &'static str) -> Option<u16> {
        let id = KIND_IDS.with_borrow_mut(|ids| {
            let find = || self.grammar.id_for_node_kind(kind, true);
            *ids.entry((self.lang, kind)).or_insert_with(find)
        });
        (id != 0).then_some(id)
    }
}

pub fn extract<'t, 'a>(
    tree: &'t Tree,
    source: &'a str,
    lang: Lang,
) -> (Vec<TextNode<'a>>, Vec<TextNode<'a>>, NodeIndex<'t>) {
    let (comment_kinds, string_kinds): (&[&'static str], &[&'static str]) = match lang {
        Lang::Ts | Lang::Tsx => (&["comment"], &["string", "template_string"]),
        Lang::Python => (&["comment"], &["string"]),
        Lang::Go => (
            &["comment"],
            &["interpreted_string_literal", "raw_string_literal"],
        ),
        Lang::Rust => (
            &["line_comment", "block_comment"],
            &["string_literal", "raw_string_literal"],
        ),
        Lang::Css => (&["comment"], &["string_value"]),
        Lang::Md | Lang::Mdx | Lang::Txt | Lang::Rst | Lang::Html | Lang::Image => (&[], &[]),
    };

    let mut index = NodeIndex {
        lang,
        grammar: tree.language(),
        all: Vec::new(),
        by_kind: vec![Vec::new(); tree.language().node_kind_count() + 1],
        commented: HashSet::new(),
    };
    let comment_ids: Vec<u16> = comment_kinds
        .iter()
        .filter_map(|k| index.kind_id(k))
        .collect();
    let string_ids: Vec<u16> = string_kinds
        .iter()
        .filter_map(|k| index.kind_id(k))
        .collect();

    let mut comments = Vec::new();
    let mut strings = Vec::new();
    let mut c = tree.walk();
    walk_with_parent(&mut c, &mut |node, parent| {
        if !node.is_named() {
            return true;
        }
        let id = node.kind_id();
        let slot = index.slot(id);
        index.by_kind[slot].push(index.all.len());
        index.all.push(node);
        if comment_ids.contains(&id) {
            index.commented.extend(parent.map(|p| p.id()));
            comments.push(make_text_node(
                node,
                source,
                is_doc_comment(lang, &source[node.byte_range()]),
            ));
        } else if string_ids.contains(&id) {
            strings.push(make_text_node(node, source, is_doc_string(lang, parent)));
        }
        true
    });
    if lang == Lang::Css {
        let block_comments = comments.len();
        let line_comments = scss_line_comments(source, &comments[..block_comments]);
        comments.extend(line_comments);
    }
    (comments, strings, index)
}

// tree-sitter-css lacks line comments
fn scss_line_comments<'a>(source: &'a str, block_comments: &[TextNode<'a>]) -> Vec<TextNode<'a>> {
    let mut out = Vec::new();
    let mut offset = 0;
    for (i, line) in source.split_inclusive('\n').enumerate() {
        let trimmed = line.trim_start();
        let lead = line.len() - trimmed.len();
        let inside_block = {
            let at = offset + lead;
            let i = block_comments.partition_point(|c| c.start_byte <= at);
            i > 0 && at < block_comments[i - 1].end_byte
        };
        if trimmed.starts_with("//") && !inside_block {
            let text = trimmed.trim_end();
            out.push(TextNode {
                text,
                start_byte: offset + lead,
                end_byte: offset + lead + text.len(),
                line: i + 1,
                col: line[..lead].chars().count() + 1,
                is_doc: false,
            });
        }
        offset += line.len();
    }
    out
}

pub(crate) fn walk_tree<'t>(c: &mut TreeCursor<'t>, f: &mut impl FnMut(Node<'t>) -> bool) {
    walk_with_parent(c, &mut |node, _| f(node));
}

// iterative: recursion overflowed the stack on deep nesting
fn walk_with_parent<'t>(
    c: &mut TreeCursor<'t>,
    f: &mut impl FnMut(Node<'t>, Option<Node<'t>>) -> bool,
) {
    let mut ancestors = Vec::new();
    loop {
        let node = c.node();
        if f(node, ancestors.last().copied()) && c.goto_first_child() {
            ancestors.push(node);
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return;
            }
            ancestors.pop();
        }
    }
}

fn make_text_node<'t, 'a>(node: Node<'t>, source: &'a str, is_doc: bool) -> TextNode<'a> {
    let p = node.start_position();
    TextNode {
        text: &source[node.byte_range()],
        start_byte: node.start_byte(),
        end_byte: node.end_byte(),
        line: p.row + 1,
        col: p.column + 1,
        is_doc,
    }
}

pub(crate) fn is_doc_comment(lang: Lang, text: &str) -> bool {
    match lang {
        Lang::Ts | Lang::Tsx => text.starts_with("/**"),
        Lang::Python | Lang::Go => false,
        Lang::Rust => {
            text.starts_with("///")
                || text.starts_with("//!")
                || text.starts_with("/**")
                || text.starts_with("/*!")
        }
        Lang::Css => false,
        Lang::Md | Lang::Mdx | Lang::Txt | Lang::Rst | Lang::Html | Lang::Image => false,
    }
}

// Node::parent searches from the root
fn is_doc_string(lang: Lang, parent: Option<Node>) -> bool {
    lang == Lang::Python && parent.is_some_and(|p| p.kind() == "expression_statement")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use std::collections::BTreeSet;
    use tree_sitter::Parser;

    #[test]
    fn nodes_query_matches_a_kind_filtered_preorder_walk() {
        let samples = [
            (Lang::Ts, "const f = (a: number) => { /* a */ try { g(42) } catch (e) {} }; // b\n"),
            (Lang::Python, "import os\nf = lambda: 0  # a\nclass A(B):\n    def f(self):\n        try:\n            pass\n        except Exception:\n            pass\n"),
            (Lang::Go, "package p\nimport \"fmt\"\nfunc f() { // a\n if err != nil { } }\n"),
            (Lang::Rust, "use std::io;\n// a\nfn f() -> i32 { /* b */ match g() { Err(_) => {} Ok(_) => {} } }\n"),
        ];
        for (lang, src) in samples {
            let mut p = Parser::new();
            p.set_language(&crate::lang::ts_language(lang)).unwrap();
            let tree = p.parse(src, None).unwrap();
            let (comments, strings, index) = extract(&tree, src, lang);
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
            let mut preorder = Vec::new();
            walk_tree(&mut tree.walk(), &mut |n| {
                if n.is_named() {
                    preorder.push(n);
                }
                true
            });
            let kinds: Vec<&'static str> = preorder
                .iter()
                .map(|n| n.kind())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .map(|kind| &*kind.to_string().leak())
                .collect();
            for &k in &kinds {
                let expected: Vec<Node> =
                    preorder.iter().copied().filter(|n| n.kind() == k).collect();
                assert_eq!(ctx.nodes(&[k]), expected, "{lang:?} kind {k:?}");
            }
            assert_eq!(ctx.nodes(&kinds), preorder, "{lang:?} every kind at once");
            assert!(ctx.nodes(&["no_such_kind"]).is_empty());
            for n in &preorder {
                let direct = n
                    .named_children(&mut n.walk())
                    .any(|c| c.kind().ends_with("comment"));
                assert_eq!(index.has_comment_child(n), direct, "{lang:?} {n:?}");
            }
        }
    }

    fn css_comments(src: &str) -> Vec<String> {
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(Lang::Css))
            .unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, _, _) = extract(&tree, src, Lang::Css);
        comments.iter().map(|c| c.text.to_string()).collect()
    }

    #[test]
    fn scss_line_comments_are_extracted_for_suppression() {
        let src = "// ai-slop-ignore SLOP053\n  // second\na { color: red }\n";
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(Lang::Css))
            .unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, _, _) = extract(&tree, src, Lang::Css);
        let found: Vec<_> = comments.iter().map(|c| (c.line, c.col, c.text)).collect();
        assert!(found.contains(&(1, 1, "// ai-slop-ignore SLOP053")));
        assert!(found.contains(&(2, 3, "// second")));
    }

    #[test]
    fn a_double_slash_line_inside_a_block_comment_is_not_a_scss_comment() {
        let src = "/*\n// ai-slop-ignore SLOP053\n*/\n// real\na { color: red }\n";
        assert_eq!(
            css_comments(src),
            ["/*\n// ai-slop-ignore SLOP053\n*/", "// real"]
        );
    }

    #[test]
    fn nodes_query_is_empty_for_prose_ctx() {
        let ctx = LintContext {
            display_path: "t.md".into(),
            source: "",
            index: None,
            lang: Lang::Md,
            comments: &[],
            strings: &[],
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: None,
            image: None,
            style: None,
            natlangs: crate::lang::ALL_NATLANGS,
        };
        assert!(ctx.nodes(&["paragraph"]).is_empty());
    }

    #[test]
    fn deeply_nested_source_does_not_overflow_the_stack() {
        let src = format!("const x = {}1{};\n", "[".repeat(20_000), "]".repeat(20_000));
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(Lang::Ts)).unwrap();
        let tree = p.parse(&src, None).unwrap();
        let mut visited = 0usize;
        let mut c = tree.walk();
        walk_tree(&mut c, &mut |_| {
            visited += 1;
            true
        });
        assert!(visited > 20_000, "visited {visited} nodes");
    }

    #[test]
    fn the_walk_hands_down_the_same_parent_as_a_root_search() {
        let src = "def f():\n    \"\"\"Doc.\"\"\"\n    g('a', [x for x in 'b'])\n    'c', 'd'\nclass (:\n  'e'\n";
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(Lang::Python))
            .unwrap();
        let tree = p.parse(src, None).unwrap();
        assert!(tree.root_node().has_error());
        walk_with_parent(&mut tree.walk(), &mut |node, parent| {
            assert_eq!(parent, node.parent(), "{node:?}");
            true
        });
    }

    #[test]
    fn walk_tree_skips_children_when_told_not_to_descend() {
        let src = "function f() { return [1, [2, [3]]]; }\n";
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(Lang::Ts)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let mut seen_array = false;
        let mut inside_array = 0usize;
        walk_tree(&mut tree.walk(), &mut |n| {
            if n.kind() == "array" {
                seen_array = true;
                return false;
            }
            if n.kind() == "number" {
                inside_array += 1;
            }
            true
        });
        assert!(seen_array);
        assert_eq!(inside_array, 0);
    }
}
