mod classes;
mod css;
mod jsx;

use crate::context::{NodeIndex, TextNode};
use crate::prose::{compute_line_starts, ColumnMemo, ProseDoc};
use classes::{class_tokens, has_template_syntax, strings_within, unquote};
use css::{html_attribute, scan, Sheet};
use jsx::jsx_style_object;
use std::borrow::Cow;
use std::ops::Range;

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

pub struct CssDoc<'a> {
    pub style: StyleDoc<'a>,
    pub comments: Vec<TextNode<'a>>,
    pub strings: Vec<TextNode<'a>>,
}

impl<'a> CssDoc<'a> {
    pub fn parse(source: &'a str) -> Self {
        let mut sheet = Sheet::default();
        scan(source, 0..source.len(), "", 0, &mut sheet);
        let line_starts = compute_line_starts(source);
        let style = StyleDoc::finish(source, sheet.decls, Vec::new(), line_starts);
        let text_node = |span: &Range<usize>| {
            let (line, col) = style.line_col(span.start);
            TextNode {
                text: &source[span.clone()],
                start_byte: span.start,
                end_byte: span.end,
                line,
                col,
                is_doc: false,
            }
        };
        CssDoc {
            comments: sheet.comments.iter().map(text_node).collect(),
            strings: sheet.strings.iter().map(text_node).collect(),
            style,
        }
    }
}

impl<'a> StyleDoc<'a> {
    pub fn from_html(doc: &ProseDoc<'a>, source: &'a str) -> Self {
        let mut sheet = Sheet::default();
        for &(start, end) in &doc.style_ranges {
            scan(source, start..end, "", 0, &mut sheet);
        }
        let mut class_lists = Vec::new();
        let visible = doc.attr_values.iter().map(|a| a.start_byte..a.end_byte);
        let hidden = doc.hidden_style_attrs.iter().map(|&(s, e)| s..e);
        for span in visible.chain(hidden) {
            html_attribute(source, span, &mut sheet, &mut class_lists);
        }
        Self::finish(
            source,
            sheet.decls,
            class_lists,
            compute_line_starts(source),
        )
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

#[cfg(test)]
mod tests {
    use super::classes::unquote;
    use super::jsx::kebab_case;
    use super::*;
    use crate::context::extract;
    use crate::lang::{ts_language, Lang};
    use tree_sitter::Parser;

    fn css(src: &str) -> StyleDoc<'_> {
        CssDoc::parse(src).style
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
    fn declarations_carry_their_block_and_nearest_rule_selector() {
        let cases: [(&str, &[(&str, &str)]); 7] = [
            (
                "a { color: red; b { margin: 0 } top: 1px }",
                &[("color", "a"), ("margin", "b"), ("top", "a")],
            ),
            (
                "@media print { c, d { left: 0; @supports (x: y) { f: g } } }",
                &[("left", "c, d"), ("f", "c, d")],
            ),
            ("@font-face { font-family: x }", &[("font-family", "")]),
            (
                "@keyframes k { from { top: 0 } 50% { top: 1px } } e { top: 2px }",
                &[("top", ""), ("top", ""), ("top", "e")],
            ),
            ("} } h { i: j", &[("i", "h")]),
            ("a { color: red;", &[("color", "a")]),
            (
                ".x { @include y { color: red } &:hover { color: blue } }",
                &[("color", ".x"), ("color", "&:hover")],
            ),
        ];
        for (src, want) in cases {
            let doc = css(src);
            let mut got: Vec<_> = doc.decls.iter().collect();
            got.sort_by_key(|d| d.start);
            let got: Vec<_> = got.iter().map(|d| (&*d.property, d.selector)).collect();
            assert_eq!(got, want, "{src}");
        }
    }

    #[test]
    fn separators_inside_strings_urls_and_comments_never_split() {
        let src =
            "a { background: url(data:x;base64,{}); content: \"a;b}\"; /* c: d; } */ top: 0 }";
        assert_eq!(
            pairs(&css(src)),
            [
                ("background", "url(data:x;base64,{})"),
                ("content", "\"a;b}\""),
                ("top", "0")
            ]
        );
    }

    #[test]
    fn scss_syntax_never_hides_a_neighboring_declaration() {
        let src = "$m: (a: b, c: d);\n.a-#{$i} { // note: x;\n  width: #{$w}px; @extend .b; color: red }\n";
        let doc = css(src);
        assert_eq!(pairs(&doc), [("width", "#{$w}px"), ("color", "red")]);
        assert_eq!(doc.decls[0].selector, ".a-#{$i}");
    }

    #[test]
    fn comments_and_strings_are_text_nodes() {
        let src = "/*\n// inside\n*/\n// real\na { b: url(//cdn/x) \"s\" } // tail\n";
        let file = CssDoc::parse(src);
        let comments: Vec<_> = file.comments.iter().map(|c| (c.line, c.text)).collect();
        assert_eq!(
            comments,
            [(1, "/*\n// inside\n*/"), (4, "// real"), (5, "// tail")]
        );
        assert_eq!(file.strings[0].text, "\"s\"");
    }

    #[test]
    fn an_unclosed_paren_or_comment_stays_inside_its_block() {
        assert_eq!(
            pairs(&css("a { b: c( } d { e: f }")),
            [("b", "c("), ("e", "f")]
        );
        assert_eq!(pairs(&css("a { b: c } /* d { e: f }")), [("b", "c")]);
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
            html("<style>a { color: </style><p style=\"::;\" class=\"\">")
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
    fn normalized_blanks_comments_and_keeps_offsets() {
        let normalized = |src: &'static str| css(src).decls[0].normalized.to_string();
        assert_eq!(
            normalized("a{b:#FFF /* \u{e9} */ 1PX}"),
            "#fff          1px"
        );
        assert_eq!(normalized("a{b:'A/*' /*\"*/ \"/*\"}"), "'a/*'       \"/*\"");
        assert_eq!(normalized("a{b:X, // Y\n Z}"), "x,     \n z");
        assert!(matches!(
            css("a{b:red}").decls[0].normalized,
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn trailing_comments_stay_out_of_values_and_selectors() {
        for src in [
            "body { color: red // was #6366f1\n}",
            "body /* page */ { color: red /* was #6366f1 */ }",
            "body // page\n{ color: red }",
            "\u{feff}body { color: red }",
        ] {
            let doc = css(src);
            assert_eq!(pairs(&doc), [("color", "red")], "{src}");
            assert_eq!(doc.decls[0].selector, "body", "{src}");
            let start = doc.decls[0].value_start;
            assert_eq!(&src[start..start + 3], "red", "{src}");
        }
    }

    #[test]
    fn line_comments_open_only_at_a_boundary() {
        let texts = |src: &'static str| -> Vec<&'static str> {
            CssDoc::parse(src).comments.iter().map(|c| c.text).collect()
        };
        let every_boundary = "//a\r\nb{//c\n d: e;//f\n}//g";
        assert_eq!(texts(every_boundary), ["//a", "//c", "//f", "//g"]);
        assert_eq!(texts("\u{feff}// first\na { b: c }"), ["// first"]);
        assert_eq!(
            texts("@include x(\n // see (docs, it's\n 1);"),
            ["// see (docs, it's"]
        );
        for src in [
            "a { b: url( //cdn/x.png) }",
            "a { b: url(//cdn) }",
            "a { b: c//d }",
        ] {
            assert!(texts(src).is_empty(), "{src}");
        }
    }

    #[test]
    fn escapes_urls_and_interpolation_do_not_open_anything() {
        for src in [
            ".don\\'t { x: y } a { b: c }",
            ".content-\\[\\{\\}\\] { x: y } a { b: c }",
            ".\\\u{e9} { x: y } a { b: c }",
            "i { x: url(/img/*.png) } a { b: c }",
            "i { x: URL(data:image/svg+xml;utf8,<style>p{q:r}</style>) } a { b: c }",
            "i { x: calc(#{f(#{$k})} - 1px) } a { b: c }",
            "i { x: url(#{f(\"x.png\")}) } a { b: c }",
            "i { x: \"y\\\r\nz\" } a { b: c }",
        ] {
            let doc = css(src);
            let last = doc.decls.last().unwrap();
            assert_eq!(doc.decls.len(), 2, "{src}");
            assert_eq!((&*last.property, last.selector), ("b", "a"), "{src}");
        }
    }

    #[test]
    fn unclosed_constructs_never_hide_the_next_rule() {
        for src in [
            "@media (min-width: 1px {\n a { x: y }\n}\nb { c: d }",
            ".a:not(.b {\n x: y;\n}\nb { c: d }",
            "a { x: \"open\n}\nb { c: d }",
            "a { x: url(open\n}\nb { c: d }",
            "a { x: y) }\nb { c: d }",
        ] {
            let doc = css(src);
            let last = doc.decls.last().unwrap();
            assert_eq!((last.selector, last.value), ("b", "d"), "{src}");
        }
        assert!(CssDoc::parse("a { b: \"open\n}").strings.is_empty());
        let escaped = r#"a { b: "x\"; y: z"; c: d }"#;
        assert_eq!(pairs(&css(escaped)), [("b", r#""x\"; y: z""#), ("c", "d")]);
    }

    #[test]
    fn property_comments_empty_values_and_prefixed_keyframes() {
        let doc = css("a { color /* x */: red; b: ; }\n@-webkit-keyframes k { from { top: 0 } }");
        assert_eq!(pairs(&doc), [("color", "red"), ("top", "0")]);
        assert_eq!(doc.decls[1].selector, "");
    }

    #[test]
    fn unquoted_and_upper_case_style_attributes_keep_offsets_and_blocks() {
        let src = "<p STYLE=color:red>x</p>\n<p style=\"top: 0\">y</p>\n";
        let doc = html(src);
        assert_eq!(pairs(&doc), [("color", "red"), ("top", "0")]);
        let start = doc.decls[0].value_start;
        assert_eq!(&src[start..start + 3], "red");
        assert_eq!(doc.blocks().count(), 2);
    }
}
