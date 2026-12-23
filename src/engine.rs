use crate::{
    context::{self, LintContext},
    diagnostic::Diagnostic,
    groups,
    imports_data::DepIndex,
    lang::{self, Lang},
    paths,
    registry::RULES,
    rules::artifact::fence,
    style::StyleDoc,
    suppress,
};
use std::collections::HashSet;
use tree_sitter::Parser;

pub struct Settings {
    pub enabled: HashSet<&'static str>, // rule codes to run
    pub deps: Option<DepIndex>,         // Some under --check-imports
    pub custom_rules: Vec<crate::custom::CustomRule>, // [[custom-rule]] entries, run as a 2nd pass
    pub natlangs: Vec<lang::NatLang>,   // resolved from config; default is every supported language
}

/// select resets base; extend-select unions on top of it (config AND CLI, never replacing);
/// ignore/extend-ignore subtract last. A pattern matches by exact code OR prefix ("SLOP" = all).
/// Mirrors Ruff's select/extend-select/ignore/extend-ignore composition.
pub fn resolve_enabled(
    select: &[String],
    extend_select: &[String],
    ignore: &[String],
    extend_ignore: &[String],
    custom_codes: &[&'static str],
    check_imports: bool,
) -> HashSet<&'static str> {
    // Groups expand to member codes first, so downstream only sees codes/prefixes.
    // `groups::expand`'s `ALL` only knows the static `RULES` table, so custom codes are
    // appended here for that one selector.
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
        // Custom rules are on by default -- the user explicitly wrote them.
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

/// Patterns that match no rule code (static or custom) — a typo (e.g. "SLOP0001") would
/// otherwise silently match nothing and the CLI's whole enabled set could end up empty with no
/// diagnostic.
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

/// Compiles every enabled prose rule's regex statics on its own thread while the caller walks
/// the tree: that one-time compile tax (~24 ms serially) is most of a run over a few files.
/// AST rules are skipped; their compile cost is in the noise next to the walk (issue #21).
/// One thread per rule on purpose: dealing the rules onto a bounded `available_parallelism` pool
/// moved the wall 1.01 ± 0.07x over 200 runs (issue #21), under the bar for landing.
pub fn prewarm<'scope>(scope: &'scope std::thread::Scope<'scope, '_>, settings: &Settings) {
    for &rule in RULES {
        if settings.enabled.contains(rule.code) && rule.langs.contains(&Lang::Md) {
            let natlangs = settings.natlangs.clone();
            scope.spawn(move || {
                let one = Settings {
                    enabled: HashSet::from([rule.code]),
                    deps: None,
                    custom_rules: Vec::new(),
                    natlangs,
                };
                lint_file(String::new(), "Warm-up line.\n", Lang::Md, &one);
            });
        }
    }
}

/// Only the `design` group reads `ctx.style`, so a run with none of its rules enabled for this lang
/// skips building the doc (which re-parses every `<style>` body). A new rule that reads
/// `ctx.style` joins that group.
fn wants_style(settings: &Settings, lang: Lang) -> bool {
    lang::STYLE_LANGS.contains(&lang)
        && RULES.iter().any(|r| {
            settings.enabled.contains(r.code)
                && r.langs.contains(&lang)
                && groups::group_of(r.code) == "design"
        })
}

/// A file no enabled rule (built-in or custom) can report on is not worth parsing.
fn has_rules_for(settings: &Settings, lang: Lang) -> bool {
    settings
        .custom_rules
        .iter()
        .any(|cr| settings.enabled.contains(cr.code()))
        || RULES
            .iter()
            .any(|r| settings.enabled.contains(r.code) && r.langs.contains(&lang))
}

/// The rule-dispatch loop shared by `lint_file`, `lint_prose` and `lint_image`: filter `RULES` by
/// enabled/lang/natlang/path-gating, run each one, then the custom-rule second pass, then
/// `suppress::apply`. Previously pasted identically into `lint_file` and `lint_prose`; folding
/// `suppress::apply` in too is safe because every caller already passes `ctx.comments` as the
/// comment slice it reads (`lint_image`'s is empty, making that call a no-op there -- a binary
/// file has no comment syntax to carry an `ai-slop-ignore` directive in).
fn run_rules(ctx: &LintContext, settings: &Settings) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for &rule in RULES {
        if !settings.enabled.contains(rule.code) {
            continue;
        }
        if !rule.langs.contains(&ctx.lang) {
            continue;
        }
        // No-op under the default (every language); bites only when config sets `language`.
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
    // Images go through `lint_image` (bytes in, no tree, no text stream), reached directly from
    // `walk.rs`. This fn's signature is frozen for its existing `&str`-source callers, so it
    // returns empty rather than growing a bytes parameter no code-or-prose caller needs.
    if lang.is_image() {
        debug_assert!(false, "lint_file called with Lang::Image; use lint_image");
        return Vec::new();
    }
    let mut parser = Parser::new();
    if parser.set_language(&lang::ts_language(lang)).is_err() {
        return Vec::new();
    }
    let parsed = fence::blank_fence_lines(source);
    let tree = match parser.parse(&*parsed, None) {
        Some(t) => t,
        None => {
            eprintln!("stopslop: parse failed, skipping {display_path}");
            return Vec::new();
        }
    };
    // NOTE: a tree WITH error nodes is normal and expected (broken pasted code) — DO NOT skip it.
    let (comments, strings, index) = context::extract(&tree, source, lang);
    let style = wants_style(settings, lang)
        .then(|| StyleDoc::for_code(lang, &index, source, &strings))
        .flatten();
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

/// Prose langs never build a `NodeIndex`: prose rules scan `ProseDoc::masked` (a byte-preserving
/// stream with code blanked, or for HTML with everything but visible text blanked) instead of an
/// AST. `ctx.index` stays `None`; `ctx.prose` is the only thing prose rules read.
///
/// `natlangs` is run-wide by default (`settings.natlangs`, resolved once from config), but an
/// HTML page can narrow it for itself: `doc.html_lang` is `Some` only when its own `<html lang>`
/// names a language the run already has enabled, in which case the diagnostics for this ONE file
/// are computed as if only that language were configured. A declared language the config
/// excludes leaves the run-wide set unchanged -- config is explicit, the hint only ever narrows a
/// set the config already allows, it never adds a language config turned off. Under the default
/// union this makes `<html lang="pt-BR">` skip that file's English-only rules (SLOP014, SLOP032,
/// ...) while `ALL_NATLANGS` rules (SLOP018's em dash, SLOP033's sentence length, ...) and
/// bilingual rules run exactly as before -- and it feeds SLOP033's Portuguese sentence-length cap
/// (`sentence_length::OVERLONG_WORDS_PT_BR`), since that only activates when the file's own
/// `natlangs` resolves to Portuguese alone.
///
/// Rules run one after another on this thread. Intra-file rule parallelism was measured and
/// declined in issue #21: the slowest rule (SLOP033, 292 ms of a 1.73 s run on a 20 MB file)
/// caps it at ~6x, a shared `ProseDoc` breaks `col_memo`'s ascending-offset order, and one
/// `ProseDoc` per worker breaks the 150 MB RSS target.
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
        comments: &doc.comments, // suppress::apply picks out directives; SLOP001 reads the rest on Html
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

/// Byte-oriented entry point for `Lang::Image`, reached directly from `walk.rs` (never through
/// `lint_file`, which returns empty for this lang instead). `source` is the empty string because
/// an image has no text stream to speak of; image rules read `ctx.image` and nothing else.
///
/// `None` means the bytes match no container format this crate knows, which a caller needs to
/// tell apart from `Some(vec![])` (a real image with nothing to report): `walk` counts the first
/// as skipped and the second as linted. Returning it here keeps the parse to one pass -- the
/// caller checking parseability separately would parse every image in the tree twice.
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

    #[test]
    fn prewarm_runs_every_rule_on_the_warm_up_document() {
        let settings = Settings {
            enabled: RULES.iter().map(|r| r.code).collect(),
            deps: None,
            custom_rules: Vec::new(),
            natlangs: lang::ALL_NATLANGS.to_vec(),
        };
        std::thread::scope(|scope| prewarm(scope, &settings));
    }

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

    /// `resolve_enabled` expands groups (incl. `ALL`) before `unmatched_patterns` ever runs, so
    /// `--select ALL` must not itself trip the "matched no rule code" warning.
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

    /// extend-select unions on top of an explicit select rather than replacing it; extend-ignore
    /// subtracts last, after both select and extend-select are unioned in.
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

    /// Custom codes participate in select/ignore/extend-* uniformly, on top of static rules.
    #[test]
    fn resolve_enabled_includes_custom_codes_by_default_and_honors_ignore() {
        let custom = ["SLOP900", "SLOP901"];
        let all_on = resolve_enabled(&[], &[], &[], &[], &custom, false);
        assert!(all_on.contains("SLOP900") && all_on.contains("SLOP901"));

        let one_ignored = resolve_enabled(&[], &[], &["SLOP900".to_string()], &[], &custom, false);
        assert!(!one_ignored.contains("SLOP900"));
        assert!(one_ignored.contains("SLOP901"));
    }

    /// `language = "pt-BR"` gates out an English-lexicon rule while a lexicon-free rule keeps
    /// firing on the same document; the default runs both.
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

    /// `doc.html_lang` narrows `ctx.natlangs` for one HTML file, independent of the run-wide
    /// setting: SLOP032 (`natlangs: &[NatLang::En]`) is still genuinely English-only after phase
    /// 3 (unlike SLOP018's em dash or SLOP033's sentence length, both `ALL_NATLANGS` and thus
    /// unaffected by this narrowing either way), so it's the rule that demonstrates the outer
    /// `rule.natlangs ∩ ctx.natlangs` gate actually failing shut.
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

        // Default union narrows to Portuguese for this file -> SLOP032's English-only gate fails.
        assert!(!fires(
            &body("pt-BR"),
            &settings(lang::ALL_NATLANGS.to_vec())
        ));
        // Declaring English narrows to English -> the rule's own gate passes and it fires.
        assert!(fires(&body("en"), &settings(lang::ALL_NATLANGS.to_vec())));
        // Config restricted to English excludes the page's declared Portuguese, so the hint
        // can't narrow into a language the config already turned off -- the run-wide set (just
        // English) is used unchanged, and the rule still fires.
        assert!(fires(&body("pt-BR"), &settings(vec![lang::NatLang::En])));
    }

    /// End-to-end: a custom rule runs through `lint_file`'s second pass and its finding is still
    /// suppressible with a rule-scoped `ai-slop-ignore: SLOP900` comment, same as any built-in
    /// rule -- `suppress::apply` runs after both passes and only ever looks at `Diagnostic.code`.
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
