use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::registry::RuleDef;
use regex::Regex;
use std::collections::VecDeque;
use std::sync::LazyLock;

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

struct Member {
    name: &'static str,
    re: Regex,
}

fn set(members: &[(&'static str, &str)]) -> Vec<Member> {
    members
        .iter()
        .map(|&(name, pat)| Member {
            name,
            re: Regex::new(&format!(r"(?i)(?-u:\b)(?:{pat})(?-u:\b)")).unwrap(),
        })
        .collect()
}

static SETS: LazyLock<Vec<Vec<Member>>> = LazyLock::new(|| {
    vec![
        set(&[
            ("check", r"check(?:s|ed|ing)?"),
            ("verify", r"verif(?:y|ies|ied|ying)"),
            ("confirm", r"confirm(?:s|ed|ing)?"),
            ("validate", r"validat(?:e|es|ed|ing)"),
        ]),
        set(&[
            ("config", r"config"),
            ("configuration", r"configurations?"),
            ("settings", r"settings"),
        ]),
        set(&[
            ("delete", r"delet(?:e|es|ed|ing)"),
            ("remove", r"remov(?:e|es|ed|ing)"),
        ]),
        set(&[
            ("run", r"run(?:s|ning)?|ran"),
            ("execute", r"execut(?:e|es|ed|ing)"),
            ("invoke", r"invok(?:e|es|ed|ing)"),
            ("launch", r"launch(?:es|ed|ing)?"),
        ]),
        set(&[
            ("show", r"show(?:s|ed|ing|n)?"),
            ("display", r"display(?:s|ed|ing)?"),
        ]),
        // "utilize"/"leverage" dropped: see module doc comment above.
        set(&[
            ("use", r"us(?:e|es|ed|ing)"),
            ("employ", r"employ(?:s|ed|ing)?"),
        ]),
        set(&[
            ("fast", r"fast"),
            ("quick", r"quick(?:ly)?"),
            ("rapid", r"rapid(?:ly)?"),
            ("speedy", r"speedy"),
        ]),
        set(&[
            ("start", r"start(?:s|ed|ing)?"),
            ("begin", r"begin(?:s|ning)?|began|begun"),
            ("commence", r"commenc(?:e|es|ed|ing)"),
            ("initiate", r"initiat(?:e|es|ed|ing)"),
        ]),
        set(&[
            ("create", r"creat(?:e|es|ed|ing)"),
            ("generate", r"generat(?:e|es|ed|ing)"),
            ("produce", r"produc(?:e|es|ed|ing)"),
        ]),
        set(&[
            ("change", r"chang(?:e|es|ed|ing)"),
            ("modify", r"modif(?:y|ies|ied|ying)"),
            ("alter", r"alter(?:s|ed|ing)?"),
            ("adjust", r"adjust(?:s|ed|ing)?"),
        ]),
    ]
});

// agil omitted: ASCII boundary also matched fragil
static SETS_PT_BR: LazyLock<Vec<Vec<Member>>> = LazyLock::new(|| {
    vec![
        set(&[
            ("verificar", r"verific(?:ar|a|am|ou|ando|ado|ada)"),
            ("validar", r"valid(?:ar|a|am|ou|ando|ado|ada)"),
            ("conferir", r"confer(?:ir|e|em|iu|indo|ido|ida)"),
            ("checar", r"chec(?:ar|a|am|ou|ando|ado|ada)"),
        ]),
        set(&[
            ("configuração", r"configura[çc](?:[ãa]o|[õo]es)"),
            ("ajustes", r"ajustes?"),
            ("definições", r"defini[çc][õo]es"),
        ]),
        set(&[
            ("excluir", r"exclu(?:ir|i|em|iu|indo|[íi]do|[íi]da)"),
            ("remover", r"remov(?:er|e|em|eu|endo|ido|ida)"),
            ("apagar", r"apag(?:ar|a|am|ou|ando|ado|ada)"),
            ("deletar", r"delet(?:ar|a|am|ou|ando|ado|ada)"),
        ]),
        set(&[
            ("executar", r"execut(?:ar|a|am|ou|ando|ado|ada)"),
            // bare a/ada would match roda and rodada
            ("rodar", r"rod(?:ar|am|ou|ando|ado)"),
            ("invocar", r"invoc(?:ar|a|am|ou|ando|ado|ada)"),
            ("disparar", r"dispar(?:ar|a|am|ou|ando|ado|ada)"),
        ]),
        set(&[("rápido", r"r[áa]pid[oa]s?"), ("veloz", r"veloz(?:es)?")]),
    ]
});

// ASCII boundaries treat accented letters as edges
fn touches_letter(masked: &str, start: usize, end: usize) -> bool {
    let before = masked[..start].chars().next_back();
    let after = masked[end..].chars().next();
    before.is_some_and(char::is_alphabetic) || after.is_some_and(char::is_alphabetic)
}

// blocks are sorted and disjoint: binary search
fn in_prose_blocks(blocks: &[crate::prose::Block], byte: usize) -> bool {
    let idx = blocks.partition_point(|b| b.first_byte <= byte);
    idx > 0 && byte < blocks[idx - 1].end_byte
}

// headingless rst needs a window to bound pooling
const WINDOW_WORDS: usize = 200;

// never index every word: O(words) memory
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };

    let blocks = doc.paragraph_blocks();
    if blocks.is_empty() {
        return;
    }
    let heading_starts: Vec<usize> = doc.headings.iter().map(|h| h.byte_start).collect();
    let section_of = |byte: usize| heading_starts.partition_point(|&s| s <= byte);
    let in_prose = |byte: usize| in_prose_blocks(blocks, byte);

    let en = ctx.natlangs.contains(&NatLang::En);
    let pt_br = ctx.natlangs.contains(&NatLang::PtBr);
    let sets = SETS
        .iter()
        .filter(|_| en)
        .chain(SETS_PT_BR.iter().filter(|_| pt_br));

    for set in sets {
        // (byte, member index, section), ascending by byte.
        let mut hits: Vec<(usize, usize, usize)> = Vec::new();
        for (idx, member) in set.iter().enumerate() {
            for m in member.re.find_iter(&doc.masked) {
                let byte = m.start();
                if doc.in_frontmatter(byte)
                    || doc.in_url(byte)
                    || !in_prose(byte)
                    || touches_letter(&doc.masked, byte, m.end())
                {
                    continue;
                }
                hits.push((byte, idx, section_of(byte)));
            }
        }
        if hits.len() < 2 {
            continue;
        }
        hits.sort_unstable_by_key(|&(byte, _, _)| byte);

        let mut positions = Vec::with_capacity(hits.len());
        let mut pos = 0usize;
        let mut prev = 0usize;
        for &(byte, _, _) in &hits {
            pos += doc.masked[prev..byte].split_whitespace().count();
            positions.push(pos);
            prev = byte;
        }

        let mut member_window: Vec<VecDeque<usize>> = vec![VecDeque::new(); set.len()];
        let mut left = 0usize;
        let mut qualifying: Option<Vec<(usize, usize)>> = None;
        for right in 0..hits.len() {
            let (_, ridx, rsection) = hits[right];
            member_window[ridx].push_back(right);
            while positions[right] - positions[left] >= WINDOW_WORDS || hits[left].2 != rsection {
                let (_, lidx, _) = hits[left];
                if member_window[lidx].front() == Some(&left) {
                    member_window[lidx].pop_front();
                }
                left += 1;
            }
            let members: Vec<(usize, usize)> = member_window
                .iter()
                .enumerate()
                .filter(|(_, w)| w.len() >= 2)
                .map(|(idx, w)| (idx, hits[*w.front().unwrap()].0))
                .collect();
            if members.len() >= 2 {
                qualifying = Some(members);
                break;
            }
        }
        let Some(mut qualifying) = qualifying else {
            continue;
        };
        qualifying.sort_by_key(|&(_, byte)| byte);
        let first_member = set[qualifying[0].0].name;
        let anchor_byte = qualifying[1].1;
        let names: Vec<&str> = qualifying.iter().map(|&(idx, _)| set[idx].name).collect();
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
    use super::*;
    use crate::lang::Lang;
    use crate::prose::ProseDoc;

    #[test]
    fn in_prose_blocks_matches_brute_force_scan_for_every_byte() {
        let src = "# Heading\n\nFirst paragraph spans one line.\n\nSecond paragraph\nspans two lines.\n\n- list item one\n- list item two\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nTail paragraph after the table.\n";
        let doc = ProseDoc::parse(src);
        let blocks = doc.paragraph_blocks();
        assert!(
            blocks.len() >= 3,
            "fixture should contain multiple prose blocks"
        );

        fn brute(blocks: &[crate::prose::Block], byte: usize) -> bool {
            blocks
                .iter()
                .any(|b| byte >= b.first_byte && byte < b.end_byte)
        }

        for byte in 0..=src.len() {
            assert_eq!(
                in_prose_blocks(blocks, byte),
                brute(blocks, byte),
                "mismatch at byte {byte}"
            );
        }
    }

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
