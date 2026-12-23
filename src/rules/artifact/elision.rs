use super::template::{RE_HTML_COMMENT, RE_HTML_COMMENT_PT_BR};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang};
use crate::registry::RuleDef;
use regex::Regex;
use std::sync::LazyLock;

const LANGS: &[Lang] = &[
    Lang::Ts,
    Lang::Tsx,
    Lang::Python,
    Lang::Go,
    Lang::Rust,
    Lang::Html,
];

pub static RULE: RuleDef = RuleDef {
    code: "SLOP001",
    name: "Elision / \"rest unchanged\" comment",
    tier: Tier::A,
    langs: LANGS,
    natlangs: &[NatLang::En, NatLang::PtBr],
    default_on: true,
    path_gated: false,
    check,
};

static RE_A: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?im)^\s*(?://|#|\*+|<!--)\s*\.\.\.?\s*(rest|existing|other|remaining|unchanged|keep)(?-u:\b)",
    )
    .unwrap()
});
static RE_B: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.\.\.\s*(existing code|rest of|unchanged|other methods|remaining)").unwrap()
});

// every alternative ends ASCII, so boundary is safe
static RE_A_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?im)^\s*(?://|#|\*+|<!--)\s*\.\.\.?\s*(?:o |a |os |as )?(?:resto|restante|demais|existente|inalterad[oa]s?|manter|mant[ée]m|continua|permanece|sem altera[çc][ãa]o|sem altera[çc][õo]es|sem mudan[çc]as?)(?-u:\b)",
    )
    .unwrap()
});

static RE_B_PT_BR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\.\.\.\s*(?:c[óo]digo existente|resto d[oa]|restante d[oa]|demais m[ée]todos|o restante|sem altera[çc][õo]es|inalterad[oa])",
    )
    .unwrap()
});

fn is_first_on_line(source: &str, start_byte: usize) -> bool {
    let line_start = source[..start_byte].rfind('\n').map(|i| i + 1).unwrap_or(0);
    source[line_start..start_byte]
        .chars()
        .all(char::is_whitespace)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let en = ctx.natlangs.contains(&NatLang::En);
    let pt = ctx.natlangs.contains(&NatLang::PtBr);
    for c in ctx.comments {
        if c.is_doc || !is_first_on_line(ctx.source, c.start_byte) {
            continue;
        }
        // SLOP013 owns TODO placeholders; avoid double firing
        if (en && RE_HTML_COMMENT.is_match(c.text))
            || (pt && RE_HTML_COMMENT_PT_BR.is_match(c.text))
        {
            continue;
        }
        let hit = (en && (RE_A.is_match(c.text) || RE_B.is_match(c.text)))
            || (pt && (RE_A_PT_BR.is_match(c.text) || RE_B_PT_BR.is_match(c.text)));
        if hit {
            out.push(Diagnostic::at(
                rule,
                ctx,
                c.line,
                c.col,
                "elision comment may have replaced real code",
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use tree_sitter::Parser;

    #[test]
    fn matches_rest_unchanged() {
        assert!(RE_A.is_match("// ... rest of code unchanged"));
        assert!(RE_A.is_match("# ... existing code"));
        assert!(RE_B.is_match("// ... other methods unchanged"));
    }

    #[test]
    fn does_not_match_prose() {
        assert!(!RE_A.is_match("// process the rest of the data"));
        assert!(!RE_B.is_match("// process the rest of the data"));
    }

    #[test]
    fn first_on_line_detection() {
        let src = "let x = 1; // ...rest\n// ...rest\n";
        let trailing_start = src.find("// ...rest").unwrap();
        assert!(!is_first_on_line(src, trailing_start));
        let leading_start = src.rfind("// ...rest").unwrap();
        assert!(is_first_on_line(src, leading_start));
    }

    #[test]
    fn matches_pt_br_rest_unchanged() {
        assert!(RE_A_PT_BR.is_match("// ... resto do código sem alteração"));
        assert!(RE_A_PT_BR.is_match("# ... o restante permanece"));
        assert!(RE_A_PT_BR.is_match("// ... mantém o restante"));
        assert!(RE_B_PT_BR.is_match("// ... resto da lógica inalterado"));
        assert!(RE_B_PT_BR.is_match("// ... demais métodos sem alteração"));
    }

    #[test]
    fn ignores_pt_br_comment_without_ellipsis() {
        assert!(!RE_A_PT_BR.is_match("// resto da lógica fica no módulo de auth"));
        assert!(!RE_B_PT_BR.is_match("// resto da lógica fica no módulo de auth"));
    }

    #[test]
    fn re_a_pt_br_alternatives() {
        let samples: &[&str] = &[
            "// ... demais ...",
            "// ... existente ...",
            "// ... manter ...",
            "// ... continua ...",
            "// ... permanece ...",
            "// ... sem mudanças ...",
            "// ... inalteradas ...",
            "// ... mantém ...",
            "// ... restante ...",
            "// ... resto ...",
            "// ... sem alteração ...",
            "// ... sem alterações ...",
        ];
        for s in samples {
            assert!(RE_A_PT_BR.is_match(s), "{s}");
        }
    }

    #[test]
    fn re_b_pt_br_alternatives() {
        let samples: &[&str] = &[
            "// ... código existente",
            "// ... resto do",
            "// ... restante da",
            "// ... demais métodos",
            "// ... o restante",
            "// ... sem alterações",
            "// ... inalterada",
        ];
        for s in samples {
            assert!(RE_B_PT_BR.is_match(s), "{s}");
        }
    }

    fn diagnostics_for_natlangs(src: &str, natlangs: &'static [NatLang]) -> Vec<Diagnostic> {
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(Lang::Ts)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, strings, index) = crate::context::extract(&tree, src, Lang::Ts);
        let ctx = LintContext {
            display_path: "test.ts".to_string(),
            source: src,
            index: Some(&index),
            lang: Lang::Ts,
            comments: &comments,
            strings: &strings,
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: None,
            image: None,
            style: None,
            natlangs,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    #[test]
    fn pt_br_gate_silences_portuguese_panel_when_only_english_selected() {
        let src_pt = "// ... resto do código sem alteração\nfunction f() {}\n";
        assert!(diagnostics_for_natlangs(src_pt, &[NatLang::En]).is_empty());

        let src_en = "// ... rest of code unchanged\nfunction f() {}\n";
        assert!(diagnostics_for_natlangs(src_en, &[NatLang::PtBr]).is_empty());
    }

    #[test]
    fn pt_br_panel_fires_through_check_under_default_union() {
        let src = "// ... resto do código sem alteração\nfunction f() {}\n";
        let diags = diagnostics_for_natlangs(src, crate::lang::ALL_NATLANGS);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP001");
    }

    fn diagnostics_for_html(src: &str) -> Vec<Diagnostic> {
        let doc = crate::prose::ProseDoc::parse_html(src);
        let ctx = LintContext {
            display_path: "test.html".to_string(),
            source: src,
            index: None,
            lang: Lang::Html,
            comments: &doc.comments,
            strings: &doc.attr_values,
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
    fn html_elision_comment_fires() {
        let diags =
            diagnostics_for_html("<div>x</div>\n<!-- ... rest of page unchanged -->\n<p>y</p>\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP001");
    }

    #[test]
    fn html_trailing_comment_after_markup_is_quiet() {
        let diags =
            diagnostics_for_html("<div></div> <!-- ... rest of page unchanged -->\n<p>y</p>\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn html_todo_comment_defers_to_slop013() {
        let diags = diagnostics_for_html("<!-- TODO ... rest of form -->\n<p>y</p>\n");
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn html_elision_comment_inside_pre_is_quiet() {
        let diags =
            diagnostics_for_html("<pre>\n<!-- ... rest of page unchanged -->\n</pre>\n<p>y</p>\n");
        assert!(diags.is_empty());
    }
}
