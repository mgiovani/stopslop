use crate::context::{extract, LintContext};
use crate::diagnostic::Diagnostic;
use crate::image::ImageDoc;
use crate::lang::{ts_language, Lang, NatLang, ALL_NATLANGS};
use crate::prose::ProseDoc;
use crate::registry::RuleDef;
use crate::style::{CssDoc, StyleDoc};
use tree_sitter::Parser;

pub(crate) fn lint(rule: &'static RuleDef, lang: Lang, src: &str) -> Vec<Diagnostic> {
    lint_natlangs(rule, lang, src, ALL_NATLANGS)
}

pub(crate) fn lint_natlangs(
    rule: &'static RuleDef,
    lang: Lang,
    src: &str,
    natlangs: &[NatLang],
) -> Vec<Diagnostic> {
    with_context(lang, src, |ctx| run(rule, &LintContext { natlangs, ..ctx }))
}

pub(crate) fn flagged_lines(rule: &'static RuleDef, lang: Lang, src: &str) -> Vec<usize> {
    lint(rule, lang, src).iter().map(|d| d.line).collect()
}

pub(crate) fn assert_counts(rule: &'static RuleDef, lang: Lang, cases: &[(&str, usize)]) {
    for (src, count) in cases {
        assert_eq!(lint(rule, lang, src).len(), *count, "{src}");
    }
}

// each class list on its own `div`
pub(crate) fn assert_class_counts(rule: &'static RuleDef, cases: &[(&str, usize)]) {
    for (class, count) in cases {
        let src = format!("<div class=\"{class}\">x</div>\n");
        assert_eq!(lint(rule, Lang::Html, &src).len(), *count, "{class}");
    }
}

pub(crate) fn lint_image(rule: &'static RuleDef, bytes: &[u8]) -> Vec<Diagnostic> {
    let doc = ImageDoc::parse(bytes).unwrap();
    let ctx = LintContext {
        image: Some(&doc),
        ..bare_context(Lang::Image, "")
    };
    run(rule, &ctx)
}

pub(crate) fn run(rule: &'static RuleDef, ctx: &LintContext) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    (rule.check)(rule, ctx, &mut out);
    out
}

pub(crate) fn with_context<R>(lang: Lang, src: &str, f: impl FnOnce(LintContext) -> R) -> R {
    if lang.is_prose() {
        return with_prose_context(lang, src, f);
    }
    if lang == Lang::Css {
        let doc = CssDoc::parse(src);
        return f(LintContext {
            comments: &doc.comments,
            strings: &doc.strings,
            style: Some(&doc.style),
            ..bare_context(lang, src)
        });
    }
    let mut parser = Parser::new();
    parser.set_language(&ts_language(lang)).unwrap();
    let tree = parser.parse(src, None).unwrap();
    let (comments, strings, index) = extract(&tree, src, lang);
    let style = (lang == Lang::Tsx).then(|| StyleDoc::from_jsx(&index, src, &strings));
    f(LintContext {
        index: Some(&index),
        comments: &comments,
        strings: &strings,
        style: style.as_ref(),
        ..bare_context(lang, src)
    })
}

fn with_prose_context<R>(lang: Lang, src: &str, f: impl FnOnce(LintContext) -> R) -> R {
    let html = lang == Lang::Html;
    let doc = if html {
        ProseDoc::parse_html(src)
    } else {
        ProseDoc::parse(src)
    };
    let style = html.then(|| StyleDoc::from_html(&doc, src));
    f(LintContext {
        comments: &doc.comments,
        strings: &doc.attr_values,
        prose: Some(&doc),
        style: style.as_ref(),
        ..bare_context(lang, src)
    })
}

fn bare_context(lang: Lang, src: &str) -> LintContext<'_> {
    LintContext {
        display_path: "test".to_string(),
        source: src,
        index: None,
        lang,
        comments: &[],
        strings: &[],
        is_test_path: false,
        is_stub_file: false,
        deps: None,
        prose: None,
        image: None,
        style: None,
        natlangs: ALL_NATLANGS,
    }
}

// U+017F folds to s and U+212A to k
pub(crate) fn case_variants(text: &str) -> [String; 3] {
    let folded = text.replace('s', "\u{17F}").replace('k', "\u{212A}");
    [text.to_string(), text.to_uppercase(), folded]
}

// parser skips CRC, so a dummy works
pub(crate) fn png(chunks: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (chunk_type, data) in chunks {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(chunk_type.as_bytes());
        out.extend_from_slice(data);
        out.extend_from_slice(&[0, 0, 0, 0]);
    }
    out
}

pub(crate) fn text_chunk(keyword: &str, value: &str) -> Vec<u8> {
    [keyword.as_bytes(), &[0], value.as_bytes()].concat()
}

pub(crate) fn ztxt_chunk(keyword: &str) -> Vec<u8> {
    let compression_method = 0;
    let header = [0, compression_method];
    [keyword.as_bytes(), &header, b"not-real-zlib-data"].concat()
}
