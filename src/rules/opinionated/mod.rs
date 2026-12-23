pub mod comment_words;
pub mod docstring;
pub mod file_length;

#[cfg(test)]
fn flagged_lines(
    rule: &'static crate::registry::RuleDef,
    lang: crate::Lang,
    src: &str,
) -> Vec<usize> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&crate::lang::ts_language(lang))
        .unwrap();
    let tree = parser.parse(src, None).unwrap();
    let (comments, strings, index) = crate::context::extract(&tree, src, lang);
    let ctx = crate::context::LintContext {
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
    let mut out = Vec::new();
    (rule.check)(rule, &ctx, &mut out);
    out.iter().map(|d| d.line).collect()
}
