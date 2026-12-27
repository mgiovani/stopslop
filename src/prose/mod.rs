mod blocks;
mod code;
mod gaps;
mod grams;
pub(crate) mod hits;
mod html;
mod lines;
mod literals;
mod panel;
mod reach;
mod scan;
mod structure;
mod tags;
mod trim;
mod urls;

pub(crate) use blocks::{
    is_blank, is_comment_line, is_heading_line, is_horizontal_rule, is_ref_def_line, Block,
};
use code::{blank_fences, blank_indented_code, blank_inline_code, detect_frontmatter};
use gaps::Gaps;
pub(crate) use html::decode_entity;
pub use html::HtmlTag;
use html::{html_headings, html_paragraphs, restore_html, HtmlScan};
pub use lines::first_byte_per_line;
pub(crate) use lines::{
    compute_line_col, compute_line_starts, count_words, span_contains, ColumnMemo,
};
use lines::{compute_line_spans, line_index};
pub use panel::Panel;
use scan::PanelHits;
use structure::{scan_headings, scan_list_blocks};
pub(crate) use tags::html_comments;
use tags::{blank_template_syntax, detect_html_lang, scan_visible_comments};
pub(crate) use urls::merge_overlapping;
use urls::scan_url_spans;

use crate::context::TextNode;
use crate::lang::{Lang, NatLang};
use std::cell::OnceCell;

pub struct Heading {
    pub level: usize, // 1..=6 (count of leading '#')
    pub line: usize,  // 1-based
    pub col: usize,   // 1-based, col of first '#'
    pub text: String,
    pub byte_start: usize, // byte offset of the heading line's start
    pub byte_end: usize,
}

pub struct ListItem {
    pub line: usize,        // 1-based line of the marker
    pub marker_byte: usize, // byte offset of the '-'/'*'/'+'/digit marker
    pub ordered: bool,      // true for `1.` / `1)`, false for -/*/+
}

pub struct ListBlock {
    pub items: Vec<ListItem>, // contiguous run (see masking rules for "contiguous")
}

#[derive(Debug, Clone, Copy)]
pub struct CodeSpan {
    pub start: usize,
    pub end: usize,
    pub words: usize,
}

pub struct ProseDoc<'a> {
    pub masked: String,
    // not blanked in masked; rules opt out
    pub frontmatter: Option<(usize, usize)>,
    pub headings: Vec<Heading>,
    pub list_blocks: Vec<ListBlock>,
    pub url_spans: Vec<(usize, usize)>,
    pub code_spans: Vec<CodeSpan>,
    pub words: usize,
    pub comments: Vec<TextNode<'a>>,
    pub line_spans: Vec<(usize, usize)>,
    pub block_starts: Vec<usize>,
    pub attr_values: Vec<TextNode<'a>>,
    pub paragraphs: Option<Vec<(usize, usize)>>,
    // decoding into masked would shift byte offsets
    pub entities: Vec<(usize, char)>,
    pub bold_spans: Vec<usize>,
    pub footers: Vec<(usize, usize)>,
    // only root <html> lang; inner ones mark quotations
    pub html_lang: Option<NatLang>,
    pub style_ranges: Vec<(usize, usize)>,
    pub tags: Vec<HtmlTag>,
    pub text_spans: Vec<(usize, usize)>,
    pub(crate) style_only_attrs: Vec<(usize, usize)>,
    blocks: OnceCell<Vec<Block>>,
    panel_hits: OnceCell<Option<PanelHits>>,
    gaps: OnceCell<Gaps>,
    line_starts: Vec<usize>, // byte offset of each line start; for line_col
    col_memo: ColumnMemo,
    // count in source: blanked multibyte chars widen masked
    source: &'a str,
}

impl<'a> ProseDoc<'a> {
    fn empty(source: &'a str, line_starts: Vec<usize>) -> ProseDoc<'a> {
        ProseDoc {
            masked: String::new(),
            frontmatter: None,
            headings: Vec::new(),
            list_blocks: Vec::new(),
            url_spans: Vec::new(),
            code_spans: Vec::new(),
            words: 0,
            comments: Vec::new(),
            line_spans: Vec::new(),
            block_starts: Vec::new(),
            attr_values: Vec::new(),
            paragraphs: None,
            entities: Vec::new(),
            bold_spans: Vec::new(),
            footers: Vec::new(),
            html_lang: None,
            style_ranges: Vec::new(),
            tags: Vec::new(),
            text_spans: Vec::new(),
            style_only_attrs: Vec::new(),
            blocks: OnceCell::new(),
            panel_hits: OnceCell::new(),
            gaps: OnceCell::new(),
            line_starts,
            col_memo: ColumnMemo::default(),
            source,
        }
    }

    pub fn parse(source: &'a str) -> ProseDoc<'a> {
        let line_starts = compute_line_starts(source);
        let line_spans = compute_line_spans(source, &line_starts);

        let frontmatter = detect_frontmatter(source, &line_spans);

        let mut masked_bytes = source.as_bytes().to_vec();
        let fence_ranges = blank_fences(source, &line_spans, &mut masked_bytes);

        let is_fenced_line: Vec<bool> = line_spans
            .iter()
            .map(|&(ls, _)| span_contains(&fence_ranges, ls))
            .collect();
        let is_fm_line: Vec<bool> = line_spans
            .iter()
            .map(|&(ls, _)| frontmatter.is_some_and(|(s, e)| ls >= s && ls < e))
            .collect();

        let is_indented_code_line = blank_indented_code(
            source,
            &line_spans,
            &is_fenced_line,
            &is_fm_line,
            &mut masked_bytes,
        );
        let is_code_line: Vec<bool> = is_fenced_line
            .iter()
            .zip(&is_indented_code_line)
            .map(|(&f, &i)| f || i)
            .collect();

        let code_spans = blank_inline_code(&line_spans, &mut masked_bytes);
        let masked =
            String::from_utf8(masked_bytes).expect("masking only overwrites char-boundary spans");

        let headings = scan_headings(&masked, &line_spans, &is_code_line, &is_fm_line);
        let list_blocks =
            scan_list_blocks(source, &masked, &line_spans, &is_code_line, &is_fm_line);
        let url_spans = scan_url_spans(&masked);

        let fm_end = frontmatter.map(|(_, e)| e).unwrap_or(0);
        let words = count_words(&masked[fm_end..]);

        let comments = scan_visible_comments(source, &masked, &line_starts);

        ProseDoc {
            masked,
            frontmatter,
            headings,
            list_blocks,
            url_spans,
            code_spans,
            words,
            comments,
            line_spans,
            ..ProseDoc::empty(source, line_starts)
        }
    }

    pub fn parse_html(source: &'a str) -> ProseDoc<'a> {
        let line_starts = compute_line_starts(source);
        let line_spans = compute_line_spans(source, &line_starts);

        let prepared = blank_template_syntax(source);
        let mut masked_bytes: Vec<u8> = source
            .bytes()
            .map(|b| if b == b'\n' { b } else { b' ' })
            .collect();
        let mut scan = HtmlScan::default();
        let mut parser = tree_sitter::Parser::new();
        let tree = match parser.set_language(&crate::lang::ts_language(Lang::Html)) {
            Ok(()) => parser.parse(&prepared, None),
            Err(_) => None,
        };
        if let Some(tree) = &tree {
            restore_html(tree.root_node(), &prepared, &mut masked_bytes, &mut scan);
        }
        let masked = String::from_utf8(masked_bytes)
            .expect("restored spans are whole nodes, hence char-aligned");

        let headings = html_headings(&scan.headings, &masked, source, &line_starts, &line_spans);
        let mut url_spans = scan.url_spans;
        url_spans.extend(scan_url_spans(&masked));
        url_spans.sort_unstable_by_key(|&(s, _)| s);
        let url_spans = merge_overlapping(url_spans);
        let words = count_words(&masked);
        let columns = ColumnMemo::default();
        let text_node = |&(s, e): &(usize, usize)| {
            let (line, col) = columns.line_col(&line_starts, source, s);
            TextNode {
                text: &source[s..e],
                start_byte: s,
                end_byte: e,
                line,
                col,
                is_doc: false,
            }
        };
        let mut comments = scan_visible_comments(source, &masked, &line_starts);
        // directives in hidden subtrees must still apply
        comments.extend(scan.hidden_directives.iter().map(text_node));
        let attr_values = scan.attrs.iter().map(text_node).collect();

        let paragraphs = html_paragraphs(&scan.blocks, &masked);

        ProseDoc {
            masked,
            headings,
            url_spans,
            code_spans: scan.code_spans,
            words,
            comments,
            line_spans,
            block_starts: scan.blocks.iter().map(|b| b.0).collect(),
            attr_values,
            paragraphs: Some(paragraphs),
            entities: scan.entities,
            bold_spans: scan.bold_spans,
            footers: scan.footers,
            html_lang: tree
                .as_ref()
                .and_then(|t| detect_html_lang(t.root_node(), &prepared)),
            style_ranges: scan.style_ranges,
            tags: scan.tags,
            text_spans: scan.text_spans,
            style_only_attrs: scan.style_only_attrs,
            ..ProseDoc::empty(source, line_starts)
        }
    }

    pub fn block_initial(&self, byte: usize) -> bool {
        let idx = self.block_starts.partition_point(|&b| b <= byte);
        idx > 0
            && self.masked[self.block_starts[idx - 1]..byte]
                .trim()
                .is_empty()
    }

    pub fn line_col(&self, byte: usize) -> (usize, usize) {
        self.col_memo.line_col(&self.line_starts, self.source, byte)
    }

    // binary search: newline scans went quadratic per match
    pub fn line_span(&self, byte: usize) -> (usize, usize) {
        let idx = line_index(&self.line_starts, byte);
        let next = self.line_starts.get(idx + 1);
        let end = next.map_or(self.masked.len(), |&next| next - 1);
        (self.line_starts[idx], end)
    }

    pub fn in_frontmatter(&self, byte: usize) -> bool {
        self.frontmatter.is_some_and(|(s, e)| byte >= s && byte < e)
    }

    pub fn in_heading(&self, byte: usize) -> bool {
        let idx = self.headings.partition_point(|h| h.byte_start <= byte);
        idx > 0 && byte <= self.headings[idx - 1].byte_end
    }

    pub fn in_footer(&self, byte: usize) -> bool {
        self.footers.iter().any(|&(s, e)| s <= byte && byte < e)
    }

    pub fn in_url(&self, byte: usize) -> bool {
        self.url_span_at(byte).is_some()
    }

    pub fn url_span_at(&self, byte: usize) -> Option<(usize, usize)> {
        let idx = self.url_spans.partition_point(|&(s, _)| s <= byte);
        (idx > 0)
            .then(|| self.url_spans[idx - 1])
            .filter(|&(_, e)| byte < e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens<'d>(doc: &'d ProseDoc) -> Vec<&'d str> {
        doc.masked.split_whitespace().collect()
    }

    #[test]
    fn double_backtick_span_may_hold_a_backtick() {
        let doc = ProseDoc::parse("Use ``x ` y\u{2014}z`` here.\n");
        assert!(!doc.masked.contains('\u{2014}'));
    }

    fn list_item_count(doc: &ProseDoc) -> usize {
        doc.list_blocks.iter().map(|b| b.items.len()).sum()
    }

    #[test]
    fn prose_lines_and_fences_split_lists() {
        for between in ["plain\nplain", "```\nx\n```"] {
            let src = format!("- a\n\n{between}\n\n- b\n");
            assert_eq!(ProseDoc::parse(&src).list_blocks.len(), 2, "{between}");
        }
    }

    #[test]
    fn html_masks_tags_and_restores_text() {
        let src = "<!doctype html>\n<p class=\"lead\">Hello <em>world</em>.</p>\n";
        let doc = ProseDoc::parse_html(src);
        assert_eq!(doc.masked.len(), src.len());
        assert_eq!(tokens(&doc), ["Hello", "world", "."]);
        for (i, b) in src.bytes().enumerate() {
            assert_eq!(
                b == b'\n',
                doc.masked.as_bytes()[i] == b'\n',
                "newline moved at {i}"
            );
        }
        assert_eq!(doc.words, 3);
        assert!(doc.frontmatter.is_none() && doc.list_blocks.is_empty());
    }

    #[test]
    fn html_skips_code_form_and_vector_subtrees() {
        let src = "<script>var alertText = 1;</script><style>.a{color:red}</style>\
                   <pre>preformatted</pre><p>keep <code>inline</code> this</p>\
                   <textarea>typed</textarea><svg><text>vector</text></svg><noscript>fallback</noscript>";
        let doc = ProseDoc::parse_html(src);
        assert_eq!(tokens(&doc), ["keep", "this"]);
    }

    #[test]
    fn html_attribute_gt_and_src_value() {
        let src = "<img alt=\"a > b\" src=\"hero.png\">\n<p>after</p>\n";
        let doc = ProseDoc::parse_html(src);
        assert_eq!(tokens(&doc), ["hero.png", "after"]);
        let at = src.find("hero.png").unwrap();
        assert!(doc.in_url(at) && doc.in_url(at + 7) && !doc.in_url(at + 8));
    }

    #[test]
    fn html_unterminated_comment_leaks_no_markup() {
        let src = "<p>before</p>\n<!-- never closed\n<p>after</p>\n<div class=\"x\">tail</div>\n";
        let doc = ProseDoc::parse_html(src);
        let toks = tokens(&doc);
        assert!(toks.contains(&"before"), "{toks:?}");
        assert!(
            !toks.iter().any(|t| t.contains('<') || t.contains("class")),
            "{toks:?}"
        );
    }

    #[test]
    fn html_comment_restored_and_ignore_directive_found_outside_script() {
        let src =
            "<p>x</p> <!-- ai-slop-ignore -->\n<script>// <!-- ai-slop-ignore-file --></script>\n";
        let doc = ProseDoc::parse_html(src);
        assert!(doc.masked.contains("<!-- ai-slop-ignore -->"));
        assert_eq!(doc.comments.len(), 1);
        assert_eq!(doc.comments[0].text, "<!-- ai-slop-ignore -->");
        assert_eq!(doc.comments[0].line, 1);
    }

    #[test]
    fn html_entities_stay_blank() {
        let doc = ProseDoc::parse_html("<p>Tom &amp; Jerry &mdash; friends &#x2014; end</p>\n");
        assert_eq!(tokens(&doc), ["Tom", "Jerry", "friends", "end"]);
    }

    #[test]
    fn html_template_syntax_blanked_before_the_parse() {
        let src = "<p>{{ user.café }} has {% if a < b %}few{% else %}many{% endif %} items {# nöte #}</p>\n\
                   <p>next</p>\n";
        let doc = ProseDoc::parse_html(src);
        assert_eq!(doc.masked.len(), src.len());
        assert_eq!(tokens(&doc), ["has", "few", "many", "items", "next"]);
    }

    #[test]
    fn html_unbalanced_template_opener_fails_closed() {
        let doc = ProseDoc::parse_html("<p>{% broken</p>\n<p>visible text</p>\n");
        assert!(tokens(&doc).contains(&"visible"));
    }

    #[test]
    fn html_headings_map_to_line_spans() {
        let src = "<h1>Title</h1>\n<h2 id=\"a\">Sub <em>heading</em></h2>\n<p>body</p>\n";
        let doc = ProseDoc::parse_html(src);
        assert_eq!(doc.headings.len(), 2);
        let (h1, h2) = (&doc.headings[0], &doc.headings[1]);
        assert_eq!(
            (h1.level, h1.line, h1.col, h1.text.as_str()),
            (1, 1, 1, "Title")
        );
        assert_eq!((h2.level, h2.line, h2.text.as_str()), (2, 2, "Sub heading"));
        let line2 = src.find("<h2").unwrap();
        let line3 = src.find("<p>").unwrap();
        assert!(doc.in_heading(line2) && doc.in_heading(line2 + 5));
        assert!(!doc.in_heading(line3));
    }

    #[test]
    fn html_only_h1_to_h6_are_headings() {
        let doc = ProseDoc::parse_html(
            "<html><body><hr><h7>x</h7><header>y</header><H2>Z</H2></body></html>\n",
        );
        assert_eq!(doc.headings.len(), 1);
        assert_eq!(
            (doc.headings[0].level, doc.headings[0].text.as_str()),
            (2, "Z")
        );
    }

    #[test]
    fn html_empty_or_valueless_href_has_no_url_span() {
        let doc = ProseDoc::parse_html("<a href=\"\">x</a> <a href>y</a> <a href=z>w</a>\n");
        assert_eq!(doc.url_spans.len(), 1);
        assert!(doc.masked.contains('z'));
    }

    #[test]
    fn html_attribute_values_become_strings() {
        let src = "<p>\n<img src=\"a.png\" alt='cover' hidden data-x=bare>\n</p>\n";
        let doc = ProseDoc::parse_html(src);
        let texts: Vec<&str> = doc.attr_values.iter().map(|a| a.text).collect();
        assert_eq!(texts, ["src=\"a.png\"", "alt='cover'", "data-x=bare"]);
        assert_eq!((doc.attr_values[1].line, doc.attr_values[1].col), (2, 18));
        assert!(doc.attr_values.iter().all(|a| !a.is_doc));
        assert!(ProseDoc::parse("[x](a.png)\n").attr_values.is_empty());
    }

    #[test]
    fn hidden_html_keeps_design_attributes_and_styles_out_of_prose() {
        let source = r#"<template><svg class="icon"><path STYLE="fill: red" /></svg><style>svg { color: red }</style><h1><a href="/hidden">Hidden &mdash;</a></h1><!-- hidden --></template><p>Visible</p>"#;
        let doc = ProseDoc::parse_html(source);
        let slices = |ranges: &[(usize, usize)]| {
            ranges
                .iter()
                .map(|&(s, e)| &source[s..e])
                .collect::<Vec<_>>()
        };
        assert_eq!(
            slices(&doc.style_only_attrs),
            [r#"class="icon""#, r#"STYLE="fill: red""#]
        );
        assert_eq!(slices(&doc.style_ranges), ["svg { color: red }"]);
        assert_eq!(doc.masked.trim(), "Visible");
        assert!(
            doc.attr_values.is_empty()
                && doc.comments.is_empty()
                && doc.headings.is_empty()
                && doc.entities.is_empty()
                && doc.url_spans.is_empty()
        );
    }

    #[test]
    fn html_same_line_headings_keep_disjoint_spans() {
        let doc = ProseDoc::parse_html("<h1>One</h1><h2>Two</h2>\n<h3>Three</h3>\n");
        assert_eq!(doc.headings.len(), 2);
        assert!(doc
            .headings
            .windows(2)
            .all(|w| w[0].byte_end < w[1].byte_start));
    }

    #[test]
    fn html_block_starts_and_block_initial() {
        let src = "<div>\n<p>— Author</p>\n<p>text — more</p>\n<ul><li>one</li></ul>\n<a href=\"#\">link</a> <em>x</em>\n";
        let doc = ProseDoc::parse_html(src);
        let starts: Vec<usize> = ["<div", "<p>—", "<p>text", "<ul", "<li"]
            .iter()
            .map(|t| src.find(t).unwrap())
            .collect();
        assert_eq!(doc.block_starts, starts);
        assert!(doc.block_initial(src.find("— Author").unwrap()));
        assert!(!doc.block_initial(src.find("— more").unwrap()));
        assert!(!doc.block_initial(src.find("link").unwrap()));
    }

    #[test]
    fn html_href_is_a_url_span() {
        let src = "<a href=\"https://acme.test/?utm_source=chatgpt.com\">x</a>\n";
        let doc = ProseDoc::parse_html(src);
        let at = src.find("utm_source").unwrap();
        assert!(doc.masked.contains("utm_source=chatgpt.com"));
        assert!(doc.in_url(at));
        assert_eq!(doc.url_spans.len(), 1);
    }

    #[test]
    fn columns_count_source_chars_across_blanked_multibyte_spans() {
        let md = "`café` x\n";
        assert_eq!(ProseDoc::parse(md).line_col(md.find('x').unwrap()), (1, 8));
        let html = "<p title=\"café\">x</p>\n";
        assert_eq!(
            ProseDoc::parse_html(html).line_col(html.find('x').unwrap()),
            (1, 17)
        );
    }

    #[test]
    fn html_unclosed_p_keeps_the_text_before_the_list_it_swallows() {
        let src =
            "<p>Fast. Simple. Free.\n<ul><li>one</li></ul>\n<p>Tail.</p>\n<div><h2>T</h2></div>\n";
        let doc = ProseDoc::parse_html(src);
        let paragraphs: Vec<&str> = doc
            .paragraphs
            .as_ref()
            .unwrap()
            .iter()
            .map(|&(s, e)| &src[s..e])
            .collect();
        assert_eq!(paragraphs, ["<p>Fast. Simple. Free.\n", "<p>Tail.</p>"]);
    }

    #[test]
    fn html_footer_aside_and_nav_ranges_are_recorded() {
        let src = "<main><p>Body.</p></main>\n<footer><p>Rights.</p></footer>\n<aside><p>Note.</p></aside>\n";
        let doc = ProseDoc::parse_html(src);
        assert!(!doc.in_footer(src.find("Body").unwrap()));
        assert!(doc.in_footer(src.find("Rights").unwrap()));
        assert!(doc.in_footer(src.find("Note").unwrap()));
        assert_eq!(doc.paragraphs.as_ref().unwrap().len(), 3);
    }

    #[test]
    fn html_paragraphs_are_leaf_blocks_without_list_table_or_ui_tags() {
        let src =
            "<div class=\"hero\">Lead text</div>\n<div><h2>T</h2><p>One <em>two</em>.</p></div>\n\
                   <ul><li>item</li></ul>\n<table><tr><td>cell</td></tr></table>\n\
                   <select><option>a</option></select>\n<blockquote><p>q</p></blockquote>\n";
        let doc = ProseDoc::parse_html(src);
        let paragraphs: Vec<&str> = doc
            .paragraphs
            .as_ref()
            .unwrap()
            .iter()
            .map(|&(s, e)| &src[s..e])
            .collect();
        assert_eq!(
            paragraphs,
            [
                "<div class=\"hero\">Lead text</div>",
                "<p>One <em>two</em>.</p>",
                "<p>q</p>"
            ]
        );
        assert!(ProseDoc::parse("a\n\nb\n").paragraphs.is_none());
    }

    #[test]
    fn html_inline_code_becomes_a_code_span_and_pre_does_not() {
        let src = "<p>Run <code>stopslop --fix .</code> now.</p>\n<pre><code>x y</code></pre>\n";
        let doc = ProseDoc::parse_html(src);
        assert_eq!(doc.code_spans.len(), 1);
        let span = doc.code_spans[0];
        assert_eq!(&src[span.start..span.end], "<code>stopslop --fix .</code>");
        assert_eq!(span.words, 3);
        assert!(!doc.masked.contains("stopslop"));
    }

    #[test]
    fn html_dash_and_quote_entities_are_decoded_into_the_side_table() {
        let src = "<p>a &mdash; b &ndash; c &#8212; d &#x201C;e&#x201D; &ldquo;f&rdquo; &amp; &nbsp; &#65;</p>\n";
        let doc = ProseDoc::parse_html(src);
        let chars: String = doc.entities.iter().map(|&(_, c)| c).collect();
        assert_eq!(chars, "\u{2014}\u{2014}\u{201C}\u{201D}\u{201C}\u{201D}");
        assert_eq!(doc.entities[0].0, src.find("&mdash;").unwrap());
        assert!(doc.entities.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn markdown_has_no_block_starts() {
        let doc = ProseDoc::parse("para\n\n- item\n");
        assert!(doc.block_starts.is_empty());
        assert!(!doc.block_initial(0));
    }

    #[test]
    fn tight_nested_list_at_2_4_6_spaces_yields_one_block_of_four_items() {
        let src = "- top\n  - second\n    - third\n      - fourth\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(doc.list_blocks.len(), 1);
        assert_eq!(doc.list_blocks[0].items.len(), 4);
    }

    #[test]
    fn wrapped_parent_still_recognizes_a_nested_item() {
        let src = "- a\n  wrap one\n  wrap two\n    - nested\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(list_item_count(&doc), 2);
    }

    #[test]
    fn over_indented_tight_child_is_not_an_item() {
        let src = "- item\n      - x\n"; // 6 spaces > "- item"'s content col (2) + 3
        let doc = ProseDoc::parse(src);
        assert_eq!(list_item_count(&doc), 1);
    }

    #[test]
    fn blank_then_indented_child_is_blanked_as_code_not_an_item() {
        let src = "- item\n\n      - x\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(list_item_count(&doc), 1);
    }

    #[test]
    fn lazy_paragraph_after_blank_ends_the_list() {
        let src = "- a\n\nPlain.\n    - x\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(list_item_count(&doc), 1);
    }

    #[test]
    fn paragraph_of_a_shallower_item_keeps_that_items_nesting() {
        let src = "- a\n  - b\n\n  more of a\n    - c\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(list_item_count(&doc), 3);
    }

    #[test]
    fn inline_code_faking_indent_is_not_an_item() {
        let src = "- a\n  - b\n      `-v` - verbose\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(list_item_count(&doc), 2);
    }

    #[test]
    fn fence_then_indented_bullet_is_not_an_item() {
        let src = "```\ncode\n```\n    - x\n";
        let doc = ProseDoc::parse(src);
        assert!(doc.list_blocks.is_empty());
    }

    #[test]
    fn ordered_parent_with_four_space_child_is_an_item() {
        let src = "10. foo\n    - bar\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(list_item_count(&doc), 2);
    }

    #[test]
    fn tab_nested_child_is_an_item() {
        let src = "- a\n\t- b\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(list_item_count(&doc), 2);
    }

    #[test]
    fn fenced_block_fully_blanked_and_length_preserved() {
        let src = "before\n```\ncode here\nmore code\n```\nafter\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(doc.masked.len(), src.len());
        for line in doc.masked.lines().skip(1).take(4) {
            assert!(line.chars().all(|c| c == ' '), "line not blanked: {line:?}");
        }
        assert!(doc.masked.starts_with("before"));
        assert!(doc.masked.trim_end().ends_with("after"));
    }

    #[test]
    fn unterminated_fence_blanks_through_eof() {
        let src = "text\n```\nunterminated\nstill inside\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(doc.masked.len(), src.len());
        for line in doc.masked.lines().skip(1) {
            assert!(line.chars().all(|c| c == ' '), "line not blanked: {line:?}");
        }
    }

    #[test]
    fn line_col_maps_known_byte() {
        let src = "one\ntwo\nthree\n";
        let doc = ProseDoc::parse(src);
        let byte = src.find("two").unwrap();
        assert_eq!(doc.line_col(byte), (2, 1));
        let byte = src.find("ree").unwrap();
        assert_eq!(doc.line_col(byte), (3, 3));
    }

    #[test]
    fn long_line_columns_across_utf8_checkpoints() {
        let src = format!("é\r\n{}", "港".repeat(2000));
        let doc = ProseDoc::parse(&src);
        for offset in (0..=6000).rev() {
            assert_eq!(doc.line_col(4 + offset), (2, 1 + offset / 3));
        }
    }

    #[test]
    fn line_col_memo_is_exact_for_any_query_order_and_multibyte_text() {
        for src in ["héllo — wörld\nsecond — line\n\nx\n", "no — newline", ""] {
            let doc = ProseDoc::parse(src);
            let expect = |byte: usize| {
                let byte = byte.min(src.len());
                let line_start = src[..byte].rfind('\n').map_or(0, |i| i + 1);
                let line = 1 + src[..byte].matches('\n').count();
                (line, 1 + src[line_start..byte].chars().count())
            };
            let bytes: Vec<usize> = src.char_indices().map(|(b, _)| b).collect();
            let forward_then_back = bytes.iter().chain(bytes.iter().rev());
            let zigzag = bytes
                .iter()
                .zip(bytes.iter().rev())
                .flat_map(|(a, b)| [a, b]);
            for &byte in forward_then_back.chain(zigzag) {
                assert_eq!(doc.line_col(byte), expect(byte), "{src:?} byte {byte}");
            }
            assert_eq!(doc.line_col(src.len()), expect(src.len()), "{src:?} eof");
            assert_eq!(
                doc.line_col(src.len() + 7),
                expect(src.len()),
                "{src:?} past eof"
            );
        }
    }

    #[test]
    fn inline_code_span_is_blanked() {
        let src = "text with `some code` inline\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(doc.masked.len(), src.len());
        assert!(!doc.masked.contains('`'));
        assert!(!doc.masked.contains("some code"));
        assert!(doc.masked.contains("text with"));
        assert!(doc.masked.contains("inline"));
    }

    #[test]
    fn frontmatter_detected_and_excluded_from_words() {
        let src = "---\ntitle: Test\ndate: 2025-01-01\n---\nActual body text here.\n";
        let doc = ProseDoc::parse(src);
        let (s, e) = doc.frontmatter.expect("frontmatter should be detected");
        assert_eq!(s, 0);
        assert_eq!(&src[..e], "---\ntitle: Test\ndate: 2025-01-01\n---");
        assert!(doc.in_frontmatter(5)); // inside "title: Test"
        assert!(!doc.in_frontmatter(e + 1)); // past the closing fence
        assert_eq!(doc.words, 4);
    }

    #[test]
    fn no_frontmatter_when_doc_does_not_open_with_dashes() {
        let doc = ProseDoc::parse("# Heading\n\nBody text.\n");
        assert!(doc.frontmatter.is_none());
    }

    #[test]
    fn unterminated_frontmatter_falls_through_as_ordinary_prose() {
        let src = "---\ntitle: Test\ndate: 2025-01-01\nBody text goes here without a close.\n";
        let doc = ProseDoc::parse(src);
        assert!(doc.frontmatter.is_none());
        assert!(!doc.in_frontmatter(5));
        assert_eq!(doc.masked, src);
    }

    #[test]
    fn indented_code_block_is_blanked_and_prose_around_it_survives() {
        let src = "Here is how to use it:\n\n    function example() {\n      return leverage(robust);\n    }\n\nThat's it.\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(doc.masked.len(), src.len());
        assert!(!doc.masked.contains("leverage"));
        assert!(!doc.masked.contains("function example"));
        assert!(doc.masked.contains("Here is how to use it"));
        assert!(doc.masked.contains("That's it"));
    }

    #[test]
    fn indented_continuation_of_a_paragraph_is_not_treated_as_code() {
        let src = "This paragraph continues\n    onto an indented line with no blank before it.\n";
        let doc = ProseDoc::parse(src);
        assert_eq!(doc.masked, src);
    }

    #[test]
    fn ignore_comment_in_inline_code_is_not_a_real_suppression() {
        let doc = ProseDoc::parse(
            "Use `<!-- ai-slop-ignore-file -->` to suppress everything.\n\nReal body text.\n",
        );
        assert!(doc.comments.is_empty());
    }

    #[test]
    fn real_ignore_comment_outside_code_is_still_recognized() {
        let doc = ProseDoc::parse("Body text. <!-- ai-slop-ignore -->\nMore text.\n");
        assert_eq!(doc.comments.len(), 1);
    }

    #[test]
    fn merged_spans_are_disjoint_and_span_contains_uses_half_open_ranges() {
        let merged = merge_overlapping(vec![(0, 5), (0, 3), (5, 10), (12, 20), (14, 16), (30, 31)]);
        assert_eq!(merged, vec![(0, 10), (12, 20), (30, 31)]);
        assert!(merge_overlapping(Vec::new()).is_empty());
        for byte in 0..40 {
            let brute = [(0, 10), (12, 20), (30, 31)]
                .iter()
                .any(|&(s, e)| byte >= s && byte < e);
            assert_eq!(span_contains(&merged, byte), brute, "byte {byte}");
        }
        assert!(!span_contains(&[], 0));
    }

    #[test]
    fn in_heading_in_url_url_span_at_and_line_span_match_brute_force_scans() {
        let src = "# Heading One\n\n\
Intro prose before any code, see [docs](https://a.test/docs) for details.\n\n\
```rust\nfn code() {}\n```\n\n\
## Heading Two\n\n\
More prose after the fence with a bare https://a.test/bare url and more text.\n\n\
### Last heading without a newline";
        let doc = ProseDoc::parse(src);

        fn brute_in_heading(doc: &ProseDoc, byte: usize) -> bool {
            doc.headings
                .iter()
                .any(|h| byte >= h.byte_start && byte <= h.byte_end)
        }
        fn brute_url_span_at(doc: &ProseDoc, byte: usize) -> Option<(usize, usize)> {
            doc.url_spans
                .iter()
                .find(|&&(s, e)| byte >= s && byte < e)
                .copied()
        }
        fn brute_line_span(src: &str, byte: usize) -> (usize, usize) {
            let byte = byte.min(src.len());
            let start = src[..byte].rfind('\n').map_or(0, |i| i + 1);
            let end = src[byte..].find('\n').map_or(src.len(), |i| byte + i);
            (start, end)
        }

        assert!(!doc.headings.is_empty(), "fixture should contain headings");
        assert!(
            !doc.url_spans.is_empty(),
            "fixture should contain URL spans"
        );
        assert_eq!(
            doc.url_spans.len(),
            2,
            "duplicate/overlapping matches on the same URL should merge to one disjoint span"
        );

        for byte in 0..=src.len() {
            assert_eq!(
                doc.in_heading(byte),
                brute_in_heading(&doc, byte),
                "in_heading mismatch at byte {byte}"
            );
            assert_eq!(
                doc.url_span_at(byte),
                brute_url_span_at(&doc, byte),
                "url_span_at mismatch at byte {byte}"
            );
            assert_eq!(doc.in_url(byte), doc.url_span_at(byte).is_some());
            assert_eq!(
                doc.line_span(byte),
                brute_line_span(src, byte),
                "line_span mismatch at byte {byte}"
            );
        }
    }

    #[test]
    fn html_lang_parses_common_tag_shapes() {
        for (src, want) in [
            (
                "<html lang=\"pt-BR\"><body>x</body></html>\n",
                Some(NatLang::PtBr),
            ),
            (
                "<html lang='pt_br'><body>x</body></html>\n",
                Some(NatLang::PtBr),
            ),
            ("<html lang=PT><body>x</body></html>\n", Some(NatLang::PtBr)),
            (
                "<html lang=\"en\"><body>x</body></html>\n",
                Some(NatLang::En),
            ),
            (
                "<!doctype html>\n<html lang=\"pt-BR\"><body>x</body></html>\n",
                Some(NatLang::PtBr),
            ),
        ] {
            assert_eq!(ProseDoc::parse_html(src).html_lang, want, "{src}");
        }
    }

    #[test]
    fn html_lang_ignores_a_decoy_tag_inside_a_leading_comment() {
        let src =
            "<!-- fallback: <html lang=\"en\"> -->\n<html lang=\"pt-BR\"><body>x</body></html>\n";
        assert_eq!(ProseDoc::parse_html(src).html_lang, Some(NatLang::PtBr));
    }

    #[test]
    fn html_lang_ignores_inner_element_and_unknown_or_missing_tags() {
        let inner = "<html><body><p lang=\"pt-BR\">x</p></body></html>\n";
        assert_eq!(ProseDoc::parse_html(inner).html_lang, None);
        let missing = "<html><body>x</body></html>\n";
        assert_eq!(ProseDoc::parse_html(missing).html_lang, None);
        let unknown = "<html lang=\"fr\"><body>x</body></html>\n";
        assert_eq!(ProseDoc::parse_html(unknown).html_lang, None);
    }

    #[test]
    fn html_lang_is_none_for_the_markdown_family() {
        assert_eq!(ProseDoc::parse("hello\n").html_lang, None);
    }
}
