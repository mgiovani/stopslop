use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::{
    is_blank, is_horizontal_rule, ProseDoc, COMMENT_LINE, HEADING_LINE, REF_DEF_LINE,
};
use crate::registry::RuleDef;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP029",
    name: "Summary-recap ending / fake-profound kicker",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

const RECAP_WORD_CAP: usize = 20;
const KICKER_WORD_CAP: usize = 12;

static RECAP_OPENER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(in conclusion|ultimately|overall|in summary|to sum up|to summarize|all in all|the bottom line is|at the end of the day|in closing)(?-u:\b)",
    )
    .unwrap()
});

// comma keeps no fim do dia unmatched
static RECAP_OPENER_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:em (?:conclus[ãa]o|suma|resumo|s[íi]ntese)(?-u:\b)|resumindo(?-u:\b)|concluindo(?-u:\b)|para (?:concluir|resumir|finalizar)(?-u:\b)|no (?:fim|final) das contas(?-u:\b)|por fim(?-u:\b)|enfim(?-u:\b)|afinal de contas(?-u:\b)|de modo geral(?-u:\b)|em [úu]ltima an[áa]lise(?-u:\b)|no fim,)",
    )
    .unwrap()
});

static KICKER_OPENER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(and|because|that'?s)(?-u:\b)").unwrap());
static KICKER_OPENER_PT_BR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(e|porque|[ée] isso|[ée] por isso)(?-u:\b)").unwrap());
static KICKER_PHRASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)changes everything|the real question|that'?s the whole game|welcome to the future",
    )
    .unwrap()
});
static KICKER_PHRASE_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)muda tudo|a verdadeira (?:quest[ãa]o|pergunta)|bem-vindo ao futuro|esse [ée] o jogo|[ée] s[óo] isso|simples assim",
    )
    .unwrap()
});
static BINARY_CONTRAST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)(?:isn'?t|is not|doesn'?t|does not|won'?t|will not|wasn'?t|weren'?t|can'?t|cannot|never)(?-u:\b)[^.!?\n]*[.!?]\s+(?:it'?s|it is|this is|that'?s|that is|they'?re|they are)(?-u:\b)[^.!?\n]*[.!?]$",
    )
    .unwrap()
});
// literal e-acute: a class matches conjunction E
static BINARY_CONTRAST_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)(?:n[ãa]o|nunca|jamais|nem)(?-u:\b)[^.!?\n]*[.!?]\s+(?:é|ele|ela|eles|elas|isso|isto|esse|essa|este|esta|agora|j[áa]) [^.!?\n]*[.!?]$",
    )
    .unwrap()
});

static POSITIVE_CONCLUSION_PHRASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)the future looks bright|exciting times (?:lie ahead|are ahead)|a step in the right direction|the possibilities are endless|only time will tell|one thing is clear|the sky'?s the limit|watch this space",
    )
    .unwrap()
});
static POSITIVE_CONCLUSION_PHRASE_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)o futuro [ée] promissor|o c[ée]u [ée] o limite|s[óo] o tempo dir[áa]|uma coisa [ée] certa|as possibilidades s[ãa]o infinitas|um passo na dire[çc][ãa]o certa|fique (?:ligado|de olho|atento)|vem coisa boa por a[íi]|o melhor ainda est[áa] por vir",
    )
    .unwrap()
});

struct Block {
    text: String,
    first_byte: usize,
}

fn final_prose_block(doc: &ProseDoc) -> Option<Block> {
    if doc.paragraphs.is_some() {
        return doc
            .paragraph_blocks()
            .iter()
            .rev()
            .find(|b| !doc.in_footer(b.first_byte))
            .map(|b| Block {
                text: b.text.clone(),
                first_byte: b.first_byte,
            });
    }
    let masked = &doc.masked;
    let spans = &doc.line_spans;
    let mut idx = spans.len();
    loop {
        while idx > 0 && is_blank(&masked[spans[idx - 1].0..spans[idx - 1].1]) {
            idx -= 1;
        }
        if idx == 0 {
            return None;
        }
        let end = idx;
        let mut start = idx;
        while start > 0 && !is_blank(&masked[spans[start - 1].0..spans[start - 1].1]) {
            start -= 1;
        }
        let lines: Vec<&str> = (start..end)
            .map(|i| &masked[spans[i].0..spans[i].1])
            .collect();
        let all_hr = lines.len() == 1 && is_horizontal_rule(lines[0]);
        let all_heading = lines.len() == 1 && HEADING_LINE.is_match(lines[0]);
        let all_ref_def = lines.iter().all(|l| REF_DEF_LINE.is_match(l));
        let all_comment = lines.iter().any(|l| !is_blank(l))
            && lines
                .iter()
                .all(|l| is_blank(l) || COMMENT_LINE.is_match(l));
        let all_frontmatter = lines
            .iter()
            .enumerate()
            .all(|(i, _)| doc.in_frontmatter(spans[start + i].0));
        if all_hr || all_heading || all_ref_def || all_comment || all_frontmatter {
            idx = start;
            continue;
        }

        let mut text = String::new();
        let mut first_byte = None;
        for (i, line) in lines.iter().enumerate() {
            if is_blank(line) || COMMENT_LINE.is_match(line) {
                continue;
            }
            if first_byte.is_none() {
                let offset = line.len() - line.trim_start().len();
                first_byte = Some(spans[start + i].0 + offset);
            }
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(line.trim());
        }
        let Some(first_byte) = first_byte else {
            idx = start;
            continue;
        };
        return Some(Block { text, first_byte });
    }
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    let Some(block) = final_prose_block(doc) else {
        return;
    };
    if block.text.is_empty() {
        return;
    }

    let words = block.text.split_whitespace().count();
    let en = ctx.natlangs.contains(&NatLang::En);
    let pt = ctx.natlangs.contains(&NatLang::PtBr);

    let text = block.text.trim_start_matches(['*', '_']);
    let english = en.then(|| RECAP_OPENER.find(text)).flatten();
    // the comma separates "Overall," from "Overall costs"
    let any_length = english.is_some_and(|m| {
        text[m.end()..]
            .trim_start_matches(['*', '_'])
            .starts_with(',')
    });
    let opener = english.or_else(|| pt.then(|| RECAP_OPENER_PT_BR.find(text)).flatten());
    if let Some(m) = opener {
        if any_length || words <= RECAP_WORD_CAP {
            let (line, col) = doc.line_col(block.first_byte);
            out.push(Diagnostic::at(
                rule,
                ctx,
                line,
                col,
                format!(
                    "summary-recap ending (\"{}\"); let the content stand without restating it",
                    m.as_str()
                ),
            ));
            return;
        }
    }

    let trimmed = block.text.trim();
    let kicker_hit = words <= KICKER_WORD_CAP
        && ((en
            && (KICKER_OPENER.is_match(trimmed)
                || KICKER_PHRASE.is_match(trimmed)
                || BINARY_CONTRAST.is_match(trimmed)))
            || (pt
                && (KICKER_OPENER_PT_BR.is_match(trimmed)
                    || KICKER_PHRASE_PT_BR.is_match(trimmed)
                    || BINARY_CONTRAST_PT_BR.is_match(trimmed))));
    if kicker_hit {
        let (line, col) = doc.line_col(block.first_byte);
        out.push(Diagnostic::at(
            rule,
            ctx,
            line,
            col,
            "fake-profound kicker ending; cut the mic-drop line",
        ));
        return;
    }

    let positive_hit = words <= KICKER_WORD_CAP
        && ((en && POSITIVE_CONCLUSION_PHRASE.is_match(&block.text))
            || (pt && POSITIVE_CONCLUSION_PHRASE_PT_BR.is_match(&block.text)));
    if positive_hit {
        let (line, col) = doc.line_col(block.first_byte);
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            "vague, generic positive-note ending; say the concrete outcome instead",
            "end on the last concrete fact",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        diagnostics_in(
            ProseDoc::parse(src),
            src,
            Lang::Md,
            crate::lang::ALL_NATLANGS,
        )
    }

    fn diagnostics_for_natlangs(src: &str, natlangs: &[NatLang]) -> Vec<Diagnostic> {
        diagnostics_in(ProseDoc::parse(src), src, Lang::Md, natlangs)
    }

    fn diagnostics_for_html(src: &str) -> Vec<Diagnostic> {
        diagnostics_in(
            ProseDoc::parse_html(src),
            src,
            Lang::Html,
            crate::lang::ALL_NATLANGS,
        )
    }

    fn diagnostics_in<'a>(
        doc: ProseDoc<'a>,
        src: &'a str,
        lang: Lang,
        natlangs: &[NatLang],
    ) -> Vec<Diagnostic> {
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
            natlangs,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    #[test]
    fn html_last_paragraph_is_the_ending() {
        let recap = "Ultimately, this update saves the team real time every day.";
        let diags = diagnostics_for_html(&format!("<p>Intro text.</p>\n<p>{recap}</p>\n</body>\n"));
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 2);
        assert!(diagnostics_for_html(&format!("<p>{recap}</p>\n<p>Later text.</p>\n")).is_empty());
    }

    #[test]
    fn html_footer_is_not_the_ending() {
        let recap = "Ultimately, this update saves the team real time every day.";
        let src = format!(
            "<article><p>Intro text.</p>\n<p>{recap}</p></article>\n<footer><p>All rights reserved.</p></footer>\n"
        );
        let diags = diagnostics_for_html(&src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 2);
    }

    #[test]
    fn flags_short_recap_opener() {
        let diags =
            diagnostics_for("Ultimately, this update saves the team real time every day.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
    }

    #[test]
    fn flags_long_recap_opener_with_a_comma() {
        let long = "Overall, the migration met its latency and reliability goals, and the tooling built along the way should make the next infrastructure change easier to test and roll out safely.";
        assert_eq!(diagnostics_for(&format!("{long}\n")).len(), 1);
        assert_eq!(diagnostics_for_html(&format!("<p>{long}</p>\n")).len(), 1);
    }

    #[test]
    fn flags_an_opener_in_bold_or_italics() {
        let rest = "the migration met its goals, and the tooling built along the way should make the next infrastructure change easier to test and roll out safely.";
        for opener in ["**Overall,**", "**In conclusion**,", "_Overall,_"] {
            let src = format!("{opener} {rest}\n");
            assert_eq!(diagnostics_for(&src).len(), 1, "{opener}");
        }
    }

    #[test]
    fn clean_long_opener_without_a_comma_not_flagged() {
        let src = "Overall costs of the migration stayed under the estimate, and the tooling built along the way should make the next infrastructure change easier to test and roll out safely.\n";
        assert!(diagnostics_for(src).is_empty());
        assert!(diagnostics_for_html(&format!("<p>{src}</p>\n")).is_empty());
    }

    #[test]
    fn clean_long_factual_conclusion_not_flagged() {
        let src = "In conclusion the migration met its latency and reliability goals, and the tooling built along the way should make the next infrastructure change easier to test and roll out safely.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_recap_phrase_outside_final_block_is_ignored() {
        let src = "Overall, the rollout went fine this week.\n\nThe team also fixed a minor dashboard bug unrelated to the rollout itself.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_binary_contrast_kicker() {
        let diags = diagnostics_for("The future isn't coming. It's already here.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
    }

    #[test]
    fn flags_thats_opener_kicker() {
        let diags = diagnostics_for("That's the whole game.\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn flags_listed_kicker_phrase() {
        let diags = diagnostics_for("This changes everything.\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn clean_short_factual_final_line_not_a_kicker() {
        let src = "The service ships as version 2.4 starting next Tuesday.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn skips_trailing_comment_and_horizontal_rule_to_find_final_block() {
        let src = "Some ordinary opening paragraph goes here to start the document.\n\nThat's the whole game.\n\n---\n\n<!-- a trailing note -->\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
    }

    #[test]
    fn skips_trailing_link_reference_block() {
        let src = "In conclusion, ship it now.\n\n[ref]: https://rust-lang.org\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn flags_vague_positive_conclusion() {
        let diags = diagnostics_for("The future looks bright for the whole team.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("end on the last concrete fact")
        );
    }

    #[test]
    fn flags_each_vague_positive_conclusion_phrase() {
        let cases = [
            "Exciting times lie ahead for the platform team.\n",
            "This rollout was a step in the right direction.\n",
            "From here, the possibilities are endless.\n",
            "Only time will tell how this plays out.\n",
            "One thing is clear: the team shipped on time.\n",
            "For this project, the sky's the limit.\n",
            "Watch this space for what comes next.\n",
        ];
        for src in cases {
            let diags = diagnostics_for(src);
            assert_eq!(diags.len(), 1, "expected exactly one finding for: {src}");
            assert_eq!(diags[0].code, "SLOP029");
        }
    }

    #[test]
    fn clean_positive_conclusion_phrase_outside_final_block_is_ignored() {
        let src = "The future looks bright for the whole team this quarter.\n\nThe team also fixed a minor dashboard bug unrelated to that.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_long_paragraph_mentioning_watch_this_space_mid_content() {
        let src = "Watch this space is a phrase the team explicitly banned from release notes after an old announcement used it without ever following up with a real update for the next six months.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_short_recap_opener_pt_br() {
        let diags = diagnostics_for("Resumindo, essa mudança economiza tempo todo dia.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
    }

    #[test]
    fn clean_long_recap_opener_pt_br_not_flagged() {
        let src = "Resumindo, essa mudança reduziu o tempo de implantação em várias equipes ao longo do último trimestre, simplificou o processo de revisão de código e ainda deixou a documentação interna mais fácil de manter no dia a dia.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_binary_contrast_kicker_pt_br() {
        let diags = diagnostics_for("O futuro não está chegando. Ele já chegou.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
    }

    #[test]
    fn clean_negation_followed_by_unrelated_e_sentence_pt_br() {
        let diags = diagnostics_for("Não é bug. E foi corrigido rapidamente.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_kicker_opener_pt_br() {
        let diags = diagnostics_for("Porque isso muda tudo.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
    }

    #[test]
    fn flags_kicker_phrase_pt_br_alone() {
        let diags = diagnostics_for("O resultado final? Simples assim.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
    }

    #[test]
    fn natlang_gate_silences_the_other_languages_panel() {
        let pt_positive = "Resumindo, essa mudança economiza tempo todo dia.\n";
        assert!(diagnostics_for_natlangs(pt_positive, &[NatLang::En]).is_empty());

        let en_positive = "Ultimately, this update saves the team real time every day.\n";
        assert!(diagnostics_for_natlangs(en_positive, &[NatLang::PtBr]).is_empty());
    }

    #[test]
    fn flags_positive_conclusion_pt_br() {
        let diags = diagnostics_for("Uma coisa é certa: vem coisa boa por aí.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP029");
    }

    #[test]
    fn clean_long_factual_conclusion_pt_br_not_flagged() {
        let src = "Em conclusão, a migração atingiu as metas de latência e confiabilidade definidas no início do projeto, e as ferramentas construídas ao longo do caminho devem facilitar a próxima mudança de infraestrutura tanto para testar quanto para implantar com segurança.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn skips_heading_only_final_block_pt_br() {
        let src =
            "Alguma introdução comum antes do fechamento do documento por aqui.\n\n## Resumindo\n";
        assert!(diagnostics_for(src).is_empty());
    }
}
