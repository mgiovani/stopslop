use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, CODE_LANGS};
use crate::registry::RuleDef;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP003",
    name: "Stray markdown code fence in source",
    tier: Tier::A,
    langs: CODE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*```[A-Za-z0-9_+-]*\s*$").unwrap());

const LANGUAGE_TAGS: [&str; 16] = [
    "python",
    "python3",
    "py",
    "typescript",
    "ts",
    "tsx",
    "javascript",
    "js",
    "jsx",
    "rust",
    "rs",
    "golang",
    "go",
    "bash",
    "sh",
    "shell",
];

fn is_language_tag(line: &str) -> bool {
    // the long s folds to s
    let word = line.trim().replace('\u{17F}', "s");
    LANGUAGE_TAGS
        .iter()
        .any(|tag| word.eq_ignore_ascii_case(tag))
}

// mid-file, the same word is an identifier
fn leading_language_tag(source: &str) -> Option<(usize, &str)> {
    source
        .split('\n')
        .enumerate()
        .find(|(_, line)| !line.trim().is_empty())
        .filter(|(_, line)| is_language_tag(line))
}

// offsets and line numbers must match the original
pub(crate) fn blank_fence_lines(source: &str) -> Cow<'_, str> {
    if !source.contains("```") {
        return Cow::Borrowed(source);
    }
    let blanked = source
        .split('\n')
        .map(|line| {
            if RE.is_match(line) {
                line.chars()
                    .flat_map(|c| (0..c.len_utf8()).map(|_| ' '))
                    .collect()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<String>>()
        .join("\n");
    Cow::Owned(blanked)
}

// grammars can mis-lex a bare fence as string
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let mut byte_offset = 0usize;
    let fenced = ctx.source.contains("```");
    let lines = ctx.source.split('\n').enumerate();
    for (idx, line) in lines.take_while(|_| fenced) {
        if RE.is_match(line) {
            let indent = line.find('`').unwrap();
            let line_end = byte_offset + line.len();
            let enclosed = ctx
                .comments
                .iter()
                .chain(ctx.strings.iter())
                .any(|n| n.start_byte <= byte_offset && n.end_byte >= line_end);
            if !enclosed {
                out.push(Diagnostic::at(
                    rule,
                    ctx,
                    idx + 1,
                    indent + 1,
                    "stray markdown code fence in source file",
                ));
            }
        }
        byte_offset += line.len() + 1; // +1 for the '\n' consumed by split
    }
    if let Some((row, line)) = leading_language_tag(ctx.source) {
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            row + 1,
            line.len() - line.trim_start().len() + 1,
            "bare language tag opens the file, left over from a markdown code fence",
            "delete the line",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_bare_fence() {
        assert!(RE.is_match("```"));
        assert!(RE.is_match("```javascript"));
        assert!(RE.is_match("  ```python  "));
    }

    #[test]
    fn blanking_preserves_bytes_and_lines() {
        let src = "```ts\nlet é = 1;\n\u{a0}```\u{a0}\n```";
        let out = blank_fence_lines(src);
        assert_eq!(out.len(), src.len());
        assert_eq!(out.matches('\n').count(), src.matches('\n').count());
        assert_eq!(out.lines().nth(1), Some("let é = 1;"));
        assert!(!out.contains('`'));
    }

    #[test]
    fn blanking_borrows_when_no_fence() {
        assert!(matches!(
            blank_fence_lines("const x = `a`;"),
            Cow::Borrowed(_)
        ));
        assert_eq!(blank_fence_lines("x = 1 // ```"), "x = 1 // ```");
    }

    #[test]
    fn finds_a_language_tag_only_on_the_first_non_blank_line() {
        assert_eq!(leading_language_tag("python\nx = 1\n"), Some((0, "python")));
        assert_eq!(
            leading_language_tag("\n\nGo \r\npackage a\n"),
            Some((2, "Go \r"))
        );
        for src in [
            "",
            "\n\n",
            "f(\n    go\n)\n",
            "# python\nx = 1\n",
            "python = 1\n",
            "gopher\n",
        ] {
            assert_eq!(leading_language_tag(src), None, "{src:?}");
        }
    }

    #[test]
    fn does_not_match_prefixed_fence() {
        assert!(!RE.is_match("// ```"));
        assert!(!RE.is_match("const x = `template`;"));
    }

    #[test]
    fn every_language_tag_is_read() {
        let tags = "python python3 py typescript ts tsx javascript js jsx rust rs golang go bash sh shell \u{17F}h";
        for tag in tags.split(' ') {
            assert!(is_language_tag(tag), "{tag}");
        }
        assert!(!is_language_tag("ruby"));
    }
}
