mod lexicon;

use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::hits::is_prose;
use crate::prose::{count_words, ProseDoc};
use crate::registry::RuleDef;
use std::collections::VecDeque;

use lexicon::{members_in, SETS, SETS_PT_BR};

pub static RULE: RuleDef = RuleDef {
    code: "SLOP034",
    name: "Synonym rotation across a closed concept set",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c.is_alphabetic()
}

// headingless rst needs a window to bound pooling
const WINDOW_WORDS: usize = 200;

#[derive(Clone, Copy)]
struct Hit {
    byte: usize,
    member: usize,
    section: usize,
}

// by set, each in byte order
fn member_hits(doc: &ProseDoc, sets: usize) -> Vec<Vec<Hit>> {
    let mut hits = vec![Vec::new(); sets];
    let headings: Vec<usize> = doc.headings.iter().map(|h| h.byte_start).collect();
    for block in doc.paragraph_blocks() {
        let text = &doc.masked[block.first_byte..block.end_byte];
        for word in text.split(|c| !is_word_char(c)) {
            for (offset, set, member) in members_in(word) {
                let start = block.first_byte + (word.as_ptr() as usize - text.as_ptr() as usize);
                let byte = start + offset;
                if !is_prose(doc, byte) || !stands_alone(&doc.masked, start, start + word.len()) {
                    continue;
                }
                hits[set].push(Hit {
                    byte,
                    member,
                    section: headings.partition_point(|&s| s <= byte),
                });
            }
        }
    }
    hits
}

// a block may open inside a word
fn stands_alone(masked: &str, start: usize, end: usize) -> bool {
    !masked[..start].ends_with(is_word_char) && !masked[end..].starts_with(is_word_char)
}

fn may_rotate(hits: &[Hit], members_in_set: usize) -> bool {
    let mut seen = vec![0; members_in_set];
    hits.iter().for_each(|h| seen[h.member] += 1);
    seen.iter().filter(|&&n| n >= 2).count() >= 2
}

// never index every word: O(words) memory
fn word_positions(hits: &[Hit], masked: &str) -> Vec<usize> {
    let mut positions = Vec::with_capacity(hits.len());
    let mut pos = 0usize;
    let mut prev = hits[0].byte;
    for &Hit { byte, .. } in hits {
        pos += count_words(&masked[prev..byte]);
        positions.push(pos);
        prev = byte;
    }
    positions
}

fn first_rotation(hits: &[Hit], masked: &str, members_in_set: usize) -> Option<Vec<Hit>> {
    let positions = word_positions(hits, masked);
    let mut member_window: Vec<VecDeque<usize>> = vec![VecDeque::new(); members_in_set];
    let mut left = 0usize;
    for (right, hit) in hits.iter().enumerate() {
        member_window[hit.member].push_back(right);
        while positions[right] - positions[left] >= WINDOW_WORDS {
            let leaving = &mut member_window[hits[left].member];
            if leaving.front() == Some(&left) {
                leaving.pop_front();
            }
            left += 1;
        }
        let members: Vec<Hit> = member_window
            .iter()
            .filter(|w| w.len() >= 2)
            .map(|w| hits[w[0]])
            .collect();
        if members.len() >= 2 {
            return Some(members);
        }
    }
    None
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };

    let en = ctx.natlangs.contains(&NatLang::En);
    let pt_br = ctx.natlangs.contains(&NatLang::PtBr);
    let sets = SETS.iter().map(|set| (en, *set));
    let sets = sets.chain(SETS_PT_BR.iter().map(|set| (pt_br, *set)));

    let hits = member_hits(doc, SETS.len() + SETS_PT_BR.len());
    for ((on, set), hits) in sets.zip(hits) {
        if !on {
            continue;
        }
        let mut sections = hits
            .chunk_by(|a, b| a.section == b.section)
            .filter(|hits| may_rotate(hits, set.len()));
        let rotation = sections.find_map(|hits| first_rotation(hits, &doc.masked, set.len()));
        let Some(mut qualifying) = rotation else {
            continue;
        };
        qualifying.sort_by_key(|h| h.byte);
        let first_member = set[qualifying[0].member].name;
        let anchor_byte = qualifying[1].byte;
        let names: Vec<&str> = qualifying.iter().map(|h| set[h.member].name).collect();
        let (line, col) = doc.line_col(anchor_byte);
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            format!(
                "synonym rotation across a closed concept set: {}",
                names.join(", ")
            ),
            format!("pick one term and use it throughout: {first_member}"),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::lexicon::{spellings, Member};
    use super::*;
    use crate::lang::Lang;
    use crate::prose::Block;
    use regex::Regex;

    // one regex per member over the whole text
    fn plain_hits(doc: &ProseDoc) -> Vec<Vec<(usize, usize)>> {
        let letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
        let mut sets = Vec::new();
        for set in SETS.iter().chain(SETS_PT_BR) {
            let mut hits = Vec::new();
            for (member, Member { pattern, .. }) in set.iter().enumerate() {
                let re = Regex::new(&format!(r"(?i)(?-u:\b)(?:{pattern})(?-u:\b)")).unwrap();
                for m in re.find_iter(&doc.masked) {
                    let in_block = |b: &Block| (b.first_byte..b.end_byte).contains(&m.start());
                    let before = doc.masked[..m.start()].chars().next_back();
                    let after = doc.masked[m.end()..].chars().next();
                    if is_prose(doc, m.start())
                        && doc.paragraph_blocks().iter().any(in_block)
                        && !letter(before)
                        && !letter(after)
                    {
                        hits.push((m.start(), member));
                    }
                }
            }
            hits.sort_unstable();
            sets.push(hits);
        }
        sets
    }

    #[test]
    fn hits_equal_one_regex_per_member() {
        let words: Vec<String> = SETS
            .iter()
            .chain(SETS_PT_BR)
            .flat_map(|set| set.iter().flat_map(|m| spellings(m.pattern)))
            .collect();
        let mut text = String::from("---\ntitle: check\n---\n\n# Run it\n\n");
        let glue = [
            " ",
            "\u{2014}",
            "_",
            "1",
            "\u{E9}",
            "'s ",
            ". ",
            "\n",
            "\n\n",
            "\u{201D} ",
            "\n\n- ",
            "-",
            " `x` ",
            " https://run.example/use ",
            "\u{663} ",
            "\u{301} ",
        ];
        for (i, word) in words.iter().cycle().take(words.len() * 5).enumerate() {
            let word = match i % 5 {
                0 => word.to_uppercase(),
                1 => word.replace('s', "\u{17F}").replace('k', "\u{212A}"),
                2 => format!("{word}x"),
                _ => word.clone(),
            };
            text.push_str(&word);
            text.push_str(glue[(i * 7 + i / 16) % glue.len()]);
        }
        let html = format!("<p>{}</p><li>run</li>", text.replace("\n\n", "</p><p>"));
        for doc in [ProseDoc::parse(&text), ProseDoc::parse_html(&html)] {
            let hits = member_hits(&doc, SETS.len() + SETS_PT_BR.len());
            let hits: Vec<Vec<_>> = hits
                .iter()
                .map(|set| set.iter().map(|h| (h.byte, h.member)).collect())
                .collect();
            assert_eq!(hits, plain_hits(&doc));
            assert!(hits.iter().all(|set| set.len() > 4));
        }
    }

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        crate::testing::lint(&RULE, Lang::Md, src)
    }

    fn diagnostics_for_natlangs(src: &str, natlangs: &[NatLang]) -> Vec<Diagnostic> {
        crate::testing::lint_natlangs(&RULE, Lang::Md, src, natlangs)
    }

    #[test]
    fn flags_rotation_between_two_qualifying_members() {
        let src = "Check the response. Check it twice. Now verify the response. Verify it again.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP034");
        assert!(diags[0].message.contains("check"));
        assert!(diags[0].message.contains("verify"));
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("pick one term and use it throughout: check")
        );
    }

    #[test]
    fn list_items_are_not_pooled_together() {
        let catalog = "## Development\n\n- **ci-generate**: Generate a production-ready CI/CD pipeline config\n- **docs-check**: Check documentation against the codebase and report drift\n- **db-migrate**: Create, validate, and manage database migrations across any framework\n- **test-suite**: Generate test suites by analyzing coverage gaps\n";
        assert!(diagnostics_for(catalog).is_empty());

        let changelog = "## Security\n\n- Phase 3: Parallel Vulnerability Scanning\n  - Agent 1: Access Control & Authentication (A01, A07)\n  - Agent 2: Configuration & Insecure Design (A02, A06)\n  - Agent 3: Injection & Data Integrity (A05, A08)\n\nThe config file is read once at startup.\n";
        assert!(diagnostics_for(changelog).is_empty());
    }

    #[test]
    fn sections_are_counted_separately() {
        let src = "## Setup\n\nCheck the response. Check it twice.\n\n## Teardown\n\nNow verify the response. Verify it again.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn rotation_pools_across_paragraphs_within_one_section() {
        let src = "# Deployment Checklist\n\nCheck the health endpoint before promoting.\n\nCheck it again after five minutes.\n\nNow verify the endpoint reports steady latency.\n\nVerify it once more before closing.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP034");
    }

    #[test]
    fn anchors_at_second_seen_member_first_occurrence() {
        let src = "Check it. Verify it. Check it again. Verify it again.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        let verify_byte = src.find("Verify").unwrap();
        let doc = ProseDoc::parse(src);
        let (line, col) = doc.line_col(verify_byte);
        assert_eq!((diags[0].line, diags[0].col), (line, col));
    }

    #[test]
    fn far_apart_occurrences_outside_the_window_do_not_pool() {
        let filler = std::iter::repeat_n("word", WINDOW_WORDS + 50)
            .collect::<Vec<_>>()
            .join(" ");
        let src = format!(
            "Check the response. Check it twice. {filler}. Now verify the response. Verify it again.\n"
        );
        assert!(diagnostics_for(&src).is_empty());
    }

    #[test]
    fn clean_single_member_repeated_alone() {
        let src = "Check the config. Check it again. Check it once more.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_second_member_appears_only_once() {
        let src = "Check the response. Check it twice. Now verify the response once.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn does_not_claim_utilize_or_leverage() {
        let src = "We utilize the cache. We utilize it again. We leverage the queue. We leverage it again.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_rotation_for_each_pt_br_set() {
        let cases = [
            ("Vamos verificar a resposta agora. Depois verificar de novo mais tarde. Agora vamos validar a resposta com calma. Depois validar outra vez para garantir.\n", "verificar", "validar"),
            ("A configuração está pronta. A configuração foi revisada. Os ajustes finais chegaram ontem. Os ajustes foram aplicados hoje.\n", "configuração", "ajustes"),
            ("Vamos excluir o arquivo agora. Depois vamos excluir o registro antigo. Então remove a entrada duplicada. Por fim remove o registro extra.\n", "excluir", "remover"),
            ("Vamos executar o script agora. Depois vamos executar o job noturno. Então rodar o teste completo. Por fim rodar o pipeline inteiro.\n", "executar", "rodar"),
            ("O processo é muito rápido hoje. O sistema ficou rápido depois da mudança. Além disso o motor é veloz na subida. O carro permanece veloz na reta.\n", "rápido", "veloz"),
        ];
        for (src, name_a, name_b) in cases {
            let diags = diagnostics_for(src);
            assert_eq!(diags.len(), 1, "expected exactly one finding for: {src}");
            assert_eq!(diags[0].code, "SLOP034");
            assert!(
                diags[0].message.contains(name_a),
                "{src}: missing {name_a} in {}",
                diags[0].message
            );
            assert!(
                diags[0].message.contains(name_b),
                "{src}: missing {name_b} in {}",
                diags[0].message
            );
        }
    }

    #[test]
    fn clean_pt_br_single_member_repeated_alone() {
        let src = "Vamos verificar o arquivo agora. Verificar de novo. Verificar mais uma vez. Verificar outra vez ainda.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_pt_br_dropped_sets_do_not_fire() {
        let src = "O painel vai mostrar o resultado. Depois vai mostrar o gráfico. Em seguida vai exibir o relatório. Por fim vai exibir o resumo. O comando vai criar o arquivo. Depois vai criar a pasta. Em seguida vai gerar o relatório. Por fim vai gerar o log. O sistema é ágil. A equipe é ágil. O vidro é frágil. O copo é frágil. Vamos iniciar o processo agora. Depois vamos iniciar outra etapa. Em seguida vamos começar a revisão. Por fim vamos começar o teste. O time vai alterar o arquivo hoje. Depois vai alterar a configuração. Em seguida vai modificar o código legado. Por fim vai modificar o teste. Vamos usar a ferramenta padrão. Depois vamos usar o mesmo script. Em seguida vamos utilizar o novo recurso. Por fim vamos utilizar a biblioteca.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_pt_br_rodar_pattern_does_not_match_wheel_or_round_nouns() {
        let src = "A roda do carro furou hoje. A segunda rodada começa amanhã. A primeira roda foi trocada ontem. A rodada anterior já terminou.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn clean_pt_br_ascii_boundary_does_not_match_accented_continuations() {
        let src = "A verificação de dados é feita aqui. A verificação continua depois. A validação do formulário ocorre em seguida. A validação final confirma tudo.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn natlang_gate_silences_pt_br_sets_under_en_only() {
        let pt_positive = "Vamos verificar a resposta agora. Depois verificar de novo mais tarde. Agora vamos validar a resposta com calma. Depois validar outra vez para garantir.\n";
        assert!(diagnostics_for_natlangs(pt_positive, &[NatLang::En]).is_empty());

        let en_positive =
            "Check the response. Check it twice. Now verify the response. Verify it again.\n";
        assert!(diagnostics_for_natlangs(en_positive, &[NatLang::PtBr]).is_empty());
    }
}
