use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::prose::{
    compute_line_col, compute_line_starts, decode_entity, merge_overlapping, span_contains,
    ProseDoc,
};
use crate::registry::RuleDef;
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

/// One separator in a breadcrumb or footer is ordinary; the tell is the habit of repeating it.
const MIN_MATCHES: usize = 2;

const SEPARATORS: [char; 3] = ['\u{B7}', '\u{2022}', '\u{2192}'];

/// Longest entity this rule decodes (`&#x2192;`), so a stray `&` never scans far for its `;`.
const MAX_ENTITY_BYTES: usize = 10;

static LITERAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[·•→]").unwrap());

/// A JavaScript string literal decodes escapes; JSX text and attribute strings decode entities.
static ESCAPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\u([0-9a-fA-F]{4})|\\u\{([0-9a-fA-F]{1,6})\}|\\x([0-9a-fA-F]{2})").unwrap()
});

static ENTITY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#?[0-9A-Za-z]{1,8};").unwrap());

/// Reports each spaced separator glyph once the file holds `MIN_MATCHES` of them, anchored at the
/// glyph. A glyph that opens its line separates nothing, so it stays quiet.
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

fn typescript_glyphs(ctx: &LintContext) -> Vec<(usize, char)> {
    let mut candidates: Vec<Candidate> = Vec::new();
    let jsx_attr_strings = jsx_attribute_strings(ctx);
    for s in ctx.strings {
        candidates.extend(literals(s.text, s.start_byte));
        if !jsx_attr_strings.contains(&s.start_byte) {
            candidates.extend(decoded(&ESCAPE, s.text, s.start_byte, decode_escape));
        }
    }
    for n in ctx.nodes(&["jsx_text"]) {
        candidates.extend(literals(ctx.node_text(&n), n.start_byte()));
    }
    for n in ctx.nodes(&["html_character_reference"]) {
        candidates.push((
            n.start_byte(),
            n.end_byte(),
            decode_entity(ctx.node_text(&n)),
        ));
    }
    accepted(ctx.source, candidates)
}

/// Start bytes of `title="..."`-style attribute strings, which JSX reads verbatim: `\u00b7` there
/// is six characters, not a middle dot. `title={"..."}` is a JS string and still decodes.
fn jsx_attribute_strings(ctx: &LintContext) -> BTreeSet<usize> {
    ctx.nodes(&["jsx_attribute"])
        .into_iter()
        .flat_map(|attr| {
            let mut cursor = attr.walk();
            attr.named_children(&mut cursor)
                .filter(|c| c.kind() == "string")
                .map(|c| c.start_byte())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn string_glyphs(ctx: &LintContext) -> Vec<(usize, char)> {
    let docstrings: Vec<(usize, usize)> = ctx
        .strings
        .iter()
        .filter(|s| s.is_doc)
        .map(|s| (s.start_byte, s.end_byte))
        .collect();
    let mut candidates = Vec::new();
    for node in ctx.nodes(&[
        "string_content",
        "interpreted_string_literal_content",
        "raw_string_literal_content",
    ]) {
        if !span_contains(&docstrings, node.start_byte()) {
            candidates.extend(literals(ctx.node_text(&node), node.start_byte()));
        }
    }
    accepted(ctx.source, candidates)
}

static IMAGE_ALT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!\[(?:\\.|[^\[\]\\]|\[[^\[\]]*\])*\]").unwrap());
static LINK_METADATA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)(?:\]\(\s*|^ {0,3}\[[^\]\n]+\]:[ \t]*)(?:<[^<>\n]*>|[^()\s]+)(?:\s+(?:"[^"]*"|'[^']*'|\([^)]*\)))?"#).unwrap()
});

static CODE_DELIMITER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"`+|\n[ \t\r]*\n|\n[ \t]*(?:[-*+|]|#{1,6}|\d{1,9}[.)])[ \t]").unwrap()
});

static HTML_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[A-Za-z][^<>]*>").unwrap());

static MDX_MODULE_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(?:import|export) .*$").unwrap());

/// Spans from each `open` to the next `close`. An `open` nothing closes hides nothing.
fn delimited(text: &str, open: &str, close: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(start) = text[at..].find(open).map(|i| at + i) {
        let Some(end) = text[start..].find(close).map(|i| start + i + close.len()) else {
            break;
        };
        spans.push((start, end));
        at = end;
    }
    spans
}

/// reST directives and comments with their indented bodies, and doctest blocks.
fn rst_literal_lines(doc: &ProseDoc) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut directive: Option<usize> = None;
    let mut doctest = false;
    for &(start, end) in &doc.line_spans {
        let line = &doc.masked[start..end];
        let text = line.trim_start();
        if text.is_empty() {
            doctest = false;
            continue;
        }
        let indent = line.len() - text.len();
        if directive.is_some_and(|outer| indent <= outer) {
            directive = None;
        }
        if directive.is_none() && (text == ".." || text.starts_with(".. ")) {
            directive = Some(indent);
        }
        doctest |= text.starts_with(">>> ");
        if doctest || directive.is_some() {
            spans.push((start, end));
        }
    }
    spans
}

fn multiline_code_spans(source: &str, doc: &ProseDoc) -> Vec<(usize, usize)> {
    if !doc.masked.contains('`') {
        return Vec::new();
    }
    let mut masked = doc.masked.clone();
    // A multiline opener can claim a delimiter already paired by the line-local code mask.
    for span in &doc.code_spans {
        masked.replace_range(span.start..span.end, &source[span.start..span.end]);
    }
    let runs: Vec<_> = CODE_DELIMITER.find_iter(&masked).collect();
    let mut spans = Vec::new();
    for paragraph in runs.split(|m| m.as_str().starts_with('\n')) {
        let mut next = std::collections::HashMap::new();
        let mut closes = vec![None; paragraph.len()];
        for (i, run) in paragraph.iter().enumerate().rev() {
            closes[i] = next.insert(run.len(), i);
        }
        let mut i = 0;
        while i < paragraph.len() {
            let start = paragraph[i].start();
            let escapes = masked[..start]
                .bytes()
                .rev()
                .take_while(|&b| b == b'\\')
                .count();
            if escapes % 2 == 0 {
                if let Some(end) = closes[i] {
                    spans.push((start, paragraph[end].end()));
                    i = end;
                }
            }
            i += 1;
        }
    }
    spans
}

fn prose_glyphs(ctx: &LintContext) -> Vec<(usize, char)> {
    let Some(doc) = ctx.prose else {
        return Vec::new();
    };
    let mut hidden = Vec::new();
    if ctx.lang != Lang::Html {
        hidden.extend(multiline_code_spans(ctx.source, doc));
        hidden.extend_from_slice(&doc.url_spans);
        for re in [&*IMAGE_ALT, &*LINK_METADATA, &*HTML_TAG] {
            hidden.extend(
                re.find_iter(&doc.masked)
                    .filter(|m| !m.as_str().contains("\n\n"))
                    .map(|m| (m.start(), m.end())),
            );
        }
        for (open, close) in [("<pre", "</pre>"), ("<code", "</code>")] {
            hidden.extend(delimited(&doc.masked, open, close));
        }
    }
    if ctx.lang == Lang::Mdx {
        hidden.extend(delimited(&doc.masked, "{/*", "*/}"));
        let lines = MDX_MODULE_LINE.find_iter(&doc.masked);
        hidden.extend(lines.map(|m| (m.start(), m.end())));
    }
    if ctx.lang == Lang::Rst {
        hidden.extend(rst_literal_lines(doc));
    }
    hidden.extend(doc.frontmatter);
    hidden.extend(doc.comments.iter().map(|c| (c.start_byte, c.end_byte)));
    hidden.sort_unstable();
    let hidden = merge_overlapping(hidden);
    // `masked` keeps comment text for the rules that read it, so literal glyphs need the filter.
    let mut candidates: Vec<Candidate> = literals(&doc.masked, 0)
        .filter(|&(from, ..)| {
            !span_contains(&hidden, from)
                && (ctx.lang == Lang::Html || !opens_block(ctx.source, from))
        })
        .collect();
    for attr in &doc.attr_values {
        candidates.extend(literals(attr.text, attr.start_byte));
        candidates.extend(decoded(&ENTITY, attr.text, attr.start_byte, decode_entity));
    }
    for &(byte, glyph) in &doc.entities {
        let len = ctx.source.as_bytes()[byte..]
            .iter()
            .take(MAX_ENTITY_BYTES)
            .position(|&b| b == b';')
            .map_or(1, |i| i + 1);
        candidates.push((byte, byte + len, Some(glyph)));
    }
    accepted(ctx.source, candidates)
}

static BLOCK_MARKERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|\|)[ \t\x{A0}]*(?:(?:>|[-*+]|#{1,6}|\d{1,9}[.)])[ \t\x{A0}]*)*$").unwrap()
});

/// True when only list, quote, heading or table-cell markers come before the glyph on its line.
fn opens_block(source: &str, byte: usize) -> bool {
    let line = source[..byte].rfind('\n').map_or(0, |i| i + 1);
    BLOCK_MARKERS.is_match(&source[line..byte])
}

/// Separator glyphs among the candidates that sit between two tokens, deduped by byte because
/// string literals nest and an attribute value overlaps the masked stream.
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

fn literals(text: &str, offset: usize) -> impl Iterator<Item = Candidate> + '_ {
    LITERAL.find_iter(text).map(move |m| {
        (
            offset + m.start(),
            offset + m.end(),
            m.as_str().chars().next(),
        )
    })
}

fn decoded<'a>(
    re: &'a Regex,
    text: &'a str,
    offset: usize,
    decode: fn(&str) -> Option<char>,
) -> impl Iterator<Item = Candidate> + 'a {
    re.find_iter(text)
        .map(move |m| (offset + m.start(), offset + m.end(), decode(m.as_str())))
}

fn decode_escape(escape: &str) -> Option<char> {
    let hex = escape
        .trim_start_matches(['\\', 'u', 'x'])
        .trim_matches(['{', '}']);
    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
}

/// A space or NBSP on each side, then a non-space char: `a · b`, never `a·b` or a line-leading
/// `→ b`.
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
