use crate::comments::{is_generated, is_leading};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::suppress::comment_body;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP061",
    name: "File name comment at the top",
    tier: Tier::B,
    langs: &[Lang::Ts, Lang::Tsx, Lang::Go],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

static SCRIPT_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[\w.@()\[\]-]+/)*[\w.@\[\]-]+\.(?:ts|tsx|js|jsx|mjs|cjs)$").unwrap()
});

static GO_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[\w.-]+/)*[\w.-]+\.go$").unwrap());

fn opens_file(line: &str) -> bool {
    let line = line.trim_start_matches('\u{feff}').trim();
    line.is_empty()
        || line.starts_with("#!")
        || line.starts_with("'use ")
        || line.starts_with("\"use ")
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(first) = ctx.comments.first() else {
        return;
    };
    if !ctx.source[..first.start_byte].lines().all(opens_file) || is_generated(ctx) {
        return;
    }
    // a longer block is a header
    if ctx
        .comments
        .get(1)
        .is_some_and(|c| c.line == first.line + 1 && !c.is_doc && is_leading(ctx, c))
    {
        return;
    }
    let body = comment_body(first.text).trim_end();
    let body = body.strip_suffix("*/").unwrap_or(body).trim_end();
    let body = body.trim_start_matches('*').trim_start();
    let name = if ctx.lang == Lang::Go {
        &GO_NAME
    } else {
        &SCRIPT_NAME
    };
    if name.is_match(body) {
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            first.line,
            first.col,
            "comment at the top of the file holds only a file name",
            "delete it; the file already has a name",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Parser;

    fn diagnostics_for(lang: Lang, src: &str) -> Vec<Diagnostic> {
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(lang)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, strings, index) = crate::context::extract(&tree, src, lang);
        let ctx = LintContext {
            display_path: "test".to_string(),
            source: src,
            index: Some(&index),
            lang,
            comments: &comments,
            strings: &strings,
            is_test_path: false,
            is_stub_file: false,
            deps: None,
            prose: None,
            image: None,
            style: None,
            natlangs: ALL_NATLANGS,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    fn assert_count(lang: Lang, count: usize, sources: &[&str]) {
        for src in sources {
            assert_eq!(diagnostics_for(lang, src).len(), count, "{src}");
        }
    }

    #[test]
    fn flags_script_names() {
        assert_count(
            Lang::Ts,
            1,
            &[
                "// utils.ts\nexport const a = 1;\n",
                "\n/* server.js */\nconst a = 1;\n",
                "#!/usr/bin/env node\n// cli.mjs\nrun();\n",
                "'use client';\n// Button.ts\nexport const a = 1;\n",
                "// utils.ts\nexport const a = 1; // ttl\n",
                "// utils.ts\n/** Adds one. */\nexport const inc = 1;\n",
                "\u{feff}// utils.ts\n\nexport const a = 1;\n",
                "/**\n * utils.ts\n */\nexport const a = 1;\n",
            ],
        );
        assert_count(
            Lang::Tsx,
            1,
            &["// app/(auth)/[id]/page.tsx\n\nexport const a = 1;\n"],
        );
    }

    #[test]
    fn flags_go_names() {
        assert_count(
            Lang::Go,
            1,
            &[
                "// main.go\npackage main\n",
                "// cmd/api/main.go\n\npackage main\n",
            ],
        );
    }

    #[test]
    fn ts_ignores_names_below_code() {
        assert_count(
            Lang::Ts,
            0,
            &["import a from 'a';\n// helpers.ts\nconst b = a;\n"],
        );
    }

    #[test]
    fn go_ignores_names_below_code() {
        assert_count(Lang::Go, 0, &["package main\n\n// helpers.go\nvar a = 1\n"]);
    }

    #[test]
    fn ts_ignores_header_blocks() {
        assert_count(
            Lang::Ts,
            0,
            &["// auth.ts\n// Copyright Example Corp.\nconst a = 1;\n"],
        );
    }

    #[test]
    fn go_ignores_header_blocks() {
        assert_count(
            Lang::Go,
            0,
            &["// auth.go\n// Copyright Example Corp.\npackage auth\n"],
        );
    }

    #[test]
    fn ts_ignores_generated_files() {
        assert_count(Lang::Ts, 0, &["// api.ts\n\n// @generated\nconst a = 1;\n"]);
    }

    #[test]
    fn go_ignores_generated_files() {
        assert_count(
            Lang::Go,
            0,
            &["// api.go\n\n// Code generated by x. DO NOT EDIT.\npackage api\n"],
        );
    }

    #[test]
    fn ts_ignores_other_text_and_extensions() {
        assert_count(
            Lang::Ts,
            0,
            &[
                "// utils.ts holds the date helpers\n",
                "// package.json\n",
                "// main.go\n",
                "/** utils.ts: date helpers */\n",
            ],
        );
    }

    #[test]
    fn go_ignores_other_text_and_extensions() {
        assert_count(
            Lang::Go,
            0,
            &["// main.go starts the server\n", "// server.js\n"],
        );
    }
}
