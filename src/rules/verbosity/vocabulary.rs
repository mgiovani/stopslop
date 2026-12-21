use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::ProseDoc;
use crate::prose_words::{VOCAB_TIER1, VOCAB_TIER2};
use crate::registry::RuleDef;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

/// For each language, count the share of documents containing each word form by year
/// in comparable genres. Following Kobak et al., project the pre-LLM trend two years
/// forward (3 × the last share minus 2 × the previous share). Rank observed usage by
/// both ratio and gap over that baseline. Exclude topic terms and spans owned elsewhere.
/// Check declines across inflections and other corpora before retiring a word family.
/// For pt-BR, select style words on development essays and maximize generated coverage
/// at zero human hits. Reserve later exam years for one evaluation of the frozen gates.
pub static RULE: RuleDef = RuleDef {
    code: "SLOP016",
    name: "Overused-vocabulary density",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

static VOCAB_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:abrangendo|abrangente|abordagem|assegurando|complexas|complexo|compreensão|cruciais|cuidadosa|desempenha|detalhada|distintas|eficazes|enfatiza|enfatizando|especialmente|essenciais|frequentemente|fundamentada|garantindo|implicações|incluindo|integrada|maximizar|oferecendo|positivamente|profunda|profundidade|refletindo|significativos|sugerindo|utilizando|valiosas)(?-u:\b)").unwrap()
});

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    // Mixed prose can qualify twice. Report only the earliest independently qualifying panel.
    if let Some(hit) = ctx
        .natlangs
        .iter()
        .filter_map(|&lang| finding(rule, ctx, doc, lang))
        .min_by_key(|d| (d.line, d.col))
    {
        out.push(hit);
    }
}

fn finding(
    rule: &'static RuleDef,
    ctx: &LintContext,
    doc: &ProseDoc,
    lang: NatLang,
) -> Option<Diagnostic> {
    let panels: &[(&Regex, usize)] = match lang {
        NatLang::En => &[(&VOCAB_TIER1, 2), (&VOCAB_TIER2, 1)],
        NatLang::PtBr if doc.words < 150 => return None,
        NatLang::PtBr => &[(&VOCAB_PT_BR, 1)],
    };
    let mut lemmas: HashMap<String, (usize, usize)> = HashMap::new();
    let mut weighted = 0;
    for &(panel, weight) in panels {
        for m in panel.find_iter(&doc.masked) {
            let byte = m.start();
            if doc.in_frontmatter(byte) || doc.in_heading(byte) || doc.in_url(byte) {
                continue;
            }
            weighted += weight;
            lemmas
                .entry(m.as_str().to_lowercase())
                .or_insert((0, byte))
                .0 += 1;
        }
    }
    let distinct = lemmas.len();
    let density = (weighted * 1000).checked_div(doc.words).unwrap_or(0);
    let flagged = match lang {
        NatLang::En if doc.words < 250 => weighted >= 6 && distinct >= 4,
        NatLang::En => density >= 12 && distinct >= 6,
        NatLang::PtBr => density >= 7 && distinct >= 3,
    };
    if !flagged {
        return None;
    }

    let first_byte = lemmas.values().map(|&(_, b)| b).min().unwrap();
    let mut ranked: Vec<(&str, usize, usize)> = lemmas
        .iter()
        .map(|(lemma, &(count, byte))| (lemma.as_str(), count, byte))
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
    let top = ranked
        .into_iter()
        .take(5)
        .map(|(lemma, _, _)| lemma)
        .collect::<Vec<_>>()
        .join(", ");

    let (line, col) = doc.line_col(first_byte);
    let message = format!("overused-vocabulary density high (top markers: {top})");
    let fix = match lang {
        NatLang::En => replacement_fix(lemmas.keys()),
        NatLang::PtBr => None,
    };
    Some(match fix {
        Some(fix) => Diagnostic::at_fix(rule, ctx, line, col, message, fix),
        None => Diagnostic::at(rule, ctx, line, col, message),
    })
}

/// A clean, unambiguous 1:1 replacement for a matched vocab lemma, keyed by prefix/exact match on
/// the lowercased matched text (so any inflected form -- "delves"/"delved"/"delving" -- maps to
/// the same replacement). Not every flagged term has one: this only covers the subset of both
/// panels with a genuinely obvious plain-English substitute; anything else returns `None` and is
/// simply left out of the fix string.
fn lemma_replacement(lemma: &str) -> Option<&'static str> {
    if lemma.starts_with("leverag") || lemma.starts_with("utiliz") || lemma.starts_with("harness") {
        Some("use")
    } else if lemma.starts_with("delv") {
        Some("examine")
    } else if lemma == "myriad" || lemma == "plethora" {
        Some("many")
    } else if lemma.starts_with("facilitat") {
        Some("ease")
    } else if lemma.starts_with("showcas") {
        Some("show")
    } else if lemma.starts_with("elucidat") {
        Some("explain")
    } else if lemma.starts_with("underscor") {
        Some("emphasize")
    } else if lemma.starts_with("garner") {
        Some("gain")
    } else if lemma.starts_with("foster") {
        Some("encourage")
    } else if lemma.starts_with("streamlin") {
        Some("simplify")
    } else if lemma.starts_with("unveil") {
        Some("reveal")
    } else {
        None
    }
}

/// Builds the fix string from whichever matched lemmas (in this document) have a clean 1:1
/// replacement, grouping lemmas that share the same replacement together (e.g. "leverage"/
/// "utilize" both -> "use"). Returns `None` when no matched lemma has a known replacement, per
/// `Diagnostic`'s convention of leaving density findings unfixed when there's no substitutable
/// span. Output is sorted for determinism (HashMap/HashSet iteration order isn't stable).
fn replacement_fix<'a>(matched_lemmas: impl Iterator<Item = &'a String>) -> Option<String> {
    let mut groups: HashMap<&'static str, Vec<&str>> = HashMap::new();
    for lemma in matched_lemmas {
        if let Some(replacement) = lemma_replacement(lemma) {
            groups.entry(replacement).or_default().push(lemma.as_str());
        }
    }
    if groups.is_empty() {
        return None;
    }
    let mut parts: Vec<String> = groups
        .into_iter()
        .map(|(replacement, mut lemmas)| {
            lemmas.sort_unstable();
            lemmas.dedup();
            let joined = lemmas
                .iter()
                .map(|l| format!("`{l}`"))
                .collect::<Vec<_>>()
                .join("/");
            format!("{joined} -> `{replacement}`")
        })
        .collect();
    parts.sort();
    Some(parts.join(", "))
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
    fn flags_dense_short_doc() {
        // words < 250: weighted >= 6 && distinct >= 4. 4 distinct tier-1 hits (weight 2 each) =
        // weighted 8, distinct 4 -> fires.
        let src = "The team delved into the archive, unveiling a tapestry of intricate detail that underscored a truly meticulous process.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP016");
        assert!(diags[0].message.contains("top markers"));
        // "delved" -> `examine` and "underscored" -> `emphasize` both have known replacements;
        // "unveiling"/"tapestry"/"intricate"/"meticulous" don't, and are simply left out.
        let fix = diags[0].fix.as_deref().unwrap();
        assert!(fix.contains("`delved` -> `examine`"));
        assert!(fix.contains("`underscored` -> `emphasize`"));
    }

    #[test]
    fn fix_groups_shared_replacements_and_is_none_without_a_known_mapping() {
        assert_eq!(
            replacement_fix(["leverage".to_string(), "utilize".to_string()].iter()).as_deref(),
            Some("`leverage`/`utilize` -> `use`")
        );
        assert_eq!(
            replacement_fix(["myriad".to_string(), "plethora".to_string()].iter()).as_deref(),
            Some("`myriad`/`plethora` -> `many`")
        );
        assert!(replacement_fix(["quintessential".to_string()].iter()).is_none());
    }

    #[test]
    fn clean_below_floor_two_tier2_hits() {
        let src = "A robust error handling layer paired with a comprehensive test suite keeps this service stable in production.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn boundary_words_500_density_exactly_12_fires() {
        // words >= 250 branch: 6 distinct tier-2 markers (weighted=6, distinct=6) over exactly
        // 500 words gives density = 6*1000/500 = 12, right at the threshold.
        let markers = "robust crucial vital pertinent pivotal adept";
        let filler = "filler ".repeat(500 - markers.split_whitespace().count());
        let src = format!("{markers} {filler}\n");
        let diags = diagnostics_for(&src);
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn boundary_words_501_density_truncates_below_threshold_stays_clean() {
        // Same 6 distinct markers, but one extra filler word: integer-truncating density is
        // 6000/501 = 11 (< 12), so this must NOT fire.
        let markers = "robust crucial vital pertinent pivotal adept";
        let filler = "filler ".repeat(501 - markers.split_whitespace().count());
        let src = format!("{markers} {filler}\n");
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn pt_br_requires_length_breadth_and_density() {
        let markers = "Compreensão profunda abrangente";
        let short = format!("{markers} {}", "texto ".repeat(146));
        assert!(diagnostics_for(&short).is_empty());
        assert_eq!(diagnostics_for(&format!("{short}fim")).len(), 1);
        assert!(diagnostics_for(&"compreensão profunda ".repeat(100)).is_empty());
        let limit = format!("{markers} {}", "texto ".repeat(425));
        assert_eq!(diagnostics_for(&limit).len(), 1);
        assert!(diagnostics_for(&format!("{limit}fim")).is_empty());
    }

    #[test]
    fn panels_qualify_independently_and_report_once() {
        let pt = format!("Compreensão profunda abrangente {}", "texto ".repeat(150));
        let en = "Delve intricate meticulous showcase";
        assert!(diagnostics_for_natlangs(&pt, &[NatLang::En]).is_empty());
        assert!(diagnostics_for_natlangs(en, &[NatLang::PtBr]).is_empty());
        let mixed = format!(
            "Compreensão profunda delve intricate meticulous {}",
            "texto ".repeat(150)
        );
        assert!(diagnostics_for(&mixed).is_empty());
        let hits = diagnostics_for(&format!("{pt}\n{en}"));
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 1);
        assert!(hits[0].fix.is_none());
        assert!(!hits[0].message.contains("delve"));
    }

    #[test]
    fn pt_br_ignores_masked_words_and_partial_matches() {
        let src = format!("# Abrangente\nCompreensão profunda `abrangente` https://rust-lang.org/abrangente abrangentes {}", "texto ".repeat(150));
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn skips_headings() {
        let src = "# Delve into the Meticulous Tapestry of Testaments\n\nBody text with nothing special going on here at all.\n";
        assert!(diagnostics_for(src).is_empty());
    }
}
