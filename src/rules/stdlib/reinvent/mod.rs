mod email;
mod go;
mod python;
mod typescript;

use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, CODE_LANGS};
use crate::registry::RuleDef;
use crate::{lang, prose};
use email::check_email_regex;
use go::check_go;
use python::check_python;
use typescript::check_ts;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP037",
    name: "Reinvented stdlib / native platform feature",
    tier: Tier::B,
    langs: CODE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: true,
    check,
};

// Rust-specific candidates false-positive too often
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    match ctx.lang {
        Lang::Ts | Lang::Tsx => check_ts(rule, ctx, out),
        Lang::Python => check_python(rule, ctx, out),
        Lang::Go => check_go(rule, ctx, out),
        Lang::Rust => {}
        Lang::Md | Lang::Mdx | Lang::Txt | Lang::Rst | Lang::Html | Lang::Css | Lang::Image => {} // rule.langs excludes prose, css and images; never reached
    }
    check_email_regex(rule, ctx, out);
}

// binary search: rescanning per match is quadratic
fn byte_pos(source: &str, line_starts: &[usize], byte: usize) -> (usize, usize) {
    let line = line_starts.partition_point(|&start| start <= byte);
    let col = source[line_starts[line - 1]..byte].chars().count() + 1;
    (line, col)
}

fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(source.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

// strings nest inside templates, so merge spans
fn masked_spans(ctx: &LintContext) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = ctx
        .comments
        .iter()
        .chain(ctx.strings.iter())
        .map(|n| (n.start_byte, n.end_byte))
        .collect();
    spans.sort_unstable_by_key(|&(s, _)| s);
    prose::merge_overlapping(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context;
    use tree_sitter::Parser;

    fn email_pattern() -> String {
        let at = '@';
        format!("[^\\s{at}]+{at}[^\\s{at}]+")
    }

    fn lint(lang: Lang, src: &str) -> Vec<Diagnostic> {
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(lang)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, strings, index) = context::extract(&tree, src, lang);
        let ctx = LintContext {
            display_path: "t".into(),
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
            natlangs: crate::lang::ALL_NATLANGS,
        };
        let mut out = Vec::new();
        check(&RULE, &ctx, &mut out);
        out
    }

    #[test]
    fn in_span_matches_the_linear_scan_for_every_byte() {
        let src =
            "// lead\nconst a = `outer ${ 'inner' } tail`;\nconst b = \"plain\"; /* trail */\n";
        let mut p = Parser::new();
        p.set_language(&crate::lang::ts_language(Lang::Ts)).unwrap();
        let tree = p.parse(src, None).unwrap();
        let (comments, strings, index) = context::extract(&tree, src, Lang::Ts);
        let ctx = LintContext {
            display_path: "t".into(),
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
            natlangs: crate::lang::ALL_NATLANGS,
        };
        let spans = masked_spans(&ctx);
        assert!(
            spans.windows(2).all(|w| w[0].1 <= w[1].0),
            "merged spans must be disjoint"
        );
        for byte in 0..=src.len() {
            assert_eq!(
                prose::span_contains(&spans, byte),
                ctx.in_comment_or_string(byte),
                "byte {byte}"
            );
        }
    }

    // --- TS ---

    #[test]
    fn ts_json_clone_flagged() {
        let src = "const b = JSON.parse(JSON.stringify(a));\n";
        assert_eq!(lint(Lang::Ts, src).len(), 1);
    }

    #[test]
    fn ts_positions_count_chars_after_multibyte_text_and_on_the_last_line() {
        let src = "// café — notes\nconst b = JSON.parse(JSON.stringify(a));\nconst id = Math.random().toString(36);";
        let found = lint(Lang::Ts, src);
        let positions: Vec<(usize, usize)> = found.iter().map(|d| (d.line, d.col)).collect();
        assert_eq!(positions, vec![(2, 11), (3, 12)]);
    }

    #[test]
    fn ts_structured_clone_clean() {
        assert_eq!(lint(Lang::Ts, "const b = structuredClone(a);\n").len(), 0);
    }

    #[test]
    fn ts_random_id_flagged() {
        let src = "const id = Math.random().toString(36);\n";
        assert_eq!(lint(Lang::Ts, src).len(), 1);
    }

    #[test]
    fn ts_random_uuid_clean() {
        assert_eq!(lint(Lang::Ts, "const id = crypto.randomUUID();\n").len(), 0);
    }

    #[test]
    fn ts_query_split_flagged() {
        let src = "const parts = search.split('&');\nconst kv = parts[0].split('=');\n";
        assert_eq!(lint(Lang::Ts, src).len(), 1);
    }

    #[test]
    fn ts_url_search_params_clean() {
        assert_eq!(
            lint(Lang::Ts, "const p = new URLSearchParams(search);\n").len(),
            0
        );
    }

    #[test]
    fn ts_left_pad_flagged() {
        let src = "while (str.length < width) { str = '0' + str; }\n";
        assert_eq!(lint(Lang::Ts, src).len(), 1);
    }

    #[test]
    fn ts_pad_start_clean() {
        assert_eq!(
            lint(Lang::Ts, "const s = str.padStart(width, '0');\n").len(),
            0
        );
    }

    #[test]
    fn ts_sleep_promise_flagged() {
        let src = "const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));\n";
        assert_eq!(lint(Lang::Ts, src).len(), 1);
    }

    #[test]
    fn ts_promise_without_settimeout_clean() {
        let src = "const p = new Promise((resolve, reject) => { doWork(resolve, reject); });\n";
        assert_eq!(lint(Lang::Ts, src).len(), 0);
    }

    #[test]
    fn ts_email_regex_literal_flagged() {
        let src = format!(
            "const re = /^{}$/;\n",
            ["[A-Za-z0-9._%+-]+", "[A-Za-z0-9.-]+"].join("@")
        );
        assert_eq!(lint(Lang::Ts, &src).len(), 1);
    }

    #[test]
    fn ts_comment_mention_not_flagged() {
        let src = "// avoid JSON.parse(JSON.stringify(x)) for cloning\n";
        assert_eq!(lint(Lang::Ts, src).len(), 0);
    }

    // --- Python ---

    #[test]
    fn python_range_len_flagged() {
        let src = "def f(xs):\n    for i in range(len(xs)):\n        print(xs[i])\n";
        assert_eq!(lint(Lang::Python, src).len(), 1);
    }

    #[test]
    fn python_enumerate_clean() {
        let src = "def f(xs):\n    for i, x in enumerate(xs):\n        print(i, x)\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_open_read_chain_flagged() {
        assert_eq!(lint(Lang::Python, "data = open('f.txt').read()\n").len(), 1);
    }

    #[test]
    fn python_with_open_clean() {
        let src = "with open('f.txt') as fh:\n    data = fh.read()\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_deepcopy_def_flagged() {
        let src = "def deep_copy(obj):\n    return obj\n";
        assert_eq!(lint(Lang::Python, src).len(), 1);
    }

    #[test]
    fn python_copy_deepcopy_clean() {
        let src = "import copy\ndef f(obj):\n    return copy.deepcopy(obj)\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_defaultdict_guard_flagged() {
        let src = "def f(groups, k):\n    if k not in groups:\n        groups[k] = []\n";
        assert_eq!(lint(Lang::Python, src).len(), 1);
    }

    #[test]
    fn python_defaultdict_clean() {
        let src = "from collections import defaultdict\ndef f():\n    groups = defaultdict(list)\n";
        assert_eq!(lint(Lang::Python, src).len(), 0);
    }

    #[test]
    fn python_email_regex_string_flagged() {
        let src = format!(
            "import re\nPATTERN = re.compile(r\"{}\")\n",
            email_pattern()
        );
        assert_eq!(lint(Lang::Python, &src).len(), 1);
    }

    #[test]
    fn python_docstring_example_not_flagged() {
        let src = format!(
            "def f():\n    \"\"\"Matches {} for docs only.\"\"\"\n    pass\n",
            email_pattern()
        );
        assert_eq!(lint(Lang::Python, &src).len(), 0);
    }

    // --- Go ---

    #[test]
    fn go_ioutil_readfile_flagged() {
        let src = "package main\nimport \"io/ioutil\"\nfunc f() {\n\tioutil.ReadFile(\"x\")\n}\n";
        assert_eq!(lint(Lang::Go, src).len(), 1);
    }

    #[test]
    fn go_os_readfile_clean() {
        let src = "package main\nimport \"os\"\nfunc f() {\n\tos.ReadFile(\"x\")\n}\n";
        assert_eq!(lint(Lang::Go, src).len(), 0);
    }

    // --- Rust: only the shared email-regex pattern applies ---

    #[test]
    fn rust_email_regex_string_flagged() {
        let src = format!(
            "fn f() {{ Regex::new(r\"{}\").unwrap(); }}",
            email_pattern()
        );
        assert_eq!(lint(Lang::Rust, &src).len(), 1);
    }

    #[test]
    fn rust_unrelated_regex_clean() {
        let src = r#"fn f() { Regex::new(r"^\d{3}-\d{4}$").unwrap(); }"#;
        assert_eq!(lint(Lang::Rust, src).len(), 0);
    }
}
