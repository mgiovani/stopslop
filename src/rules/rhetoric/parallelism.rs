use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::hits::is_prose;
use crate::prose::{Panel, ProseDoc};
use crate::prose_words::{CLAUSE_MARKER, NEGATIVE_PARALLELISM, RULE_OF_THREE, TRAILING_PARTICIPLE};
use crate::registry::RuleDef;
use regex::{Match, Regex};
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP017",
    name: "Rhetorical parallelism / false-depth scaffolding density",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

// Unicode word boundary forces the slow engine
pub(crate) static RULE_OF_THREE_PT_BR: Panel = Panel::new(&[
    r"(?-u:\b)(?:\w+\s+){0,3}\w+,\s+(?:\w+\s+){0,3}\w+,\s+(?:e|ou)\s+(?:\w+\s+){0,3}\w+(?-u:\b)",
]);

// punctuation lead rejects mid-sentence human lists
pub(crate) static TRIAD_PT_BR: Panel = Panel::new(&[
    r"(?-u:\b)\p{Ll}{4,}(?:\s\p{Ll}{2,})?,\s+\p{Ll}{4,}(?:\s\p{Ll}{2,})?\s+(?:e|ou)\s+\p{Ll}{4,}(?:\s\p{Ll}{2,})?(?:[.,;:!?)]|\s+(?:que|para|com|em|no|na|de|do|da)(?-u:\b))",
]);

// a leading preposition marks an aside
static APPOSITIVE_LEAD_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(em|na|no|nas|nos|de|da|do|das|dos|para|com|à|ao|às|aos)\s").unwrap()
});

// accented edges defeat ASCII boundaries; use whitespace
static CLAUSE_MARKER_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|\s)(?:é|são|foi|foram|será|está|estão|tem|têm|tinha|pode|podem|deve|devem|vai|vão|ele|ela|eles|elas|nós|você|vocês|eu)(?:\s|$)").unwrap()
});

// bare mas is ordinary clarification; require sim
pub(crate) static NEGATIVE_PARALLELISM_PT_BR: Panel = Panel::new(&[
    r"(?i)((?-u:\b)n[ãa]o (?:s[óo]|apenas|somente) [^.?!\n]{0,80}?(?-u:\b)mas(?-u:\b)(\s+(também|ainda))?|(?-u:\b)n[ãa]o [ée] (um|uma )?[^.?!\n]{0,60}?,\s*mas sim(?-u:\b)(\s+(um|uma))?|(?-u:\b)mais do que(?-u:\b)[^.?!\n]{0,60}?,\s*é )",
]);

// closed list: any -ndo also matches quando
pub(crate) static TRAILING_PARTICIPLE_PT_BR: Panel = Panel::new(&[
    r"(?i),\s+(refor[çc]ando|destacando|mostrando|demonstrando|evidenciando|contribuindo|promovendo)(?-u:\b)[^.!?\n]{3,80}[.!?]",
]);

fn count_shapes(doc: &ProseDoc<'_>, natlangs: &[NatLang]) -> [(usize, Option<usize>); 3] {
    let mut tricolons = (0usize, None);
    let mut negatives = (0usize, None);
    let mut participles = (0usize, None);

    if natlangs.contains(&NatLang::En) {
        tricolons = merge_counts(
            tricolons,
            count_scoped_filtered(
                doc,
                RULE_OF_THREE.find_near(doc, &list_commas(doc, &["and", "or"])),
                |m, r| is_rhetorical_tricolon(m, r, &CLAUSE_MARKER),
            ),
        );
        negatives = merge_counts(negatives, count_scoped(doc, &NEGATIVE_PARALLELISM));
        participles = merge_counts(participles, count_scoped(doc, &TRAILING_PARTICIPLE));
    }
    if natlangs.contains(&NatLang::PtBr) {
        tricolons = merge_counts(
            tricolons,
            count_scoped_filtered(
                doc,
                RULE_OF_THREE_PT_BR.find_near(doc, &list_commas(doc, &["e", "ou"])),
                |m, r| {
                    let middle = m[r.clone()].split(',').nth(1).unwrap_or("");
                    is_rhetorical_tricolon(m, r, &CLAUSE_MARKER_PT_BR)
                        && !APPOSITIVE_LEAD_PT_BR.is_match(middle)
                        && !is_single_letter_item(middle)
                },
            ),
        );
        tricolons = merge_counts(
            tricolons,
            count_scoped_filtered(
                doc,
                TRIAD_PT_BR.find_near(doc, &commas_before(doc, &["e", "ou"], 3)),
                |m, r| led_by_punctuation(m, r.start) && !CLAUSE_MARKER_PT_BR.is_match(&m[r]),
            ),
        );
        negatives = merge_counts(negatives, count_scoped(doc, &NEGATIVE_PARALLELISM_PT_BR));
        participles = merge_counts(participles, count_scoped(doc, &TRAILING_PARTICIPLE_PT_BR));
    }
    [tricolons, negatives, participles]
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };

    let [tricolons, negatives, participles] = count_shapes(doc, ctx.natlangs);
    let scaffolds = merge_counts(negatives, participles);
    let t = tricolons.0 + scaffolds.0;

    let flagged = scaffolds.0 >= 2 || tricolons.0 >= 3;
    if !flagged {
        return;
    }

    let (first_byte, fix) = if scaffolds.0 >= 2 {
        (
            scaffolds.1.unwrap(),
            "cut the participial tail or make it its own sentence",
        )
    } else {
        (
            tricolons.1.unwrap(),
            "three-item lists used as rhetorical scaffolding; drop one or write them out",
        )
    };
    let (line, col) = doc.line_col(first_byte);
    out.push(Diagnostic::at_fix(
        rule,
        ctx,
        line,
        col,
        format!("rhetorical parallelism / false-depth scaffolding density high ({t} occurrences)"),
        fix,
    ));
}

fn count_scoped(doc: &ProseDoc<'_>, panel: &Panel) -> (usize, Option<usize>) {
    count_scoped_filtered(doc, panel.find_in(doc), |_, _| true)
}

fn merge_counts(
    acc: (usize, Option<usize>),
    next: (usize, Option<usize>),
) -> (usize, Option<usize>) {
    (acc.0 + next.0, [acc.1, next.1].into_iter().flatten().min())
}

// ends of commas a conjunction soon follows
fn commas_before(doc: &ProseDoc<'_>, conjunctions: &[&str], words: usize) -> Vec<usize> {
    let commas = doc.masked.match_indices(',').map(|(i, _)| i + 1);
    commas
        .filter(|&end| {
            let mut next = doc.masked[end..].split_whitespace().take(words);
            next.any(|word| conjunctions.contains(&word))
        })
        .collect()
}

// the middle item holds at most four words
fn list_commas(doc: &ProseDoc<'_>, conjunctions: &[&str]) -> Vec<usize> {
    let mut commas = commas_before(doc, conjunctions, 1);
    commas.retain(|&end| {
        let middle = doc.masked[..end].split_whitespace().rev().skip(1);
        middle.take(4).any(|word| word.ends_with(','))
    });
    commas
}

fn count_scoped_filtered(
    doc: &ProseDoc<'_>,
    hits: Vec<Match>,
    keep: impl Fn(&str, std::ops::Range<usize>) -> bool,
) -> (usize, Option<usize>) {
    let mut hits = hits
        .into_iter()
        .filter(|m| is_prose(doc, m.start()) && !doc.in_heading(m.start()))
        .filter(|m| keep(&doc.masked, m.range()))
        .map(|m| m.start());
    let first = hits.next();
    (usize::from(first.is_some()) + hits.count(), first)
}

// list tails look like triads; reject them
fn is_rhetorical_tricolon(
    masked: &str,
    range: std::ops::Range<usize>,
    clause_marker: &Regex,
) -> bool {
    // matches can start mid-token after - or /
    let before = masked[..range.start]
        .trim_end_matches(|c: char| c.is_alphanumeric() || c == '-' || c == '/' || c == '_');
    if before.trim_end().ends_with(',') {
        return false;
    }

    let items: Vec<&str> = masked[range].splitn(3, ',').collect();

    // only the middle item is bounded both sides
    if items
        .get(1)
        .is_some_and(|item| clause_marker.is_match(item))
    {
        return false;
    }

    let capitalized_items = items
        .iter()
        .filter(|item| {
            item.split_whitespace()
                .find(|w| !matches!(*w, "and" | "or" | "e" | "ou"))
                .and_then(|w| w.chars().next())
                .is_some_and(char::is_uppercase)
        })
        .count();
    capitalized_items < 2
}

fn is_single_letter_item(item: &str) -> bool {
    let mut chars = item.trim().chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if c.is_alphabetic())
}

fn led_by_punctuation(masked: &str, start: usize) -> bool {
    let before = masked[..start]
        .trim_end_matches(|c: char| c.is_alphanumeric() || c == '-' || c == '/' || c == '_');
    !before
        .trim_end()
        .ends_with(|c: char| c.is_alphanumeric() || c == ',')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        crate::testing::lint(&RULE, Lang::Md, src)
    }

    fn diagnostics_for_natlangs(src: &str, natlangs: &[NatLang]) -> Vec<Diagnostic> {
        crate::testing::lint_natlangs(&RULE, Lang::Md, src, natlangs)
    }

    #[test]
    fn plain_enumerations_do_not_count_as_tricolons() {
        for src in [
            "We do not tolerate discrimination on the basis of nationality, personal appearance, race, caste, color, religion, or sexual orientation.\nThe policy covers age, body size, visible disability, ethnicity, and level of experience.\nIt also covers education, socio-economic status, gender identity, and expression.\n",
            "It works with Claude Code, Codex, Cursor, OpenCode, Gemini CLI, and other agents.\nIt ships configs for GitHub Actions, GitLab CI, CircleCI, Jenkins, and Buildkite.\nIt reads pyproject.toml, package.json, Cargo.toml, go.mod, and Gemfile.\n",
            "The pipeline defines stages for lint, test, build, security scan, and deploy.\nEach stage reports status, duration, artifacts, cache hits, and exit codes.\nFailures capture logs, environment, git metadata, timing, and the command line.\n",
            "We support GitHub, GitLab, and Bitbucket.\nWe test on Linux, macOS, and Windows.\nWe target Python, Ruby, and Rust.\n",
        ] {
            assert!(
                diagnostics_for(src).is_empty(),
                "plain enumeration flagged: {src:?}"
            );
        }
    }

    #[test]
    fn hyphenated_token_does_not_hide_a_list_tail() {
        let src = "It covers hedging, overused vocabulary, boldface overuse, smart quotes, heading formatting, colon reveals, filler and adverb density, weak-verb phrasing, dramatic fragmentation, and mechanical uniformity.\nIt also covers alpha, beta, gamma, delta, epsilon, zeta-eta phrasing, theta density, and iota.\nAnd it covers one, two, three, four, five, six-seven forms, eight kinds, and nine.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn compound_sentences_are_not_tricolons() {
        let src = "If a file has three accepted findings from one rule, it absorbs exactly three, and a fourth is reported.\nWhen the budget runs out for that rule, we report the surplus, and the count ratchets down.\nOnce the cache is warm for a run, it reuses the parse, and a rescan is skipped.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clause_words_outside_the_middle_item_do_not_reject() {
        let src = "The output should be clear, concise, and correct.\nA resolver can miss workspace dependencies, dynamic imports, and unusual build setups.\nIt must handle fences, placeholder credentials, and package imports.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
    }

    #[test]
    fn flags_three_abstract_tricolons() {
        let src = "The output should be clear, concise, and correct.\n\nThe architecture is scalable, maintainable, and robust.\n\nIt suits solo developers, growing startups, or established enterprises.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
    }

    #[test]
    fn tricolon_run_gets_the_tricolon_hint() {
        let src = "The output should be clear, concise, and correct.\n\nThe architecture is scalable, maintainable, and robust.\n\nIt suits solo developers, growing startups, or established enterprises.\n";
        let diags = diagnostics_for(src);
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("three-item lists used as rhetorical scaffolding; drop one or write them out")
        );
    }

    #[test]
    fn acronyms_and_sentence_initial_capitals_still_count() {
        let src = "The API is clear, concise, and correct.\n\nClear, concise, and correct prose wins.\n\nThe CLI stays small, sharp, and predictable.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
    }

    #[test]
    fn flags_two_strong_subsignals() {
        let src = "The API is not only fast but also simple to use, and it favors clarity, underscoring its focus on developer experience.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("cut the participial tail or make it its own sentence")
        );
    }

    #[test]
    fn flags_two_new_trailing_participle_verbs() {
        let src = "The change reworks the retry path, ensuring every request lands exactly once. It also simplifies the config loader, resulting in a much smaller startup file.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
    }

    #[test]
    fn flags_three_rule_of_three_lists_alone() {
        let src = "The plan is clear, simple, and complete.\n\nThe team is fast, careful, and thorough.\n\nThe result is neat, clean, and correct.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
    }

    #[test]
    fn clean_single_rule_of_three_and_factual_gerund() {
        let src = "The style guide asks for code that is clear, concise, and correct, running on port 8080 by default.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn skips_headings() {
        let src = "# Fast, Simple, and Reliable\n\nBody text with nothing special going on here at all.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_three_pt_br_abstract_tricolons() {
        let src = "O sistema é rápido, simples, e confiável.\n\nA arquitetura é escalável, sustentável, e robusta.\n\nAtende pequenas equipes, startups em crescimento, ou empresas consolidadas.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
    }

    #[test]
    fn flags_three_one_comma_pt_br_triads() {
        let src = "Três eixos: clareza, ritmo e coerência.\n\n- método, cadência e escuta.\n\nO ciclo tem três frentes (planejar, medir e ajustar) em cada rodada.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("three-item lists used as rhetorical scaffolding; drop one or write them out")
        );
    }

    #[test]
    fn one_comma_pt_br_lists_that_are_not_triads_stay_silent() {
        let src = "Maria, João e Pedro chegaram cedo.\n\nMaria, João e Pedro saíram tarde.\n\nMaria, João e Pedro voltaram.\n\nVendem: ferro, cobre, ouro e prata.\n\nVendem: ferro, cobre, ouro e prata.\n\nVendem: ferro, cobre, ouro e prata.\n\nComprei arroz, feijão e carne no mercado.\n\nComprei arroz, feijão e carne no mercado.\n\nComprei arroz, feijão e carne no mercado.\n\nDiz: você decide, planeja e executa.\n\nDiz: você decide, planeja e executa.\n\nDiz: você decide, planeja e executa.\n\nVendem produtos\nnovos, usados e raros.\n\nVendem produtos\nnovos, usados e raros.\n\nVendem produtos\nnovos, usados e raros.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_pt_br_negative_parallelism_plus_gerund_tail() {
        let src = "A API não só é rápida, mas também simples de usar, e isso resulta em uma experiência melhor, destacando seu foco em produtividade.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("cut the participial tail or make it its own sentence")
        );
    }

    #[test]
    fn plain_pt_br_grocery_list_is_silent() {
        let src = "Comprei pão, leite e ovos.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn pt_br_compound_sentence_with_e_in_the_middle_item_is_silent() {
        let src =
            "Quando o índice cresce, ele é reindexado, e a consulta seguinte é mais rápida.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn pt_br_proper_noun_list_is_silent() {
        let src = "Maria, João e Pedro chegaram.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn english_math_list_with_bare_e_is_silent() {
        let src = "Let a, b, e c denote the constants used in this proof.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_pt_br_mais_do_que_negative_parallelism_plus_gerund_tail() {
        let src = "Isso é mais do que uma API, é uma plataforma, e a equipe usa isso todo dia, destacando a flexibilidade para times inteiros ao longo do projeto.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP017");
    }

    #[test]
    fn plain_mais_do_que_followed_by_conjunction_e_is_silent() {
        let src = "Isso é mais do que um recurso simples, e ajuda bastante no dia a dia.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn repeated_appositive_lead_lists_stay_silent() {
        let src = "Praticavam o harpasto, em Roma, e o epísquiro, na Grécia.\n\nCultivavam a oliveira, na Itália, e a vinha, na Espanha.\n\nEstudavam a retórica, na Grécia, e o direito, em Roma.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn bare_mas_without_sim_is_silent() {
        let src = "O cache não é um banco, mas uma camada volátil.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn natlang_gate_silences_the_other_languages_panel() {
        let pt_positive = "O sistema é rápido, simples, e confiável.\n\nA arquitetura é escalável, sustentável, e robusta.\n\nAtende pequenas equipes, startups em crescimento, ou empresas consolidadas.\n";
        assert!(diagnostics_for_natlangs(pt_positive, &[NatLang::En]).is_empty());

        let en_positive = "The output should be clear, concise, and correct.\n\nThe architecture is scalable, maintainable, and robust.\n\nIt suits solo developers, growing startups, or established enterprises.\n";
        assert!(diagnostics_for_natlangs(en_positive, &[NatLang::PtBr]).is_empty());
    }

    #[test]
    fn tricolons_near_commas_equal_a_full_scan() {
        let text = "We ship fast, clean,\nand small builds. Uma casa, dois carros, e tr\u{EA}s \
                    gatos; r\u{E1}pido, simples e barato. x_a, b,  or\u{A0}c, d, and e, or f. \
                    bela, casa nova ou velha, a,b, and c\n\n1, 2,\n\nand 3";
        for text in [text.to_string(), text.repeat(3), text.replace(' ', "\n")] {
            let doc = ProseDoc::parse(&text);
            for (panel, commas) in [
                (&RULE_OF_THREE, list_commas(&doc, &["and", "or"])),
                (&RULE_OF_THREE_PT_BR, list_commas(&doc, &["e", "ou"])),
                (&TRIAD_PT_BR, commas_before(&doc, &["e", "ou"], 3)),
            ] {
                let near = panel.find_near(&doc, &commas);
                let near: Vec<_> = near.iter().map(Match::range).collect();
                let plain: Vec<_> = panel.find_iter(&doc.masked).map(|m| m.range()).collect();
                assert_eq!(near, plain);
                assert!(!plain.is_empty());
            }
        }
    }
}
