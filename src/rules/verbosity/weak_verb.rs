use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::ProseDoc;
use crate::registry::RuleDef;
use crate::rules::rhetoric::fragmentation::earliest_qualifying;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP028",
    name: "Weak verb phrase / vague quantifier",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

static WEAK_VERB_PHRASE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:made|make) a decision(?-u:\b)|(?-u:\b)has the ability to(?-u:\b)|(?-u:\b)have the ability to(?-u:\b)|(?-u:\b)has the capability to(?-u:\b)|(?-u:\b)is able to(?-u:\b)|(?-u:\b)are able to(?-u:\b)|(?-u:\b)provides support for(?-u:\b)|(?-u:\b)conducted an analysis(?-u:\b)|(?-u:\b)performed an evaluation(?-u:\b)|(?-u:\b)gives consideration to(?-u:\b)|(?-u:\b)give consideration to(?-u:\b)|(?-u:\b)take into consideration(?-u:\b)|(?-u:\b)make an assessment(?-u:\b)|(?-u:\b)in a timely manner(?-u:\b)|(?-u:\b)on a regular basis(?-u:\b)|(?-u:\b)at this point in time(?-u:\b)|(?-u:\b)due to the fact that(?-u:\b)|(?-u:\b)for the purpose of(?-u:\b)")
        .unwrap()
});

static VAGUE_QUANTIFIER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:significantly|substantially|dramatically|vastly|greatly|considerably|markedly) (?:improves?|improved|increases?|reduces?|faster|better|more|higher|lower)(?-u:\b)|(?-u:\b)(?:improves?|improved|increases?|reduces?|faster|better|more|higher|lower) (?:significantly|substantially|dramatically|vastly|greatly|considerably|markedly)(?-u:\b)|(?-u:\b)a wide range of(?-u:\b)|(?-u:\b)a variety of(?-u:\b)|(?-u:\b)numerous(?-u:\b)|(?-u:\b)countless(?-u:\b)")
        .unwrap()
});

static WEAK_VERB_PHRASE_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:t[êe]m? a capacidade de|efetu(?:ar|ou|am) uma avalia[çc][ãa]o|faz(?:er|em)? uma avalia[çc][ãa]o|em tempo h[áa]bil|de forma regular)(?-u:\b)")
        .unwrap()
});

static VAGUE_QUANTIFIER_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:melhor|maior|menor|mais r[áa]pid[oa]|reduz|aumenta|melhora)(?:m|s)? (?:significativamente|substancialmente|drasticamente|consideravelmente|amplamente|notavelmente)(?-u:\b)")
        .unwrap()
});

fn weak_verb_phrase_fix(phrase: &str) -> Option<&'static str> {
    if phrase.contains("decision") {
        Some("decided")
    } else if phrase.contains("ability")
        || phrase.contains("capability")
        || phrase == "is able to"
        || phrase == "are able to"
    {
        Some("can")
    } else if phrase == "due to the fact that" {
        Some("because")
    } else if phrase == "for the purpose of" {
        Some("for")
    } else if phrase == "at this point in time" {
        Some("now")
    } else if phrase == "in a timely manner" {
        Some("give the actual deadline")
    } else if phrase == "on a regular basis" {
        Some("say how often")
    } else if phrase.contains("consideration") {
        Some("consider")
    } else if phrase == "conducted an analysis" {
        Some("analyzed")
    } else if phrase == "performed an evaluation" {
        Some("evaluated")
    } else if phrase == "make an assessment" {
        Some("assess")
    } else if phrase == "provides support for" {
        Some("supports")
    } else {
        None
    }
}

fn weak_verb_phrase_fix_pt_br(phrase: &str) -> Option<&'static str> {
    if phrase.contains("capacidade de") {
        Some("pode")
    } else if phrase.contains("avaliação") {
        Some("avaliar")
    } else if phrase == "em tempo hábil" {
        Some("dê o prazo real")
    } else if phrase == "de forma regular" {
        Some("diga a frequência")
    } else {
        None
    }
}

// memoized: long lines otherwise rescan quadratically
fn line_digit_check<'d>(doc: &'d ProseDoc<'_>) -> impl FnMut(usize) -> bool + 'd {
    let mut memo: Option<((usize, usize), bool)> = None;
    move |byte| {
        let span = doc.line_span(byte);
        match memo {
            Some((s, has_digit)) if s == span => has_digit,
            _ => {
                let has_digit = doc.masked[span.0..span.1]
                    .bytes()
                    .any(|b| b.is_ascii_digit());
                memo = Some((span, has_digit));
                has_digit
            }
        }
    }
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    let mut total = 0usize;
    let mut first_byte: Option<usize> = None;
    let mut first_phrase: Option<String> = None;
    let mut per_phrase: HashMap<String, (usize, usize)> = HashMap::new();

    let en = ctx.natlangs.contains(&NatLang::En);
    let pt_br = ctx.natlangs.contains(&NatLang::PtBr);

    if en {
        count_phrases(
            doc,
            &WEAK_VERB_PHRASE_RE,
            &mut total,
            &mut first_byte,
            &mut first_phrase,
            &mut per_phrase,
        );
    }
    if pt_br {
        count_phrases(
            doc,
            &WEAK_VERB_PHRASE_PT_BR,
            &mut total,
            &mut first_byte,
            &mut first_phrase,
            &mut per_phrase,
        );
    }
    let mut line_has_digit = line_digit_check(doc);
    if en {
        count_quantifiers(
            doc,
            &VAGUE_QUANTIFIER_RE,
            &mut line_has_digit,
            &mut total,
            &mut first_byte,
            &mut first_phrase,
            &mut per_phrase,
        );
    }
    if pt_br {
        count_quantifiers(
            doc,
            &VAGUE_QUANTIFIER_PT_BR,
            &mut line_has_digit,
            &mut total,
            &mut first_byte,
            &mut first_phrase,
            &mut per_phrase,
        );
    }

    let threshold = (3 * doc.words).div_ceil(1000).max(3);
    let repeated_phrase = earliest_qualifying(&per_phrase, 2);
    if total >= threshold || repeated_phrase.is_some() {
        let (line, col) = doc.line_col(first_byte.unwrap());
        let message = if total >= threshold {
            format!(
                "high density of weak-verb/vague-quantifier phrases ({total} occurrences vs threshold {threshold})"
            )
        } else {
            let phrase = repeated_phrase.unwrap();
            format!(
                "weak-verb/vague-quantifier phrase repeated: \"{phrase}\" appears multiple times"
            )
        };
        let anchor_phrase: &str =
            repeated_phrase.unwrap_or_else(|| first_phrase.as_deref().unwrap());
        let fix = weak_verb_phrase_fix(anchor_phrase)
            .or_else(|| weak_verb_phrase_fix_pt_br(anchor_phrase))
            .unwrap_or("give the measured number");
        out.push(Diagnostic::at_fix(rule, ctx, line, col, message, fix));
    }
}

// min byte: separate passes arrive out of order
fn track_first(
    byte: usize,
    phrase: &str,
    first_byte: &mut Option<usize>,
    first_phrase: &mut Option<String>,
) {
    if first_byte.is_none_or(|b| byte < b) {
        *first_byte = Some(byte);
        *first_phrase = Some(phrase.to_string());
    }
}

fn count_phrases(
    doc: &ProseDoc,
    re: &Regex,
    total: &mut usize,
    first_byte: &mut Option<usize>,
    first_phrase: &mut Option<String>,
    per_phrase: &mut HashMap<String, (usize, usize)>,
) {
    for m in re.find_iter(&doc.masked) {
        let byte = m.start();
        if doc.in_frontmatter(byte) || doc.in_url(byte) {
            continue;
        }
        *total += 1;
        let phrase = m.as_str().to_lowercase();
        track_first(byte, &phrase, first_byte, first_phrase);
        let entry = per_phrase.entry(phrase).or_insert((0, byte));
        entry.0 += 1;
        entry.1 = entry.1.min(byte);
    }
}

fn count_quantifiers(
    doc: &ProseDoc,
    re: &Regex,
    line_has_digit: &mut impl FnMut(usize) -> bool,
    total: &mut usize,
    first_byte: &mut Option<usize>,
    first_phrase: &mut Option<String>,
    per_phrase: &mut HashMap<String, (usize, usize)>,
) {
    for m in re.find_iter(&doc.masked) {
        let byte = m.start();
        if doc.in_frontmatter(byte) || doc.in_url(byte) || line_has_digit(byte) {
            continue;
        }
        *total += 1;
        let phrase = m.as_str().to_lowercase();
        track_first(byte, &phrase, first_byte, first_phrase);
        let entry = per_phrase.entry(phrase).or_insert((0, byte));
        entry.0 += 1;
        entry.1 = entry.1.min(byte);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        diagnostics_for_natlangs(src, crate::lang::ALL_NATLANGS)
    }

    fn diagnostics_for_natlangs(src: &str, natlangs: &[NatLang]) -> Vec<Diagnostic> {
        let doc = ProseDoc::parse(src);
        let ctx = LintContext {
            display_path: "test.md".to_string(),
            source: src,
            index: None,
            lang: Lang::Md,
            comments: &doc.comments,
            strings: &[],
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: Some(&doc),
            image: None,
            style: None,
            natlangs,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    #[test]
    fn flags_three_distinct_weak_verb_phrases() {
        let src = "The team made a decision on Monday.\n\nWe have the ability to roll back at any time.\n\nThis change was done for the purpose of reducing latency.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP028");
        assert_eq!(diags[0].fix.as_deref(), Some("decided"));
    }

    #[test]
    fn flags_three_distinct_vague_quantifiers() {
        let src = "The update significantly improves throughput.\n\nA wide range of teams adopted the change.\n\nNumerous engineers reviewed the design.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP028");
        assert_eq!(diags[0].fix.as_deref(), Some("give the measured number"));
    }

    #[test]
    fn flags_repeated_single_phrase() {
        let src = "We take into consideration every request. Later, we take into consideration the edge cases too.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("repeated"));
        assert_eq!(diags[0].fix.as_deref(), Some("consider"));
    }

    #[test]
    fn per_phrase_fix_hints_match_the_lookup_table() {
        let cases: &[(&str, &str)] = &[
            ("has the ability to", "can"),
            ("has the capability to", "can"),
            ("is able to", "can"),
            ("are able to", "can"),
            ("due to the fact that", "because"),
            ("for the purpose of", "for"),
            ("at this point in time", "now"),
            ("in a timely manner", "give the actual deadline"),
            ("on a regular basis", "say how often"),
            ("gives consideration to", "consider"),
            ("conducted an analysis", "analyzed"),
            ("performed an evaluation", "evaluated"),
            ("make an assessment", "assess"),
            ("provides support for", "supports"),
        ];
        for (phrase, fix) in cases {
            let src = format!("The team {phrase} once. Later, the team {phrase} again.\n");
            let diags = diagnostics_for(&src);
            assert_eq!(diags.len(), 1, "expected exactly one finding for: {phrase}");
            assert_eq!(
                diags[0].fix.as_deref(),
                Some(*fix),
                "wrong fix for phrase: {phrase}"
            );
        }
    }

    #[test]
    fn clean_two_weak_verb_hits_below_floor() {
        let src =
            "We have the ability to roll back at any time. Ship the fix in a timely manner.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_vague_quantifier_suppressed_by_digit_on_line() {
        let src = "The change significantly improves throughput, from 400 to 900 requests per second.\n\nA wide range of 12 teams adopted the change.\n\nNumerous 3 engineers reviewed the design.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_quantifier_not_adjacent_to_change_verb() {
        let src = "Caching reduces database load significantly, according to the benchmark.\n\nCaching reduces database load significantly, and it also cuts memory pressure.\n\nCaching reduces database load significantly, per the dashboard.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_each_pt_br_weak_verb_phrase_alternative() {
        let phrases = [
            "tem a capacidade de",
            "efetuar uma avaliação",
            "fazer uma avaliação",
            "em tempo hábil",
            "de forma regular",
        ];
        for phrase in phrases {
            assert!(WEAK_VERB_PHRASE_PT_BR.is_match(phrase), "{phrase}");
        }
    }

    #[test]
    fn flags_each_pt_br_vague_quantifier_alternative() {
        let phrases = [
            "melhor significativamente",
            "maior significativamente",
            "menor significativamente",
            "mais rápido significativamente",
            "reduz significativamente",
            "aumenta significativamente",
            "melhora significativamente",
        ];
        for phrase in phrases {
            assert!(VAGUE_QUANTIFIER_PT_BR.is_match(phrase), "{phrase}");
        }
    }

    #[test]
    fn pt_br_fix_hints_match_the_lookup_table() {
        let cases: &[(&str, &str)] = &[
            ("tem a capacidade de", "pode"),
            ("efetuar uma avaliação", "avaliar"),
            ("fazer uma avaliação", "avaliar"),
            ("em tempo hábil", "dê o prazo real"),
            ("de forma regular", "diga a frequência"),
        ];
        for (phrase, fix) in cases {
            let src = format!("O time {phrase} uma vez. Depois, o time {phrase} de novo.\n");
            let diags = diagnostics_for(&src);
            assert_eq!(diags.len(), 1, "expected exactly one finding for: {phrase}");
            assert_eq!(
                diags[0].fix.as_deref(),
                Some(*fix),
                "wrong fix for phrase: {phrase}"
            );
        }
    }

    #[test]
    fn flags_three_distinct_pt_br_weak_verb_hits_at_threshold() {
        let src = "O sistema tem a capacidade de escalar sob carga.\n\nA equipe vai efetuar uma avaliação completa no próximo sprint.\n\nEntregamos o relatório em tempo hábil.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP028");
        assert!(diags[0].message.contains("vs threshold"));
    }

    #[test]
    fn clean_pt_br_dropped_weak_verb_shapes() {
        let dropped = [
            "uma série de",
            "inúmeros",
            "uma variedade de",
            "oferece suporte a",
            "com o objetivo de",
            "é capaz de",
            "são capazes de",
            "possui a capacidade de",
            "fornece suporte",
            "realizar uma análise",
            "levar em consideração",
            "neste momento",
            "devido ao fato de que",
            "com a finalidade de",
            "no sentido de",
            "dá a possibilidade de",
            "significativamente reduz",
            "uma ampla gama de",
            "uma grande variedade de",
            "incontáveis",
        ];
        for phrase in dropped {
            assert!(!WEAK_VERB_PHRASE_PT_BR.is_match(phrase), "{phrase}");
            assert!(!VAGUE_QUANTIFIER_PT_BR.is_match(phrase), "{phrase}");
        }
    }

    #[test]
    fn natlang_gate_silences_the_other_languages_panel() {
        let pt_positive =
            "Em tempo hábil, o time revisa o código. Depois, em tempo hábil, revisa de novo.\n";
        assert!(diagnostics_for_natlangs(pt_positive, &[NatLang::En]).is_empty());

        let en_positive = "We take into consideration every request. Later, we take into consideration the edge cases too.\n";
        assert!(diagnostics_for_natlangs(en_positive, &[NatLang::PtBr]).is_empty());
    }

    #[test]
    fn repeated_phrase_message_names_the_earliest_occurrence() {
        let filler =
            "The gardener watered the young trees every quiet morning before sunrise. ".repeat(160);
        let src = format!(
            "The team made a decision on Monday. {filler}This change was done for the purpose of reducing latency. {filler}The team made a decision again on Tuesday. This change was done for the purpose of testing it again.\n"
        );
        let diags = diagnostics_for(&src);
        assert_eq!(diags.len(), 1);
        assert!(
            diags[0].message.contains("repeated"),
            "{}",
            diags[0].message
        );
        assert!(
            diags[0].message.contains("\"made a decision\""),
            "message was: {}",
            diags[0].message
        );
    }
}
