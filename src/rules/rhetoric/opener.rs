use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::first_byte_per_line;
use crate::registry::RuleDef;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP022",
    name: "Formulaic opener / rhetorical setup",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

const PREFIX: &str = r#"(?:^[ \t>*_#0-9.)-]*|[.!?]["')\]]?[ \t]+)"#;

static OPENER_PHRASES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?im){PREFIX}(here'?s the thing|here'?s what i mean|let me be clear|i'?ll be honest|let'?s be honest|the uncomfortable truth is|here'?s the deal|make no mistake|let me explain|but here'?s the kicker|this is the part most people skip|what most people get wrong|here'?s what nobody tells you|the part everyone misses|what nobody talks about|most people don'?t realize|here'?s what they don'?t tell you|the part nobody mentions|what if i told you|think about it:|plot twist:|let that sink in|spoiler alert:|here'?s a thought:|let'?s dive into|let'?s explore|let'?s break this down|let'?s break it down|let'?s get started|here'?s what you need to know|now let'?s look at|without further ado|buckle up|in reality|what really matters|the deeper issue|the heart of the matter|real talk|the thing is,)"#
    ))
    .unwrap()
});

// bare imagine and hoje em dia are ordinary
static OPENER_PHRASES_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?im){PREFIX}(a real [ée] que|na real,|a verdade nua e crua|o que ningu[ée]m te conta|o que ningu[ée]m fala|e se eu te dissesse|sem mais delongas|vamos direto ao ponto|vamos mergulhar|vamos explorar|vamos l[áa]:|neste (?:artigo|post|texto),? (?:vamos|vou|iremos)|hoje (?:eu )?vou (?:te )?(?:mostrar|ensinar|contar)|bora (?:l[áa]|entender|come[çc]ar)|voc[êe] j[áa] (?:parou para|se) (?:pensar|perguntou|perguntar)|j[áa] (?:se )?perguntou|imagine (?:que|s[óo]|a seguinte)|n[ãa]o [ée] segredo (?:para ningu[ée]m )?que|todo mundo sabe que|em um mundo (?:onde|em que|cada vez mais)|no mundo (?:de hoje|atual),|hoje em dia,|nos dias de hoje,|vivemos em (?:uma|um)|desde os prim[óo]rdios|preparado\?|pronto\?|vem comigo|segura essa:)"#
    ))
    .unwrap()
});

static QUESTION_ANSWER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?im){PREFIX}((?:[^\W\d_][\w']*[ \t]+){{0,9}}[^\W\d_][\w']*\?)[ \t]+((?:[^\W\d_][\w']*[ \t]+){{0,7}}[^\W\d_][\w']*[.!])"#
    ))
    .unwrap()
});

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };

    let mut bytes: Vec<usize> = Vec::new();
    if ctx.natlangs.contains(&NatLang::En) {
        bytes.extend(
            OPENER_PHRASES
                .captures_iter(&doc.masked)
                .map(|c| c.get(1).unwrap().start()),
        );
    }
    if ctx.natlangs.contains(&NatLang::PtBr) {
        bytes.extend(
            OPENER_PHRASES_PT_BR
                .captures_iter(&doc.masked)
                .map(|c| c.get(1).unwrap().start()),
        );
    }
    bytes.extend(
        QUESTION_ANSWER
            .captures_iter(&doc.masked)
            // minified HTML is one line; same block only
            .filter(|c| !doc.block_initial(c.get(2).unwrap().start()))
            .map(|c| c.get(1).unwrap().start()),
    );
    let bytes = bytes
        .into_iter()
        .filter(|&byte| !doc.in_frontmatter(byte) && !doc.in_url(byte));
    let by_line = first_byte_per_line(doc, bytes);
    for &byte in by_line.values() {
        let (line, col) = doc.line_col(byte);
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            "formulaic opener / rhetorical setup; get to the point instead",
            "delete the opener and start with the fact",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::prose::ProseDoc;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        diagnostics_in(ProseDoc::parse(src), src, Lang::Md)
    }

    fn diagnostics_for_html(src: &str) -> Vec<Diagnostic> {
        diagnostics_in(ProseDoc::parse_html(src), src, Lang::Html)
    }

    #[test]
    fn html_faq_answer_in_the_next_block_is_not_self_answered() {
        let faq = "<div><button><span>Does it work offline?</span></button><div><p>Yes. Every note syncs when you are back online.</p></div></div>\n";
        assert!(diagnostics_for_html(faq).is_empty());
        assert_eq!(
            diagnostics_for_html("<p>Does it work offline? Yes.</p>\n").len(),
            1
        );
    }

    fn diagnostics_in<'a>(doc: ProseDoc<'a>, src: &'a str, lang: Lang) -> Vec<Diagnostic> {
        let ctx = LintContext {
            display_path: "test.md".to_string(),
            source: src,
            index: None,
            lang,
            comments: &doc.comments,
            strings: &[],
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: Some(&doc),
            image: None,
            style: None,
            natlangs: crate::lang::ALL_NATLANGS,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    #[test]
    fn flags_throat_clearing_opener() {
        let diags = diagnostics_for("Here's the thing: the cache never expires on its own.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP022");
    }

    #[test]
    fn clean_ordinary_sentence_about_the_cache() {
        let diags =
            diagnostics_for("The cache has an interesting expiration behavior worth knowing.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_faux_insight_setup() {
        let diags =
            diagnostics_for("This is the part most people skip when reviewing a pull request.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP022");
    }

    #[test]
    fn clean_ordinary_review_sentence() {
        let diags =
            diagnostics_for("Most reviewers check the diff before approving a pull request.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_rhetorical_setup_phrase() {
        let diags = diagnostics_for("Plot twist: the deploy rolled back automatically.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP022");
    }

    #[test]
    fn clean_sentence_mentioning_plot_and_twist_mid_clause() {
        let diags = diagnostics_for(
            "The twist in the plot was that the deploy rolled back automatically.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_self_answered_question() {
        let diags = diagnostics_for("Why does this matter? Because latency drops.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP022");
    }

    #[test]
    fn flags_self_answered_question_with_ascii_opener() {
        let diags = diagnostics_for("O resultado? Zero.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP022");
    }

    #[test]
    fn ignores_answer_clause_that_opens_with_a_digit() {
        assert!(diagnostics_for("The answer? 42.\n").is_empty());
    }

    #[test]
    fn flags_self_answered_question_with_accented_opener() {
        let diags = diagnostics_for("\u{d3}tima pergunta? Nenhuma.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP022");
    }

    #[test]
    fn clean_long_answer_after_question() {
        let diags = diagnostics_for(
            "Why does this matter? The reasoning spans several paragraphs of historical context that this document covers in detail.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn dedupes_to_one_diagnostic_per_line() {
        let diags = diagnostics_for("Make no mistake. Here's the thing: it works.\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn skips_phrase_inside_frontmatter() {
        let src =
            "---\nHere's the thing: draft notes\n---\n\nOrdinary text closes out the document.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn diagnostic_carries_a_fix_hint() {
        let diags = diagnostics_for("Plot twist: the deploy rolled back automatically.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("delete the opener and start with the fact")
        );
    }

    #[test]
    fn flags_signposting_openers() {
        let diags = diagnostics_for(
            "Let's dive into the config file.\n\nLet's explore the retry logic next.\n\nLet's break this down into three steps.\n\nBuckle up, this gets technical fast.\n",
        );
        assert_eq!(diags.len(), 4);
        assert!(diags.iter().all(|d| d.code == "SLOP022"));
    }

    #[test]
    fn clean_ordinary_sentence_with_dive_in_and_take_a_look() {
        let diags = diagnostics_for(
            "Let's dive in and look at the config.\n\nLet's take a look at the retry logic.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_authority_trope_openers() {
        let diags = diagnostics_for(
            "In reality, the fix took an afternoon.\n\nWhat really matters is uptime.\n\nThe deeper issue is a missing index.\n\nThe heart of the matter is latency.\n",
        );
        assert_eq!(diags.len(), 4);
        assert!(diags.iter().all(|d| d.code == "SLOP022"));
    }

    #[test]
    fn clean_sentence_using_at_its_core() {
        let diags = diagnostics_for("At its core, the service is a thin proxy.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn does_not_duplicate_recap_real_question_kicker() {
        let diags = diagnostics_for("The real question is whether caching helps.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_conversational_openers() {
        let diags =
            diagnostics_for("Real talk, the rollout was rough.\n\nThe thing is, it works now.\n");
        assert_eq!(diags.len(), 2);
        assert!(diags.iter().all(|d| d.code == "SLOP022"));
    }

    #[test]
    fn skips_phrase_inside_url() {
        let src = "Read more at https://rust-lang.org/heres-the-thing-guide today.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_pt_br_throat_clearing_openers() {
        let diags = diagnostics_for(
            "A real é que o cache nunca expira sozinho.\n\nNa real, o time já sabia disso.\n\nE se eu te dissesse que o deploy quebrou de novo?\n",
        );
        assert_eq!(diags.len(), 3);
        assert!(diags.iter().all(|d| d.code == "SLOP022"));
    }

    #[test]
    fn flags_pt_br_signposting_openers() {
        let diags = diagnostics_for(
            "Vamos direto ao ponto: o serviço caiu.\n\nVamos explorar a configuração agora.\n\nBora entender o motivo do erro.\n",
        );
        assert_eq!(diags.len(), 3);
        assert!(diags.iter().all(|d| d.code == "SLOP022"));
    }

    #[test]
    fn flags_pt_br_rhetorical_setup_openers() {
        let diags = diagnostics_for(
            "Você já parou para pensar no motivo do erro?\n\nImagine que o serviço caísse agora.\n\nTodo mundo sabe que o cache expira.\n",
        );
        assert_eq!(diags.len(), 3);
        assert!(diags.iter().all(|d| d.code == "SLOP022"));
    }

    #[test]
    fn flags_pt_br_conversational_openers() {
        let diags = diagnostics_for(
            "Segura essa: o build quebrou de novo.\n\nPronto? Vamos começar então.\n",
        );
        assert_eq!(diags.len(), 2);
        assert!(diags.iter().all(|d| d.code == "SLOP022"));
    }

    #[test]
    fn clean_na_realidade_is_not_na_real() {
        let diags = diagnostics_for("Na realidade, o cache expira depois de uma hora.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn clean_bare_imagine_without_que_or_so() {
        let diags = diagnostics_for("Imagine a cena descrita no capítulo anterior.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn clean_mid_sentence_a_real_e_que() {
        let diags = diagnostics_for("O time sabia bem, e a real é que ninguém avisou a tempo.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn clean_hoje_em_dia_without_comma() {
        let diags = diagnostics_for("Hoje em dia o sistema roda sem intervenção manual.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn clean_nos_dias_de_hoje_without_comma() {
        let diags = diagnostics_for("Nos dias de hoje é comum usar observabilidade.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_nos_dias_de_hoje_with_comma() {
        let diags = diagnostics_for("Nos dias de hoje, é comum usar observabilidade.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP022");
    }

    #[test]
    fn pt_br_gate_silences_portuguese_panel_when_only_english_selected() {
        let doc = ProseDoc::parse("Na real, o deploy quebrou de novo.\n");
        let ctx = LintContext {
            display_path: "test.md".to_string(),
            source: "Na real, o deploy quebrou de novo.\n",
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
            natlangs: &[NatLang::En],
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        assert!(out.is_empty());
    }
}
