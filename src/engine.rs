mod needs;

use crate::{
    context::{self, LintContext, TextNode},
    diagnostic::Diagnostic,
    groups,
    imports_data::DepIndex,
    lang::{self, Lang},
    paths,
    registry::RULES,
    rules::artifact::fence,
    style::{CssDoc, StyleDoc},
    suppress,
};
use needs::{has_rules_for, only_design, rules_for, wants_style};
use std::cell::RefCell;
use std::collections::HashSet;
use tree_sitter::Parser;

thread_local! {
    // reuse keeps its buffers across files
    static PARSER: RefCell<Parser> = RefCell::new(Parser::new());
}

pub struct Settings {
    pub enabled: HashSet<&'static str>, // rule codes to run
    pub deps: Option<DepIndex>,         // Some under --check-imports
    pub custom_rules: Vec<crate::custom::CustomRule>, // [[custom-rule]] entries, run as a 2nd pass
    pub natlangs: Vec<lang::NatLang>,   // resolved from config; default is every supported language
}

pub fn resolve_enabled(
    select: &[String],
    extend_select: &[String],
    ignore: &[String],
    extend_ignore: &[String],
    custom_codes: &[&'static str],
    check_imports: bool,
) -> HashSet<&'static str> {
    let with_custom = |pats: &[String], mut out: Vec<String>| {
        if pats.iter().any(|p| p == "ALL") {
            out.extend(custom_codes.iter().map(|c| c.to_string()));
        }
        out
    };
    let select = &with_custom(select, groups::expand_select(select));
    let extend_select = &with_custom(extend_select, groups::expand_select(extend_select));
    let ignore = &with_custom(ignore, groups::expand(ignore));
    let extend_ignore = &with_custom(extend_ignore, groups::expand(extend_ignore));

    let m = |code: &str, pats: &[String]| {
        pats.iter()
            .any(|p| code == p || code.starts_with(p.as_str()))
    };
    for (label, pats) in [
        ("--select", select),
        ("extend-select", extend_select),
        ("--ignore", ignore),
        ("extend-ignore", extend_ignore),
    ] {
        for p in unmatched_patterns(pats, custom_codes) {
            eprintln!("stopslop: warning: {label} pattern '{p}' matched no rule code");
        }
    }

    let all_codes = || {
        RULES
            .iter()
            .map(|r| r.code)
            .chain(custom_codes.iter().copied())
    };

    let mut set: HashSet<&'static str> = if select.is_empty() {
        RULES
            .iter()
            .filter(|r| r.default_on)
            .map(|r| r.code)
            .chain(custom_codes.iter().copied())
            .collect()
    } else {
        all_codes().filter(|&c| m(c, select)).collect()
    };
    set.extend(all_codes().filter(|&c| m(c, extend_select)));

    if check_imports {
        set.insert("SLOP010");
    } else {
        set.remove("SLOP010");
    }

    for c in all_codes() {
        if m(c, ignore) || m(c, extend_ignore) {
            set.remove(c);
        }
    }
    set
}

fn unmatched_patterns<'a>(pats: &'a [String], custom_codes: &[&'static str]) -> Vec<&'a String> {
    pats.iter()
        .filter(|p| {
            !RULES
                .iter()
                .any(|r| r.code == p.as_str() || r.code.starts_with(p.as_str()))
                && !custom_codes
                    .iter()
                    .any(|c| *c == p.as_str() || c.starts_with(p.as_str()))
        })
        .collect()
}

fn run_rules(ctx: &LintContext, settings: &Settings) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for rule in rules_for(settings, ctx.lang) {
        if !rule.natlangs.iter().any(|n| ctx.natlangs.contains(n)) {
            continue;
        }
        if rule.path_gated && ctx.is_test_path {
            continue;
        }
        (rule.check)(rule, ctx, &mut out);
    }
    for cr in &settings.custom_rules {
        if settings.enabled.contains(cr.code()) {
            crate::custom::check(cr, ctx, &mut out);
        }
    }
    suppress::apply(&mut out, ctx.comments, &ctx.display_path);
    out
}

pub fn lint_file(
    display_path: String,
    source: &str,
    lang: Lang,
    settings: &Settings,
) -> Vec<Diagnostic> {
    if !has_rules_for(settings, lang) {
        return Vec::new();
    }
    if lang.is_prose() {
        return lint_prose(display_path, source, lang, settings);
    }
    if lang == Lang::Css {
        let doc = CssDoc::parse(source);
        let (style, comments, strings) = (&doc.style, &doc.comments, &doc.strings);
        return lint_styled(
            display_path,
            lang,
            style,
            comments,
            strings,
            source,
            settings,
        );
    }
    if lang.is_image() {
        debug_assert!(false, "lint_file called with Lang::Image; use lint_image");
        return Vec::new();
    }
    let parsed = fence::blank_fence_lines(source);
    if lang == Lang::Tsx && only_design(settings, lang) {
        if let Some((style, comments)) = StyleDoc::read_jsx(source, &parsed) {
            return lint_styled(display_path, lang, &style, &comments, &[], source, settings);
        }
    }
    let tree = PARSER.with_borrow_mut(|parser| {
        parser.set_language(&lang::ts_language(lang)).ok()?;
        parser.parse(&*parsed, None)
    });
    let Some(tree) = tree else {
        eprintln!("stopslop: parse failed, skipping {display_path}");
        return Vec::new();
    };
    // error nodes are normal for pasted code
    let (comments, strings, index) = context::extract(&tree, source, lang);
    let style = wants_style(settings, lang).then(|| StyleDoc::from_jsx(&index, source, &strings));
    let is_test = paths::is_test_path(&display_path);
    let is_stub = display_path.ends_with(".pyi");
    let ctx = LintContext {
        display_path,
        source,
        index: Some(&index),
        lang,
        comments: &comments,
        strings: &strings,
        is_test_path: is_test,
        is_stub_file: is_stub,
        deps: settings.deps.as_ref(),
        prose: None,
        image: None,
        style: style.as_ref(),
        natlangs: &settings.natlangs,
    };
    run_rules(&ctx, settings)
}

// for rules that read no syntax tree
fn lint_styled(
    display_path: String,
    lang: Lang,
    style: &StyleDoc,
    comments: &[TextNode],
    strings: &[TextNode],
    source: &str,
    settings: &Settings,
) -> Vec<Diagnostic> {
    let is_test = paths::is_test_path(&display_path);
    let ctx = LintContext {
        display_path,
        source,
        index: None,
        lang,
        comments,
        strings,
        is_test_path: is_test,
        is_stub_file: false,
        deps: None,
        prose: None,
        image: None,
        style: Some(style),
        natlangs: &settings.natlangs,
    };
    run_rules(&ctx, settings)
}

// <html lang> only narrows the configured languages
fn lint_prose(
    display_path: String,
    source: &str,
    lang: Lang,
    settings: &Settings,
) -> Vec<Diagnostic> {
    let doc = match lang {
        Lang::Html => crate::prose::ProseDoc::parse_html(source),
        _ => crate::prose::ProseDoc::parse(source),
    };
    let narrowed;
    let natlangs: &[lang::NatLang] = match doc.html_lang {
        Some(nl) if settings.natlangs.contains(&nl) => {
            narrowed = [nl];
            &narrowed
        }
        _ => &settings.natlangs,
    };
    let style = wants_style(settings, lang).then(|| StyleDoc::from_html(&doc, source));
    let is_test = paths::is_test_path(&display_path);
    let ctx = LintContext {
        display_path,
        source,
        index: None,
        lang,
        comments: &doc.comments,
        strings: &doc.attr_values, // HTML attributes; empty for the Markdown family
        is_test_path: is_test,
        is_stub_file: false,
        deps: None,
        prose: Some(&doc),
        image: None,
        style: style.as_ref(),
        natlangs,
    };
    run_rules(&ctx, settings)
}

pub fn lint_image(
    display_path: String,
    bytes: &[u8],
    settings: &Settings,
) -> Option<Vec<Diagnostic>> {
    let doc = crate::image::ImageDoc::parse(bytes)?;
    let is_test = paths::is_test_path(&display_path);
    let ctx = LintContext {
        display_path,
        source: "",
        index: None,
        lang: Lang::Image,
        comments: &[],
        strings: &[],
        is_test_path: is_test,
        is_stub_file: false,
        deps: None,
        prose: None,
        image: Some(&doc),
        style: None,
        natlangs: &settings.natlangs,
    };
    Some(run_rules(&ctx, settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_with(codes: &[&'static str]) -> Settings {
        Settings {
            enabled: codes.iter().copied().collect(),
            deps: None,
            custom_rules: Vec::new(),
            natlangs: lang::ALL_NATLANGS.to_vec(),
        }
    }

    #[test]
    fn wants_style_needs_an_enabled_design_rule_that_lists_the_lang() {
        let none = settings_with(&["SLOP018", "SLOP001"]);
        let only_theme = settings_with(&["SLOP056"]);
        let all = settings_with(&["SLOP052", "SLOP055", "SLOP056"]);
        for lang in lang::STYLE_LANGS {
            assert!(!wants_style(&none, *lang), "{lang:?}");
        }
        assert!(wants_style(&only_theme, Lang::Css));
        assert!(wants_style(&only_theme, Lang::Html));
        assert!(!wants_style(&only_theme, Lang::Tsx));
        assert!(wants_style(&all, Lang::Tsx));
        assert!(!wants_style(&all, Lang::Python));
    }

    #[test]
    fn only_design_rules_skip_the_syntax_tree() {
        assert!(only_design(&settings_with(&["SLOP083"]), Lang::Tsx));
        assert!(!only_design(
            &settings_with(&["SLOP083", "SLOP001"]),
            Lang::Tsx
        ));
    }

    // a design rule reading ctx.index would differ here
    #[test]
    fn design_findings_do_not_depend_on_the_other_rules() {
        let design: Vec<&str> = groups::expand(&["design".into()])
            .iter()
            .map(|c| RULES.iter().find(|r| r.code == c).unwrap().code)
            .collect();
        let mixed = [&*design, &["SLOP001"]].concat();
        let dir = std::fs::read_dir("tests/fixtures/typescript").unwrap();
        let mut found = 0;
        for path in dir.map(|entry| entry.unwrap().path()) {
            if Lang::from_path(&path) != Some(Lang::Tsx) {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            let lint = |codes: &[&'static str]| -> Vec<_> {
                let out = lint_file("a.tsx".into(), &src, Lang::Tsx, &settings_with(codes));
                let design_only = out.iter().filter(|d| d.code != "SLOP001");
                design_only.map(|d| (d.code, d.line, d.col)).collect()
            };
            assert_eq!(lint(&design), lint(&mixed), "{}", path.display());
            found += lint(&design).len();
        }
        assert!(found > 20, "{found} findings");
    }

    #[test]
    fn a_design_only_run_keeps_suppressions_and_reads_broken_files() {
        let tag = "<a className=\"transition-all\">x</a>";
        let ignore = "{/* ai-slop-ignore SLOP083 */}";
        let count = |src: &str| {
            let settings = settings_with(&["SLOP083"]);
            lint_file("a.tsx".into(), src, Lang::Tsx, &settings).len()
        };
        assert_eq!(count(&format!("x = <p>\n{tag}\n</p>;")), 1);
        assert_eq!(count(&format!("x = <p>\n{ignore}\n{tag}\n</p>;")), 0);
        assert_eq!(count(&format!("<<<<<<< HEAD\nx = <p>\n{tag}\n</p>;")), 1);
    }

    #[test]
    fn a_design_rule_fires_only_when_selected() {
        let css = ".h { background: linear-gradient(#667eea, #764ba2) }\n";
        let found = |codes: &[&'static str]| {
            lint_file("a.css".into(), css, Lang::Css, &settings_with(codes)).len()
        };
        assert_eq!(found(&["SLOP053"]), 1);
        assert_eq!(found(&["SLOP056"]), 0);
        assert_eq!(found(&[]), 0);
    }

    #[test]
    fn a_file_no_enabled_rule_lists_is_not_parsed() {
        let md_only = settings_with(&["SLOP018"]);
        assert!(!has_rules_for(&md_only, Lang::Css));
        assert!(has_rules_for(&md_only, Lang::Md));
        let css = ".h { background: linear-gradient(#667eea, #764ba2) }\n";
        assert!(lint_file("a.css".into(), css, Lang::Css, &md_only).is_empty());
    }

    #[test]
    fn unmatched_patterns_flags_typo() {
        assert_eq!(
            unmatched_patterns(&["SLOP0001".to_string()], &[]),
            vec!["SLOP0001"]
        );
        assert!(unmatched_patterns(&["SLOP001".to_string()], &[]).is_empty());
        assert!(unmatched_patterns(&["SLOP".to_string()], &[]).is_empty()); // prefix match
    }

    #[test]
    fn unmatched_patterns_recognizes_custom_codes() {
        assert!(unmatched_patterns(&["SLOP900".to_string()], &["SLOP900"]).is_empty());
    }

    #[test]
    fn select_all_expands_before_unmatched_check() {
        let expanded = crate::groups::expand(&["ALL".to_string()]);
        assert!(unmatched_patterns(&expanded, &[]).is_empty());
    }

    #[test]
    fn opinionated_rules_need_their_own_selector() {
        let run = |select: &[&str], ignore: &[&str]| {
            let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            resolve_enabled(&own(select), &[], &own(ignore), &[], &[], false)
                .iter()
                .filter(|c| c.starts_with("OPN"))
                .count()
        };
        for quiet in [&[][..], &["ALL"], &["SLOP"]] {
            assert_eq!(run(quiet, &[]), 0, "{quiet:?}");
        }
        assert_eq!(run(&["OPN"], &[]), 3);
        assert_eq!(run(&["ALL", "opinionated"], &[]), 3);
        assert_eq!(run(&["OPN003"], &[]), 1);
        assert_eq!(run(&["opinionated"], &["ALL"]), 0);
    }

    #[test]
    fn extend_select_unions_and_extend_ignore_subtracts_last() {
        let set = resolve_enabled(
            &["SLOP001".to_string()],
            &["SLOP015".to_string()], // extend-select: default_on=false, opt-in density rule
            &[],
            &["SLOP001".to_string()], // extend-ignore removes what select just added
            &[],
            false,
        );
        assert!(!set.contains("SLOP001"), "extend-ignore must subtract last");
        assert!(set.contains("SLOP015"), "extend-select must union in");
    }

    #[test]
    fn resolve_enabled_includes_custom_codes_by_default_and_honors_ignore() {
        let custom = ["SLOP900", "SLOP901"];
        let all_on = resolve_enabled(&[], &[], &[], &[], &custom, false);
        assert!(all_on.contains("SLOP900") && all_on.contains("SLOP901"));

        let one_ignored = resolve_enabled(&[], &[], &["SLOP900".to_string()], &[], &custom, false);
        assert!(!one_ignored.contains("SLOP900"));
        assert!(one_ignored.contains("SLOP901"));
    }

    #[test]
    fn natlangs_setting_gates_english_only_rules() {
        let enabled = resolve_enabled(
            &["SLOP018".to_string(), "SLOP023".to_string()],
            &[],
            &[],
            &[],
            &[],
            false,
        );
        let settings = |natlangs: Vec<lang::NatLang>| Settings {
            enabled: enabled.clone(),
            deps: None,
            custom_rules: Vec::new(),
            natlangs,
        };
        let src = "It's not about speed, it's about accuracy \u{2014} both matter.\n";
        let codes = |s: &Settings| {
            let mut v: Vec<&str> = lint_file("f.md".to_string(), src, Lang::Md, s)
                .into_iter()
                .map(|d| d.code)
                .collect();
            v.sort_unstable();
            v
        };
        assert_eq!(
            codes(&settings(lang::ALL_NATLANGS.to_vec())),
            vec!["SLOP018", "SLOP023"]
        );
        assert_eq!(codes(&settings(vec![lang::NatLang::PtBr])), vec!["SLOP018"]);
    }

    #[test]
    fn html_lang_narrows_natlangs_per_file_but_config_wins() {
        let enabled = resolve_enabled(&["SLOP032".to_string()], &[], &[], &[], &[], false);
        let body = |lang_attr: &str| {
            format!(
                "<html lang=\"{lang_attr}\"><body><p>A real-time view helps here. \
                 The real-time system stays in sync. Another real-time check follows.</p>\
                 </body></html>\n"
            )
        };
        let settings = |natlangs: Vec<lang::NatLang>| Settings {
            enabled: enabled.clone(),
            deps: None,
            custom_rules: Vec::new(),
            natlangs,
        };
        let fires = |src: &str, s: &Settings| {
            !lint_file("f.html".to_string(), src, Lang::Html, s).is_empty()
        };

        assert!(!fires(
            &body("pt-BR"),
            &settings(lang::ALL_NATLANGS.to_vec())
        ));
        assert!(fires(&body("en"), &settings(lang::ALL_NATLANGS.to_vec())));
        assert!(fires(&body("pt-BR"), &settings(vec![lang::NatLang::En])));
    }

    #[test]
    fn custom_rule_finding_is_suppressible_by_code() {
        let custom_cfg = crate::config::CustomRuleConfig {
            pattern: Some(r"(?i)(?-u:\b)synergy(?-u:\b)".to_string()),
            message: "banned word: synergy".to_string(),
            tier: "B".to_string(),
            ..Default::default()
        };
        let custom_rules = crate::custom::load(&[custom_cfg]).unwrap();
        let custom_codes: Vec<&'static str> = custom_rules
            .iter()
            .map(crate::custom::CustomRule::code)
            .collect();
        let enabled = resolve_enabled(&[], &[], &[], &[], &custom_codes, false);
        let settings = Settings {
            enabled,
            deps: None,
            custom_rules,
            natlangs: lang::ALL_NATLANGS.to_vec(),
        };

        let unsuppressed = "We need synergy here.\n";
        let diags = lint_file("f.md".to_string(), unsuppressed, Lang::Md, &settings);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP900");

        let suppressed = "We need synergy here. <!-- ai-slop-ignore: SLOP900 -->\n";
        let diags = lint_file("f.md".to_string(), suppressed, Lang::Md, &settings);
        assert!(diags.is_empty());
    }
}
