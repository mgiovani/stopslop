use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, PROSE_LANGS};
use crate::prose::{first_byte_per_line, Panel};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP012",
    name: "LLM tool / citation artifact tokens",
    tier: Tier::A,
    langs: PROSE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

pub(crate) static RE_TOKENS: Panel = Panel::new(&[
    r"turn\d+(search|view|news|forecast|image|product)\d+|:?contentReference\[oaicite:\s*\d+\]|(?-u:\b)oai_citation(?-u:\b)|\[attached_file:\d+\]|(?-u:\b)grok_card(?-u:\b)|(?-u:\b)grok_render_citation_card_json(?-u:\b)|【\d+†[Ll]\d+(?:-L?\d+)?】|\[cite:\s*\d+(?:\s*,\s*\d+)*\]|utm_source=chatgpt\.com|:::writing|(?-u:\b)attributableIndex(?-u:\b)",
]);

// repeated or end-anchored, else v2+1 would match
pub(crate) static RE_CITATION_COUNT: Panel = Panel::new(&[
    r"(?m)(?-u:\b)[A-Z][A-Za-z.]{2,}\+\d+(?:[A-Z][A-Za-z.]{2,}\+\d+)+(?-u:\b)|(?-u:\b)[A-Z][A-Za-z.]{2,}\+\d+\s*$",
]);

// a plus between a name and a digit
fn joined_counts(text: &str) -> Vec<usize> {
    let joins = |at: &usize| {
        let name = |c: char| c.is_ascii_alphabetic() || c == '.';
        text[..*at].ends_with(name) && text[at + 1..].starts_with(char::is_numeric)
    };
    let pluses = text.match_indices('+').map(|(at, _)| at);
    pluses.filter(joins).collect()
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    let counts = RE_CITATION_COUNT.find_near(doc, &joined_counts(&doc.masked));
    let bytes = RE_TOKENS.find_in(doc).into_iter().chain(counts);
    let bytes = bytes.map(|m| m.start());
    let by_line = first_byte_per_line(doc, bytes);
    for &byte in by_line.values() {
        let (line, col) = doc.line_col(byte);
        out.push(Diagnostic::at(
            rule,
            ctx,
            line,
            col,
            "LLM tool/citation artifact token left in text",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        crate::testing::lint(&RULE, Lang::Md, src)
    }

    #[test]
    fn flags_search_tool_token() {
        let diags = diagnostics_for("The figures were pulled from turn0search0 directly.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP012");
    }

    #[test]
    fn flags_content_reference_token() {
        let diags = diagnostics_for("Latency dropped 18%.:contentReference[oaicite:1]{index=1}\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn flags_bracketed_source_marker() {
        let diags = diagnostics_for("This was confirmed in the thread [cite: 4].\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn flags_utm_source_inside_url() {
        let diags = diagnostics_for(
            "See https://rust-lang.org/blog?utm_source=chatgpt.com for the announcement.\n",
        );
        assert_eq!(
            diags.len(),
            1,
            "utm_source must fire even inside a URL span"
        );
    }

    #[test]
    fn flags_repeated_citation_count_token() {
        let diags = diagnostics_for("Guidance references IT Governance+3ISO+3 among others.\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn ignores_lowercase_version_string() {
        let diags = diagnostics_for("This release requires v2+1 of the client SDK or newer.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn skips_code_fence() {
        let diags = diagnostics_for(
            "Body text.\n```\n:contentReference[oaicite:9]\n```\nMore body text follows.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn a_single_count_mid_line_is_quiet() {
        assert!(diagnostics_for("We cite Reuters+3 in the text below.\n").is_empty());
        let at_end = diagnostics_for("The claim is widely sourced. Reuters+3\n");
        assert_eq!(at_end.len(), 1);
    }
}
