// thresholds fit human code only, so stays opt-in

use crate::comments::is_generated;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, Lang};
use crate::registry::RuleDef;
use crate::rules::verbosity::uniformity::coefficient_of_variation;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP045",
    name: "Mechanical uniformity (code formatting)",
    tier: Tier::C,
    // Go excluded: gofmt makes every file uniform
    langs: &[Lang::Ts, Lang::Tsx, Lang::Python, Lang::Rust],
    natlangs: lang::ALL_NATLANGS,
    default_on: false,
    path_gated: true,
    check,
};

// require both signals; either alone is noisy
const MIN_NONBLANK_LINES: usize = 60;
const MIN_BLOCKS: usize = 5;
const MIN_INDENT_DEPTHS: usize = 3;
// delimiter-only lines measure brace density, not uniformity
const MIN_CONTENT_CHARS: usize = 4;
const LINE_LENGTH_CV_THRESHOLD: f64 = 0.30;
const BLOCK_LENGTH_CV_THRESHOLD: f64 = 0.25;

// chars, not bytes: accents would inflate length
fn content_line_lengths(lines: &[&str]) -> Vec<usize> {
    lines
        .iter()
        .map(|l| l.trim().chars().count())
        .filter(|&n| n >= MIN_CONTENT_CHARS)
        .collect()
}

fn block_lengths(lines: &[&str]) -> Vec<usize> {
    let mut blocks = Vec::new();
    let mut run = 0usize;
    for line in lines {
        if line.trim().is_empty() {
            if run > 0 {
                blocks.push(run);
                run = 0;
            }
        } else {
            run += 1;
        }
    }
    if run > 0 {
        blocks.push(run);
    }
    blocks
}

fn indent_depths(lines: &[&str]) -> usize {
    let mut widths = std::collections::HashSet::new();
    for line in lines {
        if !line.trim().is_empty() {
            widths.insert(line.len() - line.trim_start().len());
        }
    }
    widths.len()
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let lines: Vec<&str> = ctx.source.lines().collect();

    // trailing whitespace means no formatter ran: gate only
    if lines.iter().any(|l| l.trim_end().len() != l.len()) {
        return;
    }
    if lines.iter().filter(|l| !l.trim().is_empty()).count() < MIN_NONBLANK_LINES {
        return;
    }
    if indent_depths(&lines) < MIN_INDENT_DEPTHS {
        return;
    }
    if is_generated(ctx) {
        return;
    }

    let blocks = block_lengths(&lines);
    if blocks.len() < MIN_BLOCKS {
        return;
    }
    let (Some(line_cv), Some(block_cv)) = (
        coefficient_of_variation(&content_line_lengths(&lines)),
        coefficient_of_variation(&blocks),
    ) else {
        return;
    };

    if line_cv < LINE_LENGTH_CV_THRESHOLD && block_cv < BLOCK_LENGTH_CV_THRESHOLD {
        out.push(Diagnostic::at(
            rule,
            ctx,
            1,
            1,
            format!(
                "formatting uniformity: line-length variation {line_cv:.3} \
                 (< {LINE_LENGTH_CV_THRESHOLD}), block-length variation {block_cv:.3} \
                 (< {BLOCK_LENGTH_CV_THRESHOLD})"
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context;
    use tree_sitter::Parser;

    fn run(lang: Lang, src: &str) -> Vec<Diagnostic> {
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

    fn uniform_rust(blocks: usize) -> String {
        (0..blocks)
            .map(|i| {
                format!(
                    "fn normalize_field{i:02}(raw: &str) -> String {{\n    \
                     let value = raw.trim().to_lowercase();\n    \
                     if value.is_empty() || value == \"-\" {{\n        \
                     return String::from(\"unnamed-field{i:02}\");\n    }}\n    \
                     value.replace(char::is_whitespace, \"-\")\n}}\n"
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn lines_of(src: &str) -> Vec<&str> {
        src.lines().collect()
    }

    #[test]
    fn content_line_lengths_ignores_delimiter_only_lines() {
        let src = "fn main() {\n    let x = 1;\n}\n";
        assert_eq!(content_line_lengths(&lines_of(src)), vec![11, 10]);
    }

    #[test]
    fn content_line_lengths_counts_chars_not_bytes() {
        assert_eq!(content_line_lengths(&["  ações"]), vec![5]);
    }

    #[test]
    fn content_line_lengths_matches_a_hand_computed_cv() {
        let cv = coefficient_of_variation(&[10, 20, 30]).unwrap();
        assert!((cv - 0.4082483).abs() < 1e-6, "got {cv}");
    }

    #[test]
    fn block_lengths_split_on_blank_runs() {
        let src = "a\nb\nc\n\nd\n\n\ne\nf\n";
        assert_eq!(block_lengths(&lines_of(src)), vec![3, 1, 2]);
    }

    #[test]
    fn block_lengths_ignores_leading_and_trailing_blanks() {
        assert_eq!(block_lengths(&lines_of("\n\na\n\n")), vec![1]);
    }

    #[test]
    fn indent_depths_counts_distinct_leading_widths() {
        let src = "a\n  b\n    c\n  d\n\n";
        assert_eq!(indent_depths(&lines_of(src)), 3);
    }

    #[test]
    fn fires_once_at_line_one_and_names_both_values() {
        let out = run(Lang::Rust, &uniform_rust(12));
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].code, "SLOP045");
        assert_eq!((out[0].line, out[0].col), (1, 1));
        assert!(
            out[0].message.contains("line-length variation"),
            "{}",
            out[0].message
        );
        assert!(
            out[0].message.contains("block-length variation"),
            "{}",
            out[0].message
        );
    }

    #[test]
    fn one_signal_alone_stays_silent() {
        let src: String = (0..13)
            .map(|i| {
                format!(
                    "fn f{i:02}() {{\n    if check() {{\n        let value = {};\n    }}\n}}\n\n",
                    "1 + ".repeat(i * 4) + "1"
                )
            })
            .collect();
        assert!(
            run(Lang::Rust, &src).is_empty(),
            "{:?}",
            run(Lang::Rust, &src)
        );
    }

    #[test]
    fn short_file_stays_silent_even_if_perfectly_uniform() {
        assert!(!run(Lang::Rust, &uniform_rust(12)).is_empty());
        assert!(run(Lang::Rust, &uniform_rust(5)).is_empty());
    }

    #[test]
    fn flat_file_stays_silent() {
        let src: String = (0..5)
            .map(|g| {
                (0..16)
                    .map(|j| format!("pub mod feature{:03};\n", g * 16 + j))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn undefined_line_variation_stays_silent() {
        let src: String = (0..5)
            .map(|_| "{\n  {\n    }\n  }\n".repeat(4))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn few_blocks_stays_silent() {
        let block =
            "fn f() {\n    if check() {\n        let value = raw.trim().to_lowercase();\n    }\n"
                .to_string()
                + &"    let other = raw.trim().to_lowercase();\n".repeat(12)
                + "}\n";
        let src = [block.clone(), block.clone(), block.clone(), block].join("\n");
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn trailing_whitespace_anywhere_stays_silent() {
        let clean = uniform_rust(12);
        assert!(
            !run(Lang::Rust, &clean).is_empty(),
            "precondition: the same body fires without trailing whitespace"
        );
        let mut with_ws = clean.clone();
        with_ws.insert_str(with_ws.find('\n').unwrap(), "   ");
        assert!(run(Lang::Rust, &with_ws).is_empty());
    }

    #[test]
    fn generated_header_stays_silent() {
        let src = format!(
            "// Code generated by protoc-gen-go. DO NOT EDIT.\n\n{}",
            uniform_rust(12)
        );
        assert!(run(Lang::Rust, &src).is_empty());
    }

    #[test]
    fn crlf_source_measures_the_same_as_lf() {
        let lf = uniform_rust(12);
        let crlf = lf.replace('\n', "\r\n");
        assert_eq!(run(Lang::Rust, &lf).len(), 1);
        assert_eq!(run(Lang::Rust, &crlf).len(), 1);
    }

    #[test]
    fn python_and_typescript_fire_on_their_own_uniform_shapes() {
        let py: String = (0..14)
            .map(|i| {
                format!(
                    "def normalize_field{i:02}(raw: str) -> str:\n    \
                     value = raw.strip().lower()\n    \
                     if len(value) == 0:\n        \
                     raise ValueError(\"field{i:02} is empty\")\n    \
                     return value.replace(\" \", \"-\")\n\n"
                )
            })
            .collect();
        assert_eq!(
            run(Lang::Python, &py).len(),
            1,
            "{:?}",
            run(Lang::Python, &py)
        );

        let ts: String = (0..12)
            .map(|i| {
                format!(
                    "export function normalizeField{i:02}(raw: string): string {{\n  \
                     const value = raw.trim().toLowerCase();\n  \
                     if (value.length === 0) {{\n    \
                     throw new Error(\"field{i:02} is empty\");\n  }}\n  \
                     return value.split(\" \").join(\"-\");\n}}\n\n"
                )
            })
            .collect();
        assert_eq!(run(Lang::Ts, &ts).len(), 1, "{:?}", run(Lang::Ts, &ts));
    }

    #[test]
    fn go_is_not_a_declared_lang() {
        assert!(!RULE.langs.contains(&Lang::Go));
    }

    #[test]
    fn rule_is_tier_c_and_opt_in() {
        assert_eq!(RULE.tier, Tier::C);
        assert!(!RULE.default_on);
        assert!(RULE.path_gated, "test files are uniform by construction");
    }
}
