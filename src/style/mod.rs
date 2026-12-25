mod classes;
mod css;
mod jsx;

use crate::context::{NodeIndex, TextNode};
use crate::lang::Lang;
use crate::prose::{compute_line_starts, ColumnMemo, ProseDoc};
use classes::{class_tokens, has_template_syntax, strings_within, unquote};
use css::{css_trees, html_attribute, push_css_decls};
use jsx::jsx_style_object;
use std::borrow::Cow;
use tree_sitter::{Point, Range};

#[derive(Debug, Clone)]
pub struct Decl<'a> {
    // lowercase kebab-case, even from JSX objects
    pub property: Cow<'a, str>,
    pub value: &'a str,
    // lowercase, comments blanked, offsets kept
    pub normalized: Cow<'a, str>,
    pub value_start: usize,
    pub start: usize,
    pub block: usize,
    pub selector: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct ClassToken<'a> {
    pub text: &'a str,
    pub start: usize,
    pub variant: &'a str,
    pub utility: &'a str,
}

pub struct StyleDoc<'a> {
    pub decls: Vec<Decl<'a>>,
    pub class_lists: Vec<Vec<ClassToken<'a>>>,
    source: &'a str,
    line_starts: Vec<usize>,
    col_memo: ColumnMemo,
}

impl<'a> StyleDoc<'a> {
    // shortcut: SCSS can swallow declarations; needs grammar
    pub fn from_css(index: &NodeIndex<'_>, source: &'a str) -> Self {
        let mut decls = Vec::new();
        // an unparsable file has an ERROR root
        if let Some(root) = index.nodes(&["stylesheet", "ERROR"]).first() {
            push_css_decls(*root, source, &mut decls);
        }
        Self::finish(source, decls, Vec::new(), compute_line_starts(source))
    }

    pub fn for_code(
        lang: Lang,
        index: &NodeIndex<'_>,
        source: &'a str,
        strings: &[TextNode<'a>],
    ) -> Option<Self> {
        match lang {
            Lang::Css => Some(Self::from_css(index, source)),
            Lang::Tsx => Some(Self::from_jsx(index, source, strings)),
            _ => None,
        }
    }

    // included ranges keep every offset absolute
    pub fn from_html(doc: &ProseDoc<'a>, source: &'a str) -> Self {
        let line_starts = compute_line_starts(source);
        let mut decls = Vec::new();
        if !doc.style_ranges.is_empty() {
            let ranges: Vec<Range> = doc
                .style_ranges
                .iter()
                .map(|&(s, e)| Range {
                    start_byte: s,
                    end_byte: e,
                    start_point: point(&line_starts, s),
                    end_point: point(&line_starts, e),
                })
                .collect();
            for tree in css_trees(source, &ranges) {
                push_css_decls(tree.root_node(), source, &mut decls);
            }
        }
        let mut class_lists = Vec::new();
        for attr in &doc.attr_values {
            html_attribute(attr.text, attr.start_byte, &mut decls, &mut class_lists);
        }
        for &(start, end) in &doc.hidden_style_attrs {
            html_attribute(&source[start..end], start, &mut decls, &mut class_lists);
        }
        Self::finish(source, decls, class_lists, line_starts)
    }

    pub fn from_jsx(index: &NodeIndex<'_>, source: &'a str, strings: &[TextNode<'a>]) -> Self {
        let mut decls = Vec::new();
        let mut class_lists = Vec::new();
        for attr in index.nodes(&["jsx_attribute"]) {
            let Some(name) = attr.named_child(0).map(|n| &source[n.byte_range()]) else {
                continue;
            };
            match name {
                "className" | "class" => {
                    let tokens = strings_within(strings, &attr)
                        .filter(|s| !has_template_syntax(s.text))
                        .flat_map(|s| class_tokens(unquote(s.text), s.start_byte + 1))
                        .collect();
                    class_lists.push(tokens);
                }
                "style" => jsx_style_object(&attr, source, &mut decls),
                _ => {}
            }
        }
        Self::finish(source, decls, class_lists, compute_line_starts(source))
    }

    fn finish(
        source: &'a str,
        mut decls: Vec<Decl<'a>>,
        class_lists: Vec<Vec<ClassToken<'a>>>,
        line_starts: Vec<usize>,
    ) -> Self {
        decls.sort_by_key(|d| d.block);
        StyleDoc {
            decls,
            class_lists,
            source,
            line_starts,
            col_memo: ColumnMemo::default(),
        }
    }

    pub fn blocks(&self) -> impl Iterator<Item = &[Decl<'a>]> {
        self.decls.chunk_by(|a, b| a.block == b.block)
    }

    pub fn line_col(&self, byte: usize) -> (usize, usize) {
        self.col_memo.line_col(&self.line_starts, self.source, byte)
    }
}

// colons inside brackets are not variant separators
pub fn utility(token: &str) -> &str {
    split_variant(token).1
}

fn split_variant(token: &str) -> (&str, &str) {
    let mut depth = 0usize;
    let mut cut = 0;
    for (i, c) in token.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => cut = i + 1,
            _ => {}
        }
    }
    let (variant, rest) = token.split_at(cut);
    (variant, rest.trim_start_matches('!').trim_end_matches('!'))
}

fn point(line_starts: &[usize], byte: usize) -> Point {
    let row = line_starts
        .partition_point(|&s| s <= byte)
        .saturating_sub(1);
    Point {
        row,
        column: byte - line_starts[row],
    }
}

#[cfg(test)]
mod tests {
    use super::classes::unquote;
    use super::css::split_declarations;
    use super::jsx::kebab_case;
    use super::*;
    use crate::context::extract;
    use crate::lang::ts_language;
    use tree_sitter::{Node, Parser};

    fn css(src: &str) -> StyleDoc<'_> {
        let mut p = Parser::new();
        p.set_language(&ts_language(Lang::Css)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (_, _, index) = extract(&tree, src, Lang::Css);
        StyleDoc::from_css(&index, src)
    }

    fn html(src: &str) -> StyleDoc<'_> {
        StyleDoc::from_html(&ProseDoc::parse_html(src), src)
    }

    fn tsx(src: &str) -> StyleDoc<'_> {
        let mut p = Parser::new();
        p.set_language(&ts_language(Lang::Tsx)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (_, strings, index) = extract(&tree, src, Lang::Tsx);
        StyleDoc::from_jsx(&index, src, &strings)
    }

    fn pairs<'a>(doc: &'a StyleDoc) -> Vec<(&'a str, &'a str)> {
        doc.decls.iter().map(|d| (&*d.property, d.value)).collect()
    }

    #[test]
    fn css_declarations_carry_property_value_and_block() {
        let doc = css("a { color: red; Background: url(x;y) }\nb { margin: 0 !important; }\n");
        assert_eq!(
            pairs(&doc),
            [
                ("color", "red"),
                ("background", "url(x;y)"),
                ("margin", "0 !important")
            ]
        );
        assert_eq!(doc.blocks().count(), 2);
    }

    #[test]
    fn declarations_keep_the_block_and_selector_a_root_search_finds() {
        let nested = format!(
            "{}a {{ color: red }}{}",
            "@media x { ".repeat(18),
            "}".repeat(18)
        );
        for src in [
            "a { color: red; b { margin: 0 } top: 1px }\n@media print { c, d { left: 0 } }\n",
            "e { @supports (x: y) { f: g } }\n} } color: red; { h { i: j",
            "color: red;\n@font-face { font-family: x }\n<<< a { b: c }",
            "a { color: red;",
            &nested,
        ] {
            let mut p = Parser::new();
            p.set_language(&ts_language(Lang::Css)).unwrap();
            let tree = p.parse(src, None).unwrap();
            let (_, _, index) = extract(&tree, src, Lang::Css);
            let mut searched: Vec<(usize, usize, &str)> = Vec::new();
            for node in index.nodes(&["declaration"]) {
                let rule = std::iter::successors(node.parent(), Node::parent)
                    .take(16)
                    .find(|n| n.kind() == "rule_set");
                let selector = rule
                    .and_then(|r| r.named_child(0))
                    .filter(|n| n.kind() == "selectors")
                    .map_or("", |n| &src[n.byte_range()]);
                let block = node.parent().map_or(0, |p| p.start_byte());
                searched.push((block, node.start_byte(), selector));
            }
            searched.sort_by_key(|d| d.0);
            let doc = StyleDoc::from_css(&index, src);
            let carried: Vec<_> = doc
                .decls
                .iter()
                .map(|d| (d.block, d.start, d.selector))
                .collect();
            assert_eq!(carried, searched, "{src}");
            assert!(!carried.is_empty(), "{src}");
        }
    }

    #[test]
    fn scss_variables_do_not_hide_plain_declarations() {
        let doc = css("$brand: #7c3aed;\n.a { color: red; .b { margin: 0; } }\n");
        let props: Vec<_> = doc.decls.iter().map(|d| &*d.property).collect();
        assert!(
            props.contains(&"color") && props.contains(&"margin"),
            "{props:?}"
        );
    }

    #[test]
    fn html_style_element_lines_map_back_to_the_page() {
        let src = "<html>\n<head>\n<style>\nh1 {\n  color: red;\n}\n</style>\n</head></html>\n";
        let doc = html(src);
        assert_eq!(pairs(&doc), [("color", "red")]);
        let d = &doc.decls[0];
        assert_eq!(&src[d.value_start..d.value_start + 3], "red");
        assert_eq!(doc.line_col(d.start), (5, 3));
    }

    #[test]
    fn html_style_attribute_and_class_list_are_split() {
        let src =
            "<p style=\"color: red; background: url(a;b)\" class=\"md:hover:p-4 !m-2\">x</p>\n";
        let doc = html(src);
        assert_eq!(pairs(&doc), [("color", "red"), ("background", "url(a;b)")]);
        let tokens: Vec<_> = doc.class_lists[0].iter().map(|t| t.text).collect();
        assert_eq!(tokens, ["md:hover:p-4", "!m-2"]);
        let t = doc.class_lists[0][1];
        assert_eq!(&src[t.start..t.start + 4], "!m-2");
    }

    #[test]
    fn html_template_syntax_in_style_is_skipped() {
        let doc = html("<p style=\"color: {{ c }}\" class=\"a {{ b }} c\">x</p>\n");
        assert!(doc.decls.is_empty());
        let tokens: Vec<_> = doc.class_lists[0].iter().map(|t| t.text).collect();
        assert_eq!(tokens, ["a", "b", "c"]);
    }

    #[test]
    fn jsx_style_object_keys_become_kebab_case() {
        let src = "const a = <p style={{ WebkitBackgroundClip: 'text', backgroundImage: \"linear-gradient(red, blue)\", opacity: 1 }} />;\n";
        let doc = tsx(src);
        assert_eq!(
            pairs(&doc),
            [
                ("-webkit-background-clip", "text"),
                ("background-image", "linear-gradient(red, blue)"),
                ("opacity", "1")
            ]
        );
        assert_eq!(doc.blocks().count(), 1);
    }

    #[test]
    fn jsx_class_lists_read_every_string_and_skip_interpolation() {
        let src = "const a = <p className={cn(\"bg-clip-text\", x && 'text-transparent', `a ${b}`)} />;\nconst b = <i className=\"p-4\" />;\n";
        let doc = tsx(src);
        let first: Vec<_> = doc.class_lists[0].iter().map(|t| t.text).collect();
        assert_eq!(first, ["bg-clip-text", "text-transparent"]);
        assert_eq!(doc.class_lists[1][0].text, "p-4");
        let t = doc.class_lists[0][0];
        assert_eq!(&src[t.start..t.start + 12], "bg-clip-text");
    }

    #[test]
    fn utility_strips_variants_and_important_but_not_arbitrary_values() {
        assert_eq!(utility("md:hover:from-purple-500"), "from-purple-500");
        assert_eq!(utility("!bg-clip-text"), "bg-clip-text");
        assert_eq!(utility("bg-clip-text!"), "bg-clip-text");
        assert_eq!(utility("bg-[url(a:b)]"), "bg-[url(a:b)]");
    }

    #[test]
    fn split_declarations_reports_absolute_offsets() {
        let text = " color : red ;margin:0";
        let got = split_declarations(text, 100);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], ("color", "red", 109, 101));
        assert_eq!(got[1], ("margin", "0", 121, 114));
    }

    #[test]
    fn spaces_around_the_equals_sign_do_not_drop_the_attribute() {
        let doc = html("<p class = \"a b\" style = 'color: red'>x</p>\n");
        let tokens: Vec<_> = doc.class_lists[0].iter().map(|t| t.text).collect();
        assert_eq!(tokens, ["a", "b"]);
        assert_eq!(pairs(&doc), [("color", "red")]);
    }

    #[test]
    fn jsx_template_string_values_point_at_the_value() {
        let src = "const a = <p style={{ color: `#7c3aed` }} />;\n";
        let doc = tsx(src);
        let d = &doc.decls[0];
        assert_eq!(&src[d.value_start..d.value_start + 7], "#7c3aed");
    }

    #[test]
    fn empty_and_malformed_input_yields_no_declarations() {
        assert!(css("").decls.is_empty());
        assert!(css("a { color: ; }").decls.is_empty());
        assert!(html("").decls.is_empty());
        assert!(
            html("<style>a { color: red</style><p style=\"::;\" class=\"\">")
                .decls
                .is_empty()
        );
        assert!(tsx("const a = <p style={{ color: x }} className=")
            .decls
            .is_empty());
    }

    #[test]
    fn line_col_counts_characters_after_non_ascii_text_and_across_crlf() {
        let src = "a { /* \u{e9}\u{e9} */ color: red;\r\n  margin: 0 }\r\n";
        let doc = css(src);
        let color = doc.decls.iter().find(|d| d.property == "color").unwrap();
        let margin = doc.decls.iter().find(|d| d.property == "margin").unwrap();
        assert_eq!(doc.line_col(color.start), (1, 14));
        assert_eq!(doc.line_col(margin.start), (2, 3));
        assert_eq!(doc.line_col(color.start), (1, 14));
    }

    #[test]
    fn ms_prefixed_jsx_keys_keep_their_dash() {
        assert_eq!(kebab_case("msTransform"), "-ms-transform");
        assert_eq!(kebab_case("margin"), "margin");
    }

    #[test]
    fn class_tokens_carry_their_variant_and_utility() {
        let doc = html("<p class=\"md:hover:!bg-violet-600 plain\">x</p>\n");
        let [first, second] = doc.class_lists[0][..] else {
            panic!("two tokens")
        };
        assert_eq!(
            (first.variant, first.utility),
            ("md:hover:", "bg-violet-600")
        );
        assert_eq!((second.variant, second.utility), ("", "plain"));
    }

    #[test]
    fn an_unterminated_quote_keeps_the_last_character() {
        assert_eq!(unquote("\"abc\""), "abc");
        assert_eq!(unquote("\"abc"), "abc");
        assert_eq!(unquote("'\u{e9}"), "\u{e9}");
        assert_eq!(unquote(""), "");
    }

    #[test]
    fn line_col_survives_a_byte_inside_a_multibyte_character() {
        let doc = css("a { content: \"\u{e9}\" }\n");
        let mid = doc.source.find('\u{e9}').unwrap() + 1;
        assert_eq!(doc.line_col(mid), (1, 15));
        assert_eq!(doc.line_col(usize::MAX).0, 2);
    }

    #[test]
    fn a_broken_style_body_does_not_swallow_the_next_one() {
        for broken in [
            "<svg><style><![CDATA[ .a { color: red } ]]></style></svg>",
            "<template><style>.a { content: \"x</style></template>",
            "<style>.a { content: \"x</style>",
        ] {
            let src = format!(
                "{broken}
<style>.b {{ color: blue }}</style>
"
            );
            let doc = html(&src);
            assert!(
                doc.decls.iter().any(|d| d.value.trim() == "blue"),
                "{broken}"
            );
        }
    }

    #[test]
    fn for_code_builds_css_and_tsx_and_nothing_else() {
        let src = "a { color: red }";
        let mut p = Parser::new();
        p.set_language(&ts_language(Lang::Css)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (_, strings, index) = extract(&tree, src, Lang::Css);
        let doc = StyleDoc::for_code(Lang::Css, &index, src, &strings).unwrap();
        assert_eq!(pairs(&doc), [("color", "red")]);
        assert!(StyleDoc::for_code(Lang::Python, &index, src, &strings).is_none());
    }

    #[test]
    fn normalized_blanks_comments_and_keeps_offsets() {
        assert_eq!(css::normalize("#FFF /* \u{e9} */ 1PX"), "#fff          1px");
        assert_eq!(css::normalize("a /* open"), "a        ");
        assert_eq!(css::normalize("'A/*' /*\"*/ \"/*\""), "'a/*'       \"/*\"");
        assert_eq!(css::normalize("it's /* A */"), "it's        ");
        assert!(matches!(css::normalize("red"), Cow::Borrowed(_)));
    }
}
