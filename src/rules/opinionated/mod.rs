pub mod comment_words;
pub mod docstring;
pub mod file_length;

#[cfg(test)]
fn flagged_lines(
    rule: &'static crate::registry::RuleDef,
    lang: crate::Lang,
    src: &str,
) -> Vec<usize> {
    crate::testing::lint(rule, lang, src)
        .iter()
        .map(|d| d.line)
        .collect()
}
