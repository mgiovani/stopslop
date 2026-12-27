use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang};
use crate::prose::{html_comments, ProseDoc};
use crate::registry::RuleDef;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP021",
    name: "Heading & marker formatting affectations",
    tier: Tier::B,
    langs: &[Lang::Md, Lang::Mdx, Lang::Html],
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

// text-default emoji lack Emoji_Presentation, so are listed
pub(crate) const EMOJI: &str =
    r"(?:\p{Emoji_Presentation}|[\u{27A1}\u{2714}\u{25AA}\u{26A0}\u{1F6E0}])";

// em dash is excluded: the emdash rule owns
const SYMBOL: &str = r"[→⇒➔✓✗✘●▸★☆✦]";

fn marker_re(class: &str) -> Regex {
    Regex::new(&format!(
        r"^[ \t]{{0,3}}(?:#{{1,6}}[ \t]+{class}|[-*+][ \t]+{class}|{class}[ \t]+\S)"
    ))
    .unwrap()
}

static EMOJI_MARKER_RE: LazyLock<Regex> = LazyLock::new(|| marker_re(EMOJI));
static SYMBOL_MARKER_RE: LazyLock<Regex> = LazyLock::new(|| marker_re(SYMBOL));

static SENTENCE_CASE_GUARD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)[a-z]{2,}\s+[a-z]{2,}(?-u:\b)").unwrap());

static TABLE_SEPARATOR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)+\|?\s*$").unwrap()
});

static SENTENCE_END_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?]+").unwrap());

const REFERENCE_HEADINGS: &[&str] = &[
    "references",
    "appendix",
    "footnotes",
    "footnote",
    "further reading",
    "see also",
    "acknowledgments",
    "acknowledgements",
    "license",
    "licence",
    "changelog",
    "citations",
    "bibliography",
];

const REFERENCE_HEADINGS_PT_BR: &[&str] = &[
    "referências",
    "referencias",
    "apêndice",
    "apendice",
    "notas",
    "notas de rodapé",
    "leitura adicional",
    "leituras adicionais",
    "veja também",
    "ver também",
    "agradecimentos",
    "licença",
    "licenca",
    "histórico de mudanças",
    "citações",
    "bibliografia",
];

fn is_reference_heading(text: &str, use_pt_br: bool) -> bool {
    let lower = text.trim().to_lowercase();
    REFERENCE_HEADINGS.iter().any(|kw| lower.starts_with(kw))
        || (use_pt_br
            && REFERENCE_HEADINGS_PT_BR
                .iter()
                .any(|kw| lower.starts_with(kw)))
}

const STOPWORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "nor", "for", "of", "to", "in", "on", "at", "by", "with",
    "as", "from", "into", "over", "per", "via", "vs", "is", "are",
];

// do and no collide with English; lenient
const STOPWORDS_PT_BR: &[&str] = &[
    "o", "os", "um", "uma", "e", "ou", "de", "da", "do", "das", "dos", "em", "no", "na", "nos",
    "nas", "por", "para", "com", "sem", "sobre", "ao", "à", "aos", "às", "que",
];

fn is_stopword(word: &str, use_pt_br: bool) -> bool {
    let stripped = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    STOPWORDS.contains(&stripped.as_str())
        || (use_pt_br && STOPWORDS_PT_BR.contains(&stripped.as_str()))
}

fn starts_capitalized(word: &str) -> bool {
    word.chars()
        .find(|c| c.is_alphabetic())
        .is_some_and(|c| c.is_uppercase())
}

fn is_title_case_heading(text: &str, use_pt_br: bool) -> bool {
    let non_stop: Vec<&str> = text
        .split_whitespace()
        .filter(|w| !is_stopword(w, use_pt_br))
        .collect();
    if non_stop.is_empty() {
        return false;
    }
    let capitalized = non_stop.iter().filter(|w| starts_capitalized(w)).count();
    capitalized * 100 >= 80 * non_stop.len()
}

// masked inline code manufactures false marker positions
fn marker_run(doc: &ProseDoc, source: &str, re: &LazyLock<Regex>) -> Option<usize> {
    if doc.masked.is_ascii() {
        return None;
    }
    let mut lines = 0usize;
    let mut first = None;
    for &(byte, line_end) in &doc.line_spans {
        let line = &doc.masked[byte..line_end];
        // every marker is beyond ASCII
        let marker = line.trim_start_matches([' ', '\t', '#', '-', '*', '+']);
        if !marker.starts_with(|c: char| !c.is_ascii()) {
            continue;
        }
        let Some(m) = re.find(line) else { continue };
        if doc.in_frontmatter(byte) || !source[byte..].starts_with(m.as_str()) {
            continue;
        }
        lines += 1;
        first.get_or_insert(byte);
    }
    (lines >= 2).then(|| first.unwrap())
}

fn title_case_run(doc: &ProseDoc, use_pt_br: bool) -> Option<(usize, String)> {
    let eligible: Vec<_> = doc
        .headings
        .iter()
        .filter(|h| h.text.split_whitespace().count() >= 3)
        .collect();
    let h = eligible.len();
    let title_cased = eligible
        .iter()
        .filter(|h| is_title_case_heading(&h.text, use_pt_br))
        .count();
    if h < 3 || title_cased * 100 < 75 * h {
        return None;
    }
    let mut lowercase_pairs = SENTENCE_CASE_GUARD_RE.find_iter(&doc.masked);
    if !lowercase_pairs.any(|m| !doc.in_heading(m.start()) && !doc.in_frontmatter(m.start())) {
        return None;
    }
    let first = eligible
        .iter()
        .find(|h| is_title_case_heading(&h.text, use_pt_br))?;
    let message = format!("title-case headings ({title_cased} of {h} headings)");
    Some((first.byte_start, message))
}

fn without_comments(text: &str) -> String {
    let mut kept = String::new();
    let mut at = 0;
    for comment in html_comments(text) {
        kept.push_str(&text[at..comment.start]);
        at = comment.end;
    }
    kept + &text[at..]
}

fn thin_sections(doc: &ProseDoc, source: &str, use_pt_br: bool) -> Option<(usize, usize)> {
    if doc.paragraphs.is_some() {
        return None;
    }
    let first_h1 = doc.headings.iter().position(|hd| hd.level == 1);
    let mut thin_count = 0usize;
    let mut first_thin_byte = None;
    for (i, h) in doc.headings.iter().enumerate() {
        if Some(i) == first_h1 {
            continue;
        }
        if doc
            .headings
            .get(i + 1)
            .is_some_and(|next| next.level > h.level)
        {
            continue;
        }
        if is_reference_heading(&h.text, use_pt_br) {
            continue;
        }
        let body_start = (h.byte_end + 1).min(doc.masked.len());
        let body_end = doc
            .headings
            .get(i + 1)
            .map_or(doc.masked.len(), |next| next.byte_start)
            .max(body_start);
        let raw_body = &source[body_start..body_end];
        if raw_body.contains("```")
            || raw_body.contains("~~~")
            || (raw_body.contains("--") && TABLE_SEPARATOR_RE.is_match(raw_body))
        {
            continue;
        }
        let body = without_comments(&doc.masked[body_start..body_end]);
        let words = body.split_whitespace().take(25).count();
        if words < 25 && SENTENCE_END_RE.find_iter(&body).nth(1).is_none() {
            thin_count += 1;
            first_thin_byte.get_or_insert(h.byte_start);
        }
    }
    (thin_count >= 2).then(|| (first_thin_byte.unwrap(), thin_count))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    let use_pt_br = ctx.natlangs.contains(&NatLang::PtBr);

    for (re, message) in [
        (&EMOJI_MARKER_RE, "emoji used as heading / list marker"),
        (
            &SYMBOL_MARKER_RE,
            "technical symbol used as heading / list marker",
        ),
    ] {
        if let Some(byte) = marker_run(doc, ctx.source, re) {
            let (line, col) = doc.line_col(byte);
            out.push(Diagnostic::at(rule, ctx, line, col, message.to_string()));
        }
    }

    if let Some((byte, message)) = title_case_run(doc, use_pt_br) {
        let (line, col) = doc.line_col(byte);
        out.push(Diagnostic::at(rule, ctx, line, col, message));
    }

    if let Some((byte, thin_count)) = thin_sections(doc, ctx.source, use_pt_br) {
        let (line, col) = doc.line_col(byte);
        out.push(Diagnostic::at(
            rule,
            ctx,
            line,
            col,
            format!(
                "{thin_count} headings guard sections too thin to need them (under ~25 words each)"
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{lint, lint_natlangs};

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        lint(&RULE, Lang::Md, src)
    }

    fn diagnostics_for_html(src: &str) -> Vec<Diagnostic> {
        lint(&RULE, Lang::Html, src)
    }

    fn diagnostics_for_natlangs(src: &str, natlangs: &[NatLang]) -> Vec<Diagnostic> {
        lint_natlangs(&RULE, Lang::Md, src, natlangs)
    }

    #[test]
    fn marker_runs_equal_a_whole_text_search() {
        let lines = [
            "# \u{2192} a",
            "- \u{2713} b",
            "\u{2605} c",
            "   \u{25CF}\t d",
            "    \u{25CF} e",
            "x \u{2192} f",
            "\u{2192}",
            "",
            "`\u{2192}` g",
            "\u{E9} h",
            "* \u{1F680}",
            "\u{26A0} i",
            "plain",
        ];
        for step in 1..lines.len() {
            let picked = (0..9).map(|i| lines[i * step % lines.len()]);
            let src = picked.collect::<Vec<_>>().join("\n");
            let doc = ProseDoc::parse(&src);
            for (re, class) in [(&EMOJI_MARKER_RE, EMOJI), (&SYMBOL_MARKER_RE, SYMBOL)] {
                let whole = Regex::new(&format!("(?m){}", marker_re(class).as_str())).unwrap();
                let hits = whole.find_iter(&doc.masked);
                let hits: Vec<_> = hits
                    .filter(|m| src[m.range()] == doc.masked[m.range()])
                    .map(|m| m.start())
                    .collect();
                let run = (hits.len() >= 2).then(|| hits[0]);
                assert_eq!(marker_run(&doc, &src, re), run, "{src:?}");
            }
        }
    }

    #[test]
    fn html_feature_cards_are_not_thin_sections() {
        let cards = "<h2>Features</h2>\n<h3>Search</h3>\n<p>Finds any note.</p>\n<h3>History</h3>\n<p>Keeps every version.</p>\n<h3>Comments</h3>\n<p>Reply by email.</p>\n";
        assert!(diagnostics_for_html(cards).is_empty());
    }

    #[test]
    fn html_title_case_headings_still_count() {
        let src = "<h2>Write Notes Your Team Finds</h2>\n<h2>Search Every Past Decision</h2>\n<h2>Invite The Whole Company</h2>\n<p>plain lowercase words sit here.</p>\n";
        let diags = diagnostics_for_html(src);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("title-case"));
    }

    #[test]
    fn flags_emoji_marker_lines() {
        let src = "- \u{1F680} Ship it fast.\n- \u{1F4CC} Pin the release notes.\n- Plain bullet without any emoji here.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP021");
    }

    #[test]
    fn blanked_inline_code_does_not_manufacture_a_marker() {
        let src = "- `feat` \u{2192} **Features**\n- `fix` \u{2192} **Bug Fixes**\n- `docs` \u{2192} **Documentation**\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_symbol_markers_separately_from_emoji() {
        let src = "\u{2192} Report the file path.\n\u{2192} Then delete the scratch file.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP021");
        assert_eq!(
            diags[0].message,
            "technical symbol used as heading / list marker"
        );
    }

    #[test]
    fn one_emoji_plus_one_symbol_does_not_reach_either_threshold() {
        let src = "- \u{1F680} Ship it fast.\n\u{2192} Then report the path.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_text_default_emoji_missed_by_the_property_class() {
        let src = "- \u{26A0} Check the quota first.\n- \u{2714} Then confirm the rollout.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].message, "emoji used as heading / list marker");
    }

    #[test]
    fn mid_sentence_arrows_and_excluded_symbols_are_not_markers() {
        for src in [
            "The pipeline maps input \u{2192} output.\nIt then maps output \u{2192} report.\nFinally report \u{2192} archive.\n",
            // U+00BB is quotation punctuation.
            "\u{00BB} First quoted line.\n\u{00BB} Second quoted line.\n\u{00BB} Third quoted line.\n",
            "\u{250C} root\n\u{251C} child\n\u{2514} leaf\n",
        ] {
            assert!(
                diagnostics_for(src)
                    .iter()
                    .all(|d| !d.message.contains("marker")),
                "flagged as a marker: {src:?}"
            );
        }
    }

    #[test]
    fn flags_title_case_headings_with_sentence_case_guard() {
        let src = "# Getting Started With Setup\n\nThis is a normal sentence written in plain lowercase words.\n\n## Configuring Your Local Environment\n\nThis section walks through the environment variables read on startup. Override them locally when testing changes.\n\n## Reviewing The Final Report Now\n\nThis section explains where the report is generated. Reviewers check it before it ships to stakeholders.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP021");
    }

    #[test]
    fn empty_heading_does_not_glue_to_next_lines_emoji() {
        let src = "##\n\u{1F680}Ship it now.\n\n- \u{1F4CC} Pin the release notes.\n- Plain bullet without any emoji here.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_checkmark_and_arrow_markers() {
        let src = "\u{2713} Done with setup.\n\u{2192} Next steps follow below.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP021");
    }

    #[test]
    fn clean_single_title_cased_heading_and_single_emoji_bullet() {
        let src = "# Getting started with the linter\n\nThis document walks through everyday setup steps in plain sentence case.\n\n## Configuring Your Workspace Rules\n\n## Running the checks locally\n\n- Run the command from the project root.\n- \u{2728} A single decorative bullet marker.\n- Review the output for warnings.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_thin_stacked_sections() {
        let src = "# Guide\n\n## Overview\n\nThis section gives real explanatory detail about the guide so that it is clearly not a thin section by either word count or sentence count in this particular paragraph today.\n\n## Setup\n\nDone.\n\n## Usage\n\nRun it.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP021");
        assert!(diags[0].message.contains("thin"));
    }

    #[test]
    fn clean_single_thin_section_below_floor() {
        let src = "# Guide\n\n## Overview\n\nThis section gives real explanatory detail about the guide so that it is clearly not a thin section by either word count or sentence count in this particular paragraph today.\n\n## Setup\n\nDone.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_nested_and_reference_heading_thin_bodies_excluded() {
        let src = "# Guide\n\n## Configuration\n\n### Basic Setup\n\nThis subsection has plenty of real detail about configuration options so that it is clearly not a thin section under any reasonable word or sentence count here today.\n\n## Appendix\n\nSee the reference table listed above for details.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_code_and_table_bodies_excluded() {
        let src = "# Guide\n\n## Example\n\n```\nfoo()\n```\n\n## Data\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_pt_br_title_case_headings_with_pt_br_stopwords() {
        let src = "# Vis\u{e3}o Geral sobre o Sistema\n\nThis is a normal sentence written in plain lowercase words.\n\n## Configura\u{e7}\u{e3}o de Ambiente para Desenvolvimento\n\nThis section walks through the environment variables read on startup. Override them locally when testing changes.\n\n## Testando Funcionalidades sem Erros\n\nThis section explains where the report is generated. Reviewers check it before it ships to stakeholders.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP021");
        assert!(diags[0].message.contains("title-case"));
    }

    #[test]
    fn natlangs_gate_silences_pt_br_stopwords_under_en_only() {
        let src = "# Vis\u{e3}o Geral sobre o Sistema\n\nThis is a normal sentence written in plain lowercase words.\n\n## Configura\u{e7}\u{e3}o de Ambiente para Desenvolvimento\n\nThis section walks through the environment variables read on startup. Override them locally when testing changes.\n\n## Testando Funcionalidades sem Erros\n\nThis section explains where the report is generated. Reviewers check it before it ships to stakeholders.\n";
        assert!(diagnostics_for_natlangs(src, &[NatLang::En]).is_empty());
    }

    #[test]
    fn clean_pt_br_reference_heading_thin_body_excluded() {
        let src = "# Guide\n\n## Setup\n\nDone.\n\n## Refer\u{ea}ncias\n\nVer a lista completa no reposit\u{f3}rio.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn natlangs_gate_silences_pt_br_reference_heading_exemption_under_en_only() {
        let src = "# Guide\n\n## Setup\n\nDone.\n\n## Refer\u{ea}ncias\n\nVer a lista completa no reposit\u{f3}rio.\n";
        let diags = diagnostics_for_natlangs(src, &[NatLang::En]);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP021");
    }

    #[test]
    fn comment_words_do_not_fill_a_thin_section() {
        let note = format!("<!-- {} -->", "word ".repeat(30));
        let thin = format!("## One\n\n{note}\n\n## Two\n\n{note}\n\nShort.\n");
        assert_eq!(diagnostics_for(&thin).len(), 1);
        let tail = "word ".repeat(30);
        let full = format!("## One\n\n<!-- a --> {tail}\n\n## Two\n\n<!-- a --> {tail}\n");
        assert!(diagnostics_for(&full).is_empty());
    }
}
