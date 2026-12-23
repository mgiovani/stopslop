use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::first_byte_per_line;
use crate::registry::RuleDef;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP023",
    name: "Binary contrast / negative listing",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

// gap spans one line wrap, never paragraphs
static BINARY_CONTRAST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)(?-u:\b)it'?s not(?-u:\b)[^.!?\n]{0,60}[.!][ \t]*\r?\n?[ \t]*it'?s(?-u:\b)|(?-u:\b)(?:this|it|the question) isn'?t(?-u:\b)[^.!?\n]{0,60},\s*it'?s(?-u:\b)|(?-u:\b)it'?s not about(?-u:\b)[^.!?\n]{0,60},\s*it'?s about(?-u:\b)|(?-u:\b)the problem isn'?t(?-u:\b)[^.!?\n]{0,60}[.!][ \t]*\r?\n?[ \t]*the problem is(?-u:\b)"#,
    )
    .unwrap()
});

// no is Portuguese too, so forbid commas
static NEGATIVE_LISTING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?im)(?:^[ \t>*_#-]*|[.!?]["')\]]?[ \t]+)((?:not [^.!?\n]{1,40}[.!]|no [^.!?,\n]{1,25}[.!])[ \t]*\r?\n?[ \t]*(?:not [^.!?\n]{1,40}[.!]|no [^.!?,\n]{1,25}[.!]))"#,
    )
    .unwrap()
});

// folding e-acute elsewhere would match conjunction e
static BINARY_CONTRAST_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?-u:\b)n[ãa]o [ée] sobre(?-u:\b)[^.!?\n]{0,60},\s*é sobre(?-u:\b)",
        r"|(?-u:\b)n[ãa]o [ée] [^.!?\n]{0,60}[.!][ \t]*\r?\n?[ \t]*é [^.!?\n]{0,60}[.!]",
        r"|(?-u:\b)(?:o problema|a quest[ãa]o|o ponto|o segredo) n[ãa]o [ée] [^.!?\n]{0,60}[,.!][ \t]*\r?\n?[ \t]*(?:(?:o problema|a quest[ãa]o|o ponto|o segredo)\s+)?é [^.!?\n]{0,60}[.!]",
        r"|(?-u:\b)n[ãa]o se trata de(?-u:\b)[^.!?\n]{0,60},\s*(?:mas|e) sim de(?-u:\b)",
    ))
    .unwrap()
});

// commas excluded; they pair unrelated sentences
static NEGATIVE_LISTING_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?im)(?:^[ \t>*_#-]*|[.!?]["')\]]?[ \t]+)((?:n[ãa]o|nem|nenhum|nenhuma|sem|zero) [^.!?,\n]{1,40}[.!][ \t]*\r?\n?[ \t]*(?:n[ãa]o|nem|nenhum|nenhuma|sem|zero) [^.!?,\n]{1,40}[.!])"#,
    )
    .unwrap()
});

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };

    let mut bytes: Vec<usize> = Vec::new();
    if ctx.natlangs.contains(&NatLang::En) {
        bytes.extend(BINARY_CONTRAST.find_iter(&doc.masked).map(|m| m.start()));
        bytes.extend(
            NEGATIVE_LISTING
                .captures_iter(&doc.masked)
                .map(|c| c.get(1).unwrap().start()),
        );
    }
    if ctx.natlangs.contains(&NatLang::PtBr) {
        bytes.extend(
            BINARY_CONTRAST_PT_BR
                .find_iter(&doc.masked)
                .map(|m| m.start()),
        );
        bytes.extend(
            NEGATIVE_LISTING_PT_BR
                .captures_iter(&doc.masked)
                .map(|c| c.get(1).unwrap().start()),
        );
    }
    let bytes = bytes
        .into_iter()
        .filter(|&byte| !doc.in_frontmatter(byte) && !doc.in_url(byte));
    let by_line = first_byte_per_line(doc, bytes);
    for &byte in by_line.values() {
        let (line, col) = doc.line_col(byte);
        out.push(Diagnostic::at(
            rule,
            ctx,
            line,
            col,
            "binary contrast / negative listing; rewrite it directly",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::prose::ProseDoc;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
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
            natlangs: crate::lang::ALL_NATLANGS,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    #[test]
    fn flags_cross_sentence_its_not_contrast() {
        let diags =
            diagnostics_for("It's not a caching bug. It's a race in the invalidation path.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn flags_isnt_comma_contrast() {
        let diags =
            diagnostics_for("This isn't a performance tweak, it's a full rewrite of the path.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn flags_the_question_isnt_contrast() {
        let diags = diagnostics_for(
            "The question isn't whether to cache, it's how long to keep an entry.\n",
        );
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn flags_not_about_contrast() {
        let diags = diagnostics_for("It's not about speed, it's about getting the answer right.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn flags_the_problem_isnt_contrast() {
        let diags = diagnostics_for(
            "The problem isn't the query planner. The problem is a missing index.\n",
        );
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn clean_ordinary_two_sentence_paragraph() {
        let diags = diagnostics_for(
            "It's a small utility that wraps the retry logic. It's used by every client.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_negative_listing_run() {
        let diags =
            diagnostics_for("Not a framework. Not a library. A compiler for your test suite.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn clean_single_mid_sentence_negation() {
        let diags = diagnostics_for(
            "That patch benefits every service that talks to the queue, not just the worker pool.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn does_not_duplicate_slop017_not_only_but_also() {
        let diags = diagnostics_for(
            "The new client is not only fast but also simple to integrate with existing code.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_negative_listing_no_fragments() {
        let diags = diagnostics_for("No magic. No config. No lock-in.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn clean_negative_listing_does_not_cross_a_blank_line() {
        let diags = diagnostics_for("Not a framework.\n\nNo config needed here.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn clean_portuguese_no_is_not_english_negation() {
        let diags = diagnostics_for("No começo, tudo funcionava. No fim, nada funcionava.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_pt_br_nao_e_sobre_contrast() {
        let diags =
            diagnostics_for("Não é sobre performance, é sobre confiabilidade no longo prazo.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn flags_pt_br_cross_sentence_contrast() {
        let diags = diagnostics_for("Não é um bug de cache. É uma corrida na invalidação.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn flags_pt_br_o_problema_contrast() {
        let diags =
            diagnostics_for("O problema não é a equipe, o problema é a comunicação entre times.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn flags_pt_br_nao_se_trata_de_contrast() {
        let diags = diagnostics_for("Não se trata de sorte, mas sim de preparação.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn flags_pt_br_nao_se_trata_de_e_sim_de_contrast() {
        let diags = diagnostics_for("Não se trata de sorte, e sim de preparação.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn clean_pt_br_nao_se_trata_de_without_sim() {
        let diags = diagnostics_for(
            "Não se trata de escrever mais código, mas de escrever código melhor.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_pt_br_negative_listing_run() {
        let diags = diagnostics_for("Sem mágica. Sem configuração. Sem lock-in.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn clean_pt_br_negative_listing_fragment_with_comma() {
        let diags = diagnostics_for("Sem isso, nada funciona. Não adie a revisão.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn clean_pt_br_negative_listing_does_not_cross_a_blank_line() {
        let diags = diagnostics_for("Não é a mesma coisa.\n\nSem essa desculpa, por favor.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn clean_pt_br_binary_contrast_does_not_cross_a_blank_line() {
        let diags =
            diagnostics_for("Não é a mesma coisa.\n\nÉ bom lembrar disso sempre que possível.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_pt_br_negative_listing_across_a_single_line_wrap() {
        let diags = diagnostics_for("Sem mágica.\nSem configuração e sem promessas vagas.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn clean_pt_br_does_not_duplicate_slop017_nao_apenas_mas() {
        let diags = diagnostics_for(
            "O time não apenas entregou o recurso, mas também documentou cada etapa.\n",
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn clean_pt_br_plain_negation() {
        let diags = diagnostics_for("Não sei.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_pt_br_cross_sentence_contrast_over_crlf() {
        let diags = diagnostics_for("Não é um bug de cache.\r\nÉ uma corrida na invalidação.\r\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP023");
    }

    #[test]
    fn pt_br_gate_silences_portuguese_panel_when_only_english_selected() {
        let src = "Não é sobre performance, é sobre confiabilidade no longo prazo.\n";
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
            natlangs: &[NatLang::En],
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        assert!(out.is_empty());

        let src_en = "It's not a caching bug. It's a race in the invalidation path.\n";
        let doc_en = ProseDoc::parse(src_en);
        let ctx_en = LintContext {
            display_path: "test.md".to_string(),
            source: src_en,
            index: None,
            lang: Lang::Md,
            comments: &doc_en.comments,
            strings: &[],
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: Some(&doc_en),
            image: None,
            style: None,
            natlangs: &[NatLang::PtBr],
        };
        let mut out_en = Vec::new();
        check(&RULE, &ctx_en, &mut out_en);
        assert!(out_en.is_empty());
    }
}
