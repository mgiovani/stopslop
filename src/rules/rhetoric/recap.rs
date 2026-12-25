use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::{
    is_blank, is_comment_line, is_heading_line, is_horizontal_rule, is_ref_def_line, Panel,
    ProseDoc,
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
// in bytes, with room to spare
const LONGEST_OPENER: usize = 64;

pub(crate) static RECAP_OPENER: Panel = Panel::new(&[
    r"(?i)^(in conclusion|ultimately|overall|in summary|to sum up|to summarize|all in all|the bottom line is|at the end of the day|in closing)(?-u:\b)",
]);

// comma keeps no fim do dia unmatched
pub(crate) static RECAP_OPENER_PT_BR: Panel = Panel::new(&[
    r"(?i)^(?:em (?:conclus[ãa]o|suma|resumo|s[íi]ntese)(?-u:\b)|resumindo(?-u:\b)|concluindo(?-u:\b)|para (?:concluir|resumir|finalizar)(?-u:\b)|no (?:fim|final) das contas(?-u:\b)|por fim(?-u:\b)|enfim(?-u:\b)|afinal de contas(?-u:\b)|de modo geral(?-u:\b)|em [úu]ltima an[áa]lise(?-u:\b)|no fim,)",
]);

static KICKER_OPENER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(and|because|that'?s)(?-u:\b)").unwrap());
static KICKER_OPENER_PT_BR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(e|porque|[ée] isso|[ée] por isso)(?-u:\b)").unwrap());
pub(crate) static KICKER_PHRASE: Panel = Panel::new(&[
    r"(?i)changes everything|the real question|that'?s the whole game|welcome to the future",
]);
pub(crate) static KICKER_PHRASE_PT_BR: Panel = Panel::new(&[
    r"(?i)muda tudo|a verdadeira (?:quest[ãa]o|pergunta)|bem-vindo ao futuro|esse [ée] o jogo|[ée] s[óo] isso|simples assim",
]);
pub(crate) static BINARY_CONTRAST: Panel = Panel::new(&[
    r"(?i)(?-u:\b)(?:isn'?t|is not|doesn'?t|does not|won'?t|will not|wasn'?t|weren'?t|can'?t|cannot|never)(?-u:\b)[^.!?\n]*[.!?]\s+(?:it'?s|it is|this is|that'?s|that is|they'?re|they are)(?-u:\b)[^.!?\n]*[.!?]$",
]);
// literal e-acute: a class matches conjunction E
pub(crate) static BINARY_CONTRAST_PT_BR: Panel = Panel::new(&[
    r"(?i)(?-u:\b)(?:n[ãa]o|nunca|jamais|nem)(?-u:\b)[^.!?\n]*[.!?]\s+(?:é|ele|ela|eles|elas|isso|isto|esse|essa|este|esta|agora|j[áa]) [^.!?\n]*[.!?]$",
]);

pub(crate) static POSITIVE_CONCLUSION_PHRASE: Panel = Panel::new(&[
    r"(?i)the future looks bright|exciting times (?:lie ahead|are ahead)|a step in the right direction|the possibilities are endless|only time will tell|one thing is clear|the sky'?s the limit|watch this space",
]);
pub(crate) static POSITIVE_CONCLUSION_PHRASE_PT_BR: Panel = Panel::new(&[
    r"(?i)o futuro [ée] promissor|o c[ée]u [ée] o limite|s[óo] o tempo dir[áa]|uma coisa [ée] certa|as possibilidades s[ãa]o infinitas|um passo na dire[çc][ãa]o certa|fique (?:ligado|de olho|atento)|vem coisa boa por a[íi]|o melhor ainda est[áa] por vir",
]);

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
    last_line_block(doc)
}

fn last_line_block(doc: &ProseDoc) -> Option<Block> {
    let masked = &doc.masked;
    let spans = &doc.line_spans;
    let blank_at = |i: usize| is_blank(&masked[spans[i].0..spans[i].1]);
    let mut idx = spans.len();
    loop {
        while idx > 0 && blank_at(idx - 1) {
            idx -= 1;
        }
        if idx == 0 {
            return None;
        }
        let end = idx;
        let mut start = idx;
        while start > 0 && !blank_at(start - 1) {
            start -= 1;
        }
        if !is_non_prose(doc, &spans[start..end]) {
            if let Some(block) = join_prose(masked, &spans[start..end]) {
                return Some(block);
            }
        }
        idx = start;
    }
}

fn is_non_prose(doc: &ProseDoc, spans: &[(usize, usize)]) -> bool {
    let lines: Vec<&str> = spans.iter().map(|&(s, e)| &doc.masked[s..e]).collect();
    let all_hr = lines.len() == 1 && is_horizontal_rule(lines[0]);
    let all_heading = lines.len() == 1 && is_heading_line(lines[0]);
    let all_ref_def = lines.iter().all(|l| is_ref_def_line(l));
    let all_comment = lines.iter().any(|l| !is_blank(l))
        && lines.iter().all(|l| is_blank(l) || is_comment_line(l));
    let all_frontmatter = spans.iter().all(|&(s, _)| doc.in_frontmatter(s));
    all_hr || all_heading || all_ref_def || all_comment || all_frontmatter
}

fn join_prose(masked: &str, spans: &[(usize, usize)]) -> Option<Block> {
    let mut text = String::new();
    let mut first_byte = None;
    for &(start, end) in spans {
        let line = &masked[start..end];
        if is_blank(line) || is_comment_line(line) {
            continue;
        }
        if first_byte.is_none() {
            let offset = line.len() - line.trim_start().len();
            first_byte = Some(start + offset);
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line.trim());
    }
    first_byte.map(|first_byte| Block { text, first_byte })
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    let Some(block) = final_prose_block(doc) else {
        return;
    };
    if block.text.is_empty() {
        return;
    }

    let en = ctx.natlangs.contains(&NatLang::En);
    let pt = ctx.natlangs.contains(&NatLang::PtBr);
    let Some((message, fix)) = verdict(&block.text, en, pt) else {
        return;
    };
    let (line, col) = doc.line_col(block.first_byte);
    out.push(match fix {
        Some(fix) => Diagnostic::at_fix(rule, ctx, line, col, message, fix),
        None => Diagnostic::at(rule, ctx, line, col, message),
    });
}

// first hit wins: opener, kicker, positive note
fn verdict(block: &str, en: bool, pt: bool) -> Option<(String, Option<&'static str>)> {
    let words = block.split_whitespace().count();
    if let Some(opener) = recap_opener(block, words, en, pt) {
        let message = format!(
            "summary-recap ending (\"{opener}\"); let the content stand without restating it"
        );
        return Some((message, None));
    }
    if words > KICKER_WORD_CAP {
        return None;
    }
    if is_kicker(block.trim(), en, pt) {
        let message = "fake-profound kicker ending; cut the mic-drop line";
        return Some((message.to_string(), None));
    }
    let positive = (en && POSITIVE_CONCLUSION_PHRASE.is_match(block))
        || (pt && POSITIVE_CONCLUSION_PHRASE_PT_BR.is_match(block));
    positive.then(|| {
        let message = "vague, generic positive-note ending; say the concrete outcome instead";
        (message.to_string(), Some("end on the last concrete fact"))
    })
}

fn recap_opener(block: &str, words: usize, en: bool, pt: bool) -> Option<&str> {
    let text = block.trim_start_matches(['*', '_']);
    let head = &text[..text.floor_char_boundary(LONGEST_OPENER)];
    let english = en.then(|| RECAP_OPENER.find(head)).flatten();
    // the comma separates "Overall," from "Overall costs"
    let any_length = english.is_some_and(|m| {
        text[m.end()..]
            .trim_start_matches(['*', '_'])
            .starts_with(',')
    });
    english
        .or_else(|| pt.then(|| RECAP_OPENER_PT_BR.find(head)).flatten())
        .filter(|_| any_length || words <= RECAP_WORD_CAP)
        .map(|m| m.as_str())
}

fn is_kicker(trimmed: &str, en: bool, pt: bool) -> bool {
    // these openers name no telling word
    let opens = |letters: &[char], re: &Regex| trimmed.starts_with(letters) && re.is_match(trimmed);
    (en && (opens(&['a', 'A', 'b', 'B', 't', 'T'], &KICKER_OPENER)
        || KICKER_PHRASE.is_match(trimmed)
        || BINARY_CONTRAST.is_match(trimmed)))
        || (pt
            && (opens(&['e', 'E', 'p', 'P', 'é', 'É'], &KICKER_OPENER_PT_BR)
                || KICKER_PHRASE_PT_BR.is_match(trimmed)
                || BINARY_CONTRAST_PT_BR.is_match(trimmed)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::testing::{lint, lint_natlangs};

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        lint(&RULE, Lang::Md, src)
    }

    fn diagnostics_for_natlangs(src: &str, natlangs: &[NatLang]) -> Vec<Diagnostic> {
        lint_natlangs(&RULE, Lang::Md, src, natlangs)
    }

    fn diagnostics_for_html(src: &str) -> Vec<Diagnostic> {
        lint(&RULE, Lang::Html, src)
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

    #[test]
    fn frontmatter_alone_is_not_an_ending() {
        let src = "---\ntitle: That's the whole game.\n---\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn each_kicker_opener_fires_alone() {
        for line in [
            "And that is why it matters.",
            "because speed wins.",
            "That's why it matters.",
            "E assim seguimos.",
            "Porque importa.",
            "É isso.",
            "é por isso.",
        ] {
            assert!(is_kicker(line, true, true), "{line}");
        }
        assert!(!is_kicker("Speed wins.", true, true));
    }
}
