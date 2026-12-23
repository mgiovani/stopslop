use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::ProseDoc;
use crate::prose_words::{FILLER_ADVERBS, FILLER_PHRASES};
use crate::registry::RuleDef;
use crate::rules::rhetoric::fragmentation::earliest_qualifying;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP027",
    name: "Empty filler phrase & adverb density",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

// accented e cannot take a leading boundary
static FILLER_PHRASES_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:(?-u:\b)(?:a realidade [ée] que|a verdade [ée] que|no que tange a|de agora em diante|daqui para frente|neste artigo|neste post|vamos mergulhar|vamos dar uma olhada|como mencionado (?:anteriormente|acima)|nem [ée] preciso dizer|para todos os efeitos|o fato [ée] que|por tr[áa]s dos panos|sem sombra de d[úu]vida|vale lembrar que)(?-u:\b)|[ée] desnecess[áa]rio dizer(?-u:\b))")
        .unwrap()
});

// accented copulas cannot take a leading boundary
static FILLER_ADVERBS_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?im)(?:^[ \t>*_#-]*|[.!?]["')\]]?[ \t]+|(?:é|s[ãa]o|est[áa]|est[ãa]o|foi|era|eram|ser)[ \t]+)(inerentemente|indiscutivelmente|inegavelmente|sinceramente)(?-u:\b)"#).unwrap()
});

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    let mut weighted = 0usize;
    let mut first_byte: Option<usize> = None;
    let mut per_phrase: HashMap<String, (usize, usize)> = HashMap::new();

    let en = ctx.natlangs.contains(&NatLang::En);
    let pt_br = ctx.natlangs.contains(&NatLang::PtBr);

    // merge by min: any pass may hit first
    if en {
        count_filler_phrases(
            doc,
            &FILLER_PHRASES,
            &mut weighted,
            &mut first_byte,
            &mut per_phrase,
        );
        count_filler_adverbs(doc, &FILLER_ADVERBS, &mut weighted, &mut first_byte);
    }
    if pt_br {
        count_filler_phrases(
            doc,
            &FILLER_PHRASES_PT_BR,
            &mut weighted,
            &mut first_byte,
            &mut per_phrase,
        );
        count_filler_adverbs(doc, &FILLER_ADVERBS_PT_BR, &mut weighted, &mut first_byte);
    }

    let threshold = (6 * doc.words).div_ceil(1000).max(6);
    let repeated_phrase = earliest_qualifying(&per_phrase, 2);
    if weighted >= threshold || repeated_phrase.is_some() {
        let (line, col) = doc.line_col(first_byte.unwrap());
        let message = if weighted >= threshold {
            format!(
                "high density of empty filler phrases/adverbs ({weighted} weighted occurrences vs threshold {threshold})"
            )
        } else {
            let phrase = repeated_phrase.unwrap();
            format!("filler phrase repeated: \"{phrase}\" appears multiple times")
        };
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            message,
            "delete the filler",
        ));
    }
}

fn count_filler_phrases(
    doc: &ProseDoc,
    re: &Regex,
    weighted: &mut usize,
    first_byte: &mut Option<usize>,
    per_phrase: &mut HashMap<String, (usize, usize)>,
) {
    for m in re.find_iter(&doc.masked) {
        let byte = m.start();
        if doc.in_frontmatter(byte) || doc.in_url(byte) {
            continue;
        }
        *weighted += 2;
        *first_byte = Some(first_byte.map_or(byte, |b| b.min(byte)));
        let entry = per_phrase
            .entry(m.as_str().to_lowercase())
            .or_insert((0, byte));
        entry.0 += 1;
        entry.1 = entry.1.min(byte);
    }
}

fn count_filler_adverbs(
    doc: &ProseDoc,
    re: &Regex,
    weighted: &mut usize,
    first_byte: &mut Option<usize>,
) {
    for caps in re.captures_iter(&doc.masked) {
        let g = caps.get(1).unwrap();
        let byte = g.start();
        if doc.in_frontmatter(byte) || doc.in_url(byte) {
            continue;
        }
        *weighted += 1;
        *first_byte = Some(first_byte.map_or(byte, |b| b.min(byte)));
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
    fn flags_dense_short_doc() {
        let src = "When it comes to caching, defaults matter a lot. In terms of latency, the numbers speak for themselves. Going forward, keep an eye on hit rates.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP027");
        assert!(diags[0].message.contains("vs threshold"));
        assert_eq!(diags[0].fix.as_deref(), Some("delete the filler"));
    }

    #[test]
    fn flags_dense_short_doc_with_second_pass_phrases() {
        let src = "This client works out of the box with no setup. Under the hood, it batches every request. The wrapper gracefully handles a dropped connection cleanly.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP027");
    }

    #[test]
    fn flags_repeated_single_phrase() {
        let src = "In order to ship this, review it first. Later, in order to ship it again, review it twice.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("repeated"));
    }

    #[test]
    fn clean_single_phrase_and_single_adverb_below_floor() {
        let src = "In order to reduce latency we added a cache. Actually, it works.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn excludes_common_adverbs_even_in_filler_positions() {
        for word in ["basically", "essentially", "obviously", "clearly"] {
            assert!(!FILLER_ADVERBS.is_match(&format!("{word}, it works.")));
            assert!(!FILLER_ADVERBS.is_match(&format!("It is {word} safe.")));
        }
    }

    #[test]
    fn clean_mid_sentence_adverb_not_counted() {
        let src = "The simply typed lambda calculus is a foundational model of computation. The simply typed lambda calculus also has a sound type system that rules out a wide class of runtime errors before a program ever executes, which is part of why it remains a popular teaching tool decades after it was first introduced.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_each_pt_br_filler_phrase_alternative() {
        let phrases = [
            "a realidade é que",
            "a verdade é que",
            "no que tange a",
            "de agora em diante",
            "daqui para frente",
            "neste artigo",
            "neste post",
            "vamos mergulhar",
            "vamos dar uma olhada",
            "como mencionado anteriormente",
            "é desnecessário dizer",
            "nem é preciso dizer",
            "para todos os efeitos",
            "o fato é que",
            "por trás dos panos",
            "sem sombra de dúvida",
            "vale lembrar que",
        ];
        for s in phrases {
            assert!(FILLER_PHRASES_PT_BR.is_match(s), "{s}");
        }
    }

    #[test]
    fn flags_each_pt_br_filler_adverb_alternative() {
        let cases = [
            "Inerentemente, o sistema é mais lento em picos de tráfego.",
            "Indiscutivelmente, a mudança ajudou a reduzir o número de erros.",
            "Inegavelmente, o resultado melhorou depois do ajuste.",
            "Sinceramente, não sei se vale a pena manter esse formato.",
        ];
        for s in cases {
            assert!(FILLER_ADVERBS_PT_BR.is_match(s), "{s}");
        }
    }

    #[test]
    fn flags_dense_short_doc_pt_br() {
        let src = "Neste artigo, vamos explorar o assunto com calma. Vamos dar uma olhada nos detalhes técnicos. Inerentemente, o sistema é mais lento em picos de tráfego. Sinceramente, não sei se vale a pena manter esse formato.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP027");
        assert!(diags[0].message.contains("vs threshold"));
    }

    #[test]
    fn clean_pt_br_dropped_filler_shapes() {
        let dropped = [
            "realmente",
            "simplesmente",
            "a fim de",
            "em termos de",
            "basicamente",
            "essencialmente",
            "claramente",
            "obviamente",
            "certamente",
            "definitivamente",
            "verdadeiramente",
            "genuinamente",
            "honestamente",
            "literalmente",
            "inevitavelmente",
            "sem dúvida",
            "quando se trata de",
            "em sua essência",
            "no mundo do",
            "no que diz respeito a",
            "como vimos",
            "é importante lembrar",
            "na era do",
            "fundamentalmente",
        ];
        for phrase in dropped {
            assert!(!FILLER_PHRASES_PT_BR.is_match(phrase), "{phrase}");
            assert!(!FILLER_ADVERBS_PT_BR.is_match(phrase), "{phrase}");
        }
    }

    #[test]
    fn natlang_gate_silences_the_other_languages_panel() {
        let pt_positive =
            "Vale lembrar que o cache expira rápido. Depois, vale lembrar que expira de novo.\n";
        assert!(diagnostics_for_natlangs(pt_positive, &[NatLang::En]).is_empty());

        let en_positive =
            "In order to ship this, review it first. Later, in order to ship it again, review it twice.\n";
        assert!(diagnostics_for_natlangs(en_positive, &[NatLang::PtBr]).is_empty());
    }

    #[test]
    fn repeated_phrase_message_names_the_earliest_occurrence() {
        let filler =
            "The gardener watered the young trees every quiet morning before sunrise. ".repeat(160);
        let src = format!(
            "When it comes to caching, defaults matter a lot. {filler}In order to reduce latency, review it first. {filler}When it comes to caching again, revisit the defaults. In order to reduce latency again, review it twice.\n"
        );
        let diags = diagnostics_for(&src);
        assert_eq!(diags.len(), 1);
        assert!(
            diags[0].message.contains("repeated"),
            "{}",
            diags[0].message
        );
        assert!(
            diags[0].message.contains("\"when it comes to\""),
            "message was: {}",
            diags[0].message
        );
    }
}
