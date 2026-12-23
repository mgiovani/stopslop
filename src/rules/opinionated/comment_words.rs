use crate::comments;
use crate::context::{LintContext, TextNode};
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang;
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "OPN002",
    name: "Comment over 8 words",
    tier: Tier::A,
    langs: lang::CODE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MAX_WORDS: usize = 8;
const MSG: &str = "comment runs over 8 words";
const FIX: &str = "rename or extract until the code says it; keep only a short why";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    if comments::is_generated(ctx) {
        return;
    }
    let godoc = comments::godoc_lines(ctx);
    let is_plain = |c: &TextNode| !comments::is_doc(c) && !godoc.contains(&c.line);
    for block in comments::blocks(ctx, ctx.comments, is_plain) {
        let words: usize = block
            .iter()
            .filter(|c| !comments::is_directive(c))
            .map(|c| comments::word_count(c.text))
            .sum();
        if words > MAX_WORDS
            && !comments::is_license_header(block)
            && !block.iter().any(is_required)
        {
            let (line, col) = (block[0].line, block[0].col);
            out.push(Diagnostic::at_fix(rule, ctx, line, col, MSG, FIX));
        }
    }
}

/// Tools read these: clippy wants `SAFETY:` on unsafe blocks, uv runs PEP 723 `/// script`.
fn is_required(c: &TextNode) -> bool {
    let body = comments::body_of(c.text);
    body.starts_with("SAFETY:") || body.starts_with("/// script")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::opinionated::flagged_lines;
    use crate::Lang;

    const NINE: &str = "a b c d e f g h i";

    #[test]
    fn eight_words_pass_and_nine_do_not() {
        assert!(flagged_lines(&RULE, Lang::Rust, "// a b c d e f g h\nfn f() {}\n").is_empty());
        let src = format!("fn f() {{\n    g(); // {NINE}\n}}\n");
        assert_eq!(flagged_lines(&RULE, Lang::Rust, &src), vec![2]);
    }

    #[test]
    fn consecutive_lines_count_as_one_comment() {
        let src = "x = 1\n# a b c d e\n# f g h i\ny = 2\n";
        assert_eq!(flagged_lines(&RULE, Lang::Python, src), vec![2]);
        let src = "x = 1  # a b c d e\n# f g h i\ny = 2\n";
        assert!(flagged_lines(&RULE, Lang::Python, src).is_empty());
    }

    #[test]
    fn tool_comments_exempt() {
        for body in [
            format!("eslint-disable-next-line no-console -- {NINE}"),
            format!("ai-slop-ignore: SLOP001 {NINE}"),
            format!("SAFETY: {NINE}"),
            format!("Copyright {NINE}"),
        ] {
            let src = format!("// {body}\nlet x = 1;\n");
            assert!(flagged_lines(&RULE, Lang::Ts, &src).is_empty(), "{body}");
        }
        let src = "#!/usr/bin/env python3\n# /// script\n# dependencies = [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\", \"h\"]\n# ///\n";
        assert!(flagged_lines(&RULE, Lang::Python, src).is_empty());
    }

    #[test]
    fn doc_comments_belong_to_the_docstring_rule() {
        let src = format!("/// {NINE}\nfn f() {{}}\n");
        assert!(flagged_lines(&RULE, Lang::Rust, &src).is_empty());
        let src = format!("package p\n\n// {NINE}\nfunc f() {{\n\t// {NINE}\n}}\n");
        assert_eq!(flagged_lines(&RULE, Lang::Go, &src), vec![5]);
    }
}
