mod code;
mod prose;

use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::prose::{compute_line_col, compute_line_starts};
use crate::registry::RuleDef;
use code::{string_glyphs, typescript_glyphs};
use prose::prose_glyphs;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP057",
    name: "Decorative separator glyph",
    tier: Tier::B,
    langs: &[
        Lang::Ts,
        Lang::Tsx,
        Lang::Python,
        Lang::Go,
        Lang::Rust,
        Lang::Md,
        Lang::Mdx,
        Lang::Txt,
        Lang::Rst,
        Lang::Html,
    ],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_MATCHES: usize = 2;

const SEPARATORS: [char; 3] = ['\u{B7}', '\u{2022}', '\u{2192}'];

// fits the longest entity, &#x2192;
const MAX_ENTITY_BYTES: usize = 10;

static ENTITY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#?[0-9A-Za-z]{1,8};").unwrap());

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let glyphs = match ctx.lang {
        Lang::Ts | Lang::Tsx => typescript_glyphs(ctx),
        Lang::Python | Lang::Rust | Lang::Go => string_glyphs(ctx),
        _ => prose_glyphs(ctx),
    };
    if glyphs.len() < MIN_MATCHES {
        return;
    }
    let line_starts = compute_line_starts(ctx.source);
    for (byte, glyph) in glyphs {
        let (line, col) = compute_line_col(&line_starts, ctx.source, byte);
        out.push(Diagnostic::at(
            rule,
            ctx,
            line,
            col,
            format!(
                "decorative `{glyph}` separator between tokens; use layout (gap, separate elements) or a comma"
            ),
        ));
    }
}

type Candidate = (usize, usize, Option<char>);

fn accepted(source: &str, candidates: Vec<Candidate>) -> Vec<(usize, char)> {
    let found: BTreeSet<(usize, char)> = candidates
        .into_iter()
        .filter_map(|(from, to, glyph)| {
            let glyph = glyph.filter(|g| SEPARATORS.contains(g))?;
            flanked(source, from, to).then_some((from, glyph))
        })
        .collect();
    found.into_iter().collect()
}

fn flanked(source: &str, start: usize, end: usize) -> bool {
    let gap = |c: char| c == ' ' || c == '\u{A0}';
    let before = source[..start].strip_suffix(gap);
    let after = source[end..].strip_prefix(gap);
    matches!((before, after), (Some(b), Some(a))
        if b.chars().next_back().is_some_and(|c| !c.is_whitespace())
            && a.chars().next().is_some_and(|c| !c.is_whitespace()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::extract;
    use crate::lang::ts_language;
    use crate::prose::ProseDoc;

    fn diagnostics_for(lang: Lang, src: &str) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        if lang.is_prose() {
            let doc = if lang == Lang::Html {
                ProseDoc::parse_html(src)
            } else {
                ProseDoc::parse(src)
            };
            let ctx = context(lang, src, &[], None, Some(&doc));
            check(&RULE, &ctx, &mut out);
            return out;
        }
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&ts_language(lang)).unwrap();
        let tree = parser.parse(src, None).unwrap();
        let (comments, strings, index) = extract(&tree, src, lang);
        let mut ctx = context(lang, src, &strings, Some(&index), None);
        ctx.comments = &comments;
        check(&RULE, &ctx, &mut out);
        out
    }

    fn context<'a>(
        lang: Lang,
        src: &'a str,
        strings: &'a [crate::context::TextNode<'a>],
        index: Option<&'a crate::context::NodeIndex<'a>>,
        prose: Option<&'a ProseDoc<'a>>,
    ) -> LintContext<'a> {
        LintContext {
            display_path: "t".into(),
            source: src,
            index,
            lang,
            comments: &[],
            strings,
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose,
            image: None,
            style: None,
            natlangs: ALL_NATLANGS,
        }
    }

    fn tsx(src: &str) -> Vec<Diagnostic> {
        diagnostics_for(Lang::Tsx, src)
    }

    fn html(src: &str) -> Vec<Diagnostic> {
        diagnostics_for(Lang::Html, src)
    }

    #[test]
    fn prose_chain_reports_each_column() {
        for lang in [Lang::Md, Lang::Mdx, Lang::Txt, Lang::Rst] {
            let d = diagnostics_for(lang, "a \u{b7} b \u{b7} c");
            assert_eq!(d.iter().map(|d| d.col).collect::<Vec<_>>(), [3, 7]);
        }
    }

    #[test]
    fn a_glyph_after_block_markers_is_a_bullet() {
        for src in [
            "> \u{2022} one\n> \u{2022} two\n",
            "| \u{2022} one | \u{2022} two |\n",
            "- \u{2192} one\n- \u{2192} two\n",
            "## \u{2192} One\n\n## \u{2192} Two\n",
            "1. \u{2192} one\n2. \u{2192} two\n",
        ] {
            assert!(diagnostics_for(Lang::Md, src).is_empty(), "{src}");
        }
        let items = "- Tier: 1 \u{b7} Priority: 2\n- Docs \u{b7} Blog\n";
        assert_eq!(diagnostics_for(Lang::Md, items).len(), 2);
    }

    #[test]
    fn embedded_markup_and_literal_blocks_are_quiet() {
        let chain = "a \u{b7} b \u{b7} c";
        for (lang, src) in [
            (Lang::Md, format!("<pre>\n{chain}\n</pre>\n")),
            (Lang::Md, format!("See <code>{chain}</code>.\n")),
            (Lang::Md, format!("<img src=\"n.png\" alt=\"{chain}\">\n")),
            (Lang::Mdx, format!("{{/* {chain} */}}\n")),
            (Lang::Mdx, format!("export const nav = \"{chain}\"\n")),
            (Lang::Rst, format!(".. code-block:: text\n\n   {chain}\n")),
            (Lang::Rst, format!(".. {chain}\n")),
            (Lang::Rst, format!(">>> show()\n{chain}\n")),
        ] {
            assert!(diagnostics_for(lang, &src).is_empty(), "{src}");
            let after = format!("{src}\n{chain}\n");
            assert_eq!(diagnostics_for(lang, &after).len(), 2, "{after}");
        }
    }

    #[test]
    fn a_stray_backtick_or_bracket_hides_nothing_past_its_block() {
        let chain = "a \u{b7} b \u{b7} c";
        for src in [
            format!("- the ` char\n- {chain}\n- the ` char\n"),
            format!("see ![ here\n\n{chain}\n\nand ] there\n"),
        ] {
            assert_eq!(diagnostics_for(Lang::Md, &src).len(), 2, "{src}");
        }
    }

    #[test]
    fn python_docstrings_are_quiet() {
        let doc = "def f():\n    \"\"\"a \u{b7} b \u{b7} c\"\"\"\n";
        assert!(diagnostics_for(Lang::Python, doc).is_empty());
        let string = "MENU = \"a \u{b7} b \u{b7} c\"\n";
        assert_eq!(diagnostics_for(Lang::Python, string).len(), 2);
    }

    #[test]
    fn hidden_markdown_does_not_supply_a_second_match() {
        let src = "---\ntitle: a \u{b7} b\n---\nA \u{b7} B\n![a [b] \u{b7} c](pic)\n[link](<a \u{b7} b>)\n`a \u{b7} b`\n\n    a \u{b7} b\n\n```mermaid\na \u{2192} b\n```\n";
        assert!(diagnostics_for(Lang::Md, src).is_empty());
    }

    #[test]
    fn multiline_code_stops_at_a_matching_run_or_paragraph_boundary() {
        let src =
            "Before ``a \u{b7} b\n`c \u{b7} d`` after.\n\nUnmatched `a \u{b7} b\n \t\nc \u{b7} d`";
        let lines: Vec<_> = diagnostics_for(Lang::Md, src)
            .iter()
            .map(|d| d.line)
            .collect();
        assert_eq!(lines, [4, 6]);
    }

    #[test]
    fn flags_jsx_text_and_counts_a_chain() {
        let d = tsx("const a = <p>Home \u{b7} Docs \u{b7} Blog</p>;\n");
        assert_eq!(d.iter().map(|d| d.col).collect::<Vec<_>>(), [19, 26]);
    }

    #[test]
    fn flags_string_literals_and_escapes() {
        let d = tsx("const a = \"a \u{2022} b\";\nconst b = `c \\u00b7 d`;\n");
        assert_eq!(d.len(), 2);
        assert_eq!(
            tsx("const a = \"a \u{2192} b\", b = 'c \u{2192} d';\n").len(),
            2
        );
    }

    #[test]
    fn a_single_occurrence_is_quiet() {
        assert!(tsx("const a = <p>Home \u{b7} Docs</p>;\n").is_empty());
    }

    #[test]
    fn comments_and_code_do_not_count() {
        let src =
            "// a \u{b7} b \u{b7} c\n/* d \u{2192} e \u{2192} f */\nconst x = a > b ? 1 : 2;\n";
        assert!(tsx(src).is_empty());
    }

    #[test]
    fn tight_and_one_sided_glyphs_are_quiet() {
        assert!(tsx("const a = [\"DALL·E\", \"a ·b\", \"c· d\", \"e→f\"];\n").is_empty());
    }

    #[test]
    fn html_text_attribute_and_nbsp_forms_are_flagged() {
        let src = "<p>a \u{2022} b</p>\n<p title=\"c \u{2192} d\">e\u{A0}\u{B7}\u{A0}f</p>\n";
        assert_eq!(html(src).len(), 3);
    }

    #[test]
    fn html_entities_are_flagged() {
        let src = "<nav><a>A</a> &middot; <a>B</a> &#183; <a>C</a> &#xb7; <a>D</a> &bull; <a>E</a> &#8226; <a>F</a> &rarr; <a>G</a> &#8594; <a>H</a></nav>\n";
        assert_eq!(html(src).len(), 7);
        let d = html("<p>a &middot; b &middot; c</p>\n");
        assert_eq!((d[0].line, d[0].col), (1, 6));
    }

    #[test]
    fn html_script_style_and_comments_are_quiet() {
        let src = "<script>var a = \"b \u{B7} c \u{B7} d\";</script>\n<style>a::after { content: \"x \u{2192} y \u{2192} z\"; }</style>\n<!-- e \u{2022} f \u{2022} g -->\n";
        assert!(html(src).is_empty());
    }

    #[test]
    fn a_line_leading_marker_is_not_ours() {
        assert!(html("<p>\n\u{2192} first\n\u{2192} second\n\u{2192} third\n</p>\n").is_empty());
        assert!(html("<p>x</p>\n  \u{2022} first\n  \u{2022} second\n").is_empty());
    }

    #[test]
    fn jsx_entities_are_decoded_in_text_and_attributes() {
        let src =
            "const a = <p title=\"x &middot; y\">x &middot; y &#XB7; z &#xB7; w &bull; v</p>;\n";
        assert_eq!(tsx(src).len(), 5);
    }

    #[test]
    fn a_plain_string_does_not_decode_entities() {
        assert!(tsx("const b = \"p &middot; q &middot; r &#183; s\";\n").is_empty());
    }

    #[test]
    fn a_jsx_attribute_string_does_not_decode_escapes() {
        assert!(tsx("const a = <p title=\"a \\u00b7 b\" alt=\"c \\u00b7 d\">x</p>;\n").is_empty());
        assert_eq!(
            tsx("const a = <p title={\"a \\u00b7 b\"} alt={\"c \\u00b7 d\"}>x</p>;\n").len(),
            2
        );
    }

    #[test]
    fn jsx_text_does_not_decode_escapes() {
        assert!(tsx("const a = <p>a \\u00b7 b \\u00b7 c</p>;\n").is_empty());
    }

    #[test]
    fn escapes_match_in_any_hex_case() {
        let src = "const a = [\"a \\u00B7 b\", \"c \\xB7 d\", \"e \\u{B7} f\", `g \\u{2022} h`, \"i \\u2192 j\"];\n";
        assert_eq!(tsx(src).len(), 5);
        assert!(tsx("const a = [\"a \\u00b8 b\", \"c \\u0041 d\"];\n").is_empty());
    }

    #[test]
    fn a_jsx_comment_is_quiet() {
        assert!(tsx("const a = <p>{/* a \u{B7} b \u{B7} c */}</p>;\n").is_empty());
    }

    #[test]
    fn html_attribute_entities_are_flagged() {
        let src = "<a title=\"x &middot; y &#xB7; z\">k</a>\n";
        assert_eq!(html(src).len(), 2);
    }

    #[test]
    fn html_comment_entities_are_quiet() {
        assert!(html("<!-- a &middot; b &bull; c -->\n<p x=\"1\">y</p>\n").is_empty());
    }

    #[test]
    fn html_preformatted_code_is_quiet() {
        let src = "<pre>a \u{B7} b</pre><code>c \u{B7} d</code><textarea>e \u{B7} f</textarea>\n";
        assert!(html(src).is_empty());
    }

    #[test]
    fn a_trailing_glyph_with_nothing_after_it_is_quiet() {
        assert!(tsx("const a = <p>a \u{B7} b \u{B7}</p>; // \u{B7}").is_empty());
        assert_eq!(html("<p>a \u{B7} b \u{B7} c</p> &middot;").len(), 2);
    }
}
