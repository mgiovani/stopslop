use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{self, PROSE_LANGS};
use crate::prose::ProseDoc;
use crate::registry::RuleDef;
use std::collections::HashMap;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP018",
    name: "Mid-prose em/en dash",
    tier: Tier::B,
    langs: PROSE_LANGS,
    natlangs: lang::ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const FIX: &str = "rewrite the sentence, or use a comma, colon, or parentheses";

// ASCII double hyphen is how RST authors type
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    let mut block_initial = HashMap::new();

    // merge in byte order: the memo assumes it
    let mut dashes: Vec<(usize, char)> = doc
        .masked
        .char_indices()
        .filter(|&(_, ch)| matches!(ch, '\u{2014}' | '\u{2013}'))
        .chain(
            doc.entities
                .iter()
                .copied()
                .filter(|&(_, ch)| ch == '\u{2014}'),
        )
        .collect();
    dashes.sort_unstable_by_key(|&(byte, _)| byte);
    for (byte, ch) in dashes {
        if ch == '\u{2013}' && digit_flanked(&doc.masked, byte, ch) {
            continue;
        }
        if doc.in_frontmatter(byte) || is_block_initial(doc, byte, &mut block_initial) {
            continue;
        }
        let (line, col) = doc.line_col(byte);
        out.push(Diagnostic::at_fix(
            rule,
            ctx,
            line,
            col,
            "em/en dash in prose; rewrite the sentence",
            FIX,
        ));
    }
}

fn digit_flanked(masked: &str, byte: usize, ch: char) -> bool {
    let mut before = &masked[..byte];
    let mut after = &masked[byte + ch.len_utf8()..];
    if let (Some(b), Some(a)) = (before.strip_suffix(' '), after.strip_prefix(' ')) {
        before = b;
        after = a;
    }
    matches!(before.chars().next_back(), Some(c) if c.is_ascii_digit())
        && matches!(after.chars().next(), Some(c) if c.is_ascii_digit())
}

// memo avoids quadratic walk-back on dialogue runs
fn is_block_initial(doc: &ProseDoc, byte: usize, memo: &mut HashMap<usize, bool>) -> bool {
    let verdict = doc.block_initial(byte) || walk_back(doc, byte, memo);
    memo.insert(byte, verdict);
    verdict
}

fn walk_back(doc: &ProseDoc, byte: usize, memo: &HashMap<usize, bool>) -> bool {
    let masked = &doc.masked;
    let mut byte = byte;
    loop {
        let line_start = doc.line_span(byte).0;
        let prefix = &masked[line_start..byte];
        if !prefix
            .trim_start_matches(|c: char| c.is_whitespace() || c == '>')
            .is_empty()
        {
            return false;
        }
        if prefix.contains('>') {
            return true; // attribution inside a blockquote
        }
        let Some(before) = masked[..line_start].strip_suffix('\n') else {
            return true; // first line of the document
        };
        let prev_start = before.rfind('\n').map_or(0, |i| i + 1);
        if doc.in_frontmatter(prev_start) {
            return true;
        }
        let prev_line = &before[prev_start..];
        let prev = prev_line.trim();
        if prev.is_empty() || prev.starts_with('>') {
            return true;
        }
        // loop, not recursion: long runs would overflow
        match dash_start_byte(doc, prev_line, prev_start) {
            Some(prev_dash_byte) => match memo.get(&prev_dash_byte) {
                Some(&decided) => return decided,
                None => byte = prev_dash_byte,
            },
            None => return false,
        }
    }
}

fn dash_start_byte(doc: &ProseDoc, line: &str, line_offset: usize) -> Option<usize> {
    let stripped = line.trim_start_matches(|c: char| c.is_whitespace() || c == '>');
    let lead = line.len() - stripped.len();
    if stripped.starts_with('\u{2014}')
        || stripped.starts_with('\u{2013}')
        || stripped.starts_with("--")
    {
        return Some(line_offset + lead);
    }
    // an opening mdash entity is blank in masked
    doc.entities
        .iter()
        .filter(|&&(_, ch)| ch == '\u{2014}')
        .map(|&(byte, _)| byte)
        .find(|byte| (line_offset..line_offset + lead).contains(byte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::prose::ProseDoc;

    fn diagnostics_for(src: &str) -> Vec<Diagnostic> {
        diagnostics_in(ProseDoc::parse(src), src, Lang::Md)
    }

    fn diagnostics_for_html(src: &str) -> Vec<Diagnostic> {
        diagnostics_in(ProseDoc::parse_html(src), src, Lang::Html)
    }

    fn diagnostics_in<'a>(doc: ProseDoc<'a>, src: &'a str, lang: Lang) -> Vec<Diagnostic> {
        let ctx = LintContext {
            display_path: "test.md".to_string(),
            source: src,
            index: None,
            lang,
            comments: &doc.comments,
            strings: &[],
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
    fn html_entity_dash_run_extends_the_attribution_exemption() {
        let src = "<p>Quote.</p>\n\n<p>&mdash; Wilde,\n&mdash; Irish playwright</p>\n";
        assert!(diagnostics_for_html(src).is_empty());
    }

    #[test]
    fn html_entity_em_dash_counts_and_keeps_the_attribution_exemption() {
        let diags = diagnostics_for_html("<p>a &mdash; b &#8212; c</p>\n<p>&mdash; Author</p>\n");
        assert_eq!(diags.len(), 2);
        assert!(diags.iter().all(|d| d.line == 1));
        assert!(diagnostics_for_html("<p>pages 1&ndash;5</p>\n").is_empty());
    }

    #[test]
    fn html_block_opening_dash_is_attribution() {
        assert!(diagnostics_for_html("<p>Quote.</p>\n<p>\u{2014} Author</p>\n").is_empty());
        assert_eq!(diagnostics_for_html("<p>a \u{2014} b</p>\n").len(), 1);
    }

    #[test]
    fn flags_tight_mid_sentence_dash() {
        let diags = diagnostics_for("The build pipeline\u{2014}stays simple across releases.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP018");
    }

    #[test]
    fn flags_spaced_mid_sentence_dash() {
        let diags = diagnostics_for("Deploys went smoothly \u{2014} no surprises this week.\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn allows_ascii_double_hyphen() {
        assert!(diagnostics_for("Deploys went smoothly -- no surprises.\n").is_empty());
        assert!(diagnostics_for("The build--stays simple.\n").is_empty());
    }

    #[test]
    fn flags_dash_in_heading() {
        let diags = diagnostics_for("# Release Notes \u{2014} Now Faster\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn flags_single_occurrence_no_density_floor() {
        let diags = diagnostics_for(
            "This document is otherwise ordinary and reasonably long, but one clause here\u{2014}right here\u{2014}breaks the flow.\n",
        );
        assert!(!diags.is_empty());
    }

    #[test]
    fn allows_line_initial_attribution() {
        let diags = diagnostics_for("\u{2014} Oscar Wilde\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn allows_blockquote_attribution() {
        let diags = diagnostics_for("> \u{2014} Oscar Wilde\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn allows_attribution_after_blank_line() {
        let diags = diagnostics_for("> A quoted line of prose.\n\n\u{2014} Oscar Wilde\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn allows_attribution_on_blockquote_lazy_continuation_line() {
        let diags = diagnostics_for("> A quoted line of prose.\n\u{2014} Oscar Wilde\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn allows_attribution_on_first_body_line_after_frontmatter() {
        let diags = diagnostics_for("---\ntitle: Report\n---\n\u{2014} Oscar Wilde\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn allows_attribution_after_whitespace_only_blank_line() {
        let diags = diagnostics_for("Body text sits above the quote.\n   \n\u{2014} Oscar Wilde\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn flags_dash_starting_a_wrapped_continuation_line() {
        let diags = diagnostics_for("a \u{2014} b\n      \u{2014} c\n\u{2014} d\n");
        assert_eq!(diags.len(), 3);
        assert_eq!((diags[0].line, diags[0].col), (1, 3));
        assert_eq!((diags[1].line, diags[1].col), (2, 7));
        assert_eq!((diags[2].line, diags[2].col), (3, 1));
    }

    #[test]
    fn flags_dash_at_column_one_of_a_continuation_line() {
        let diags = diagnostics_for(
            "The release went out on schedule and the rollout was uneventful\n\u{2014} apart from one flaky test.\n",
        );
        assert_eq!(diags.len(), 1);
        assert_eq!((diags[0].line, diags[0].col), (2, 1));
    }

    #[test]
    fn flags_dash_on_list_item_continuation_line() {
        let diags = diagnostics_for(
            "- The first bullet runs long enough to wrap onto a second line\n  \u{2014} which continues it.\n",
        );
        assert_eq!(diags.len(), 1);
        assert_eq!((diags[0].line, diags[0].col), (2, 3));
    }

    #[test]
    fn allows_horizontal_rule_and_hyphens() {
        let src = "Body text.\n\n---\n\nMore body text, using a hyphen-range like 10-20 items.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn skips_frontmatter() {
        let src = "---\ntitle: Report \u{2014} Q3\n---\n\nBody text with no dash issue here.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn skips_dashes_inside_code_fence() {
        let src = "Body text.\n```\nword\u{2014}word \u{2014} word\n```\nMore body text here now today.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn skips_inline_code_dash() {
        let diags = diagnostics_for("Inline code stays silent: `a\u{2014}b`.\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn each_occurrence_on_a_line_gets_its_own_diagnostic() {
        let diags = diagnostics_for("One\u{2014}two\u{2014}three mid-sentence dashes here.\n");
        assert_eq!(diags.len(), 2);
    }

    #[test]
    fn diagnostic_carries_a_fix_hint() {
        let diags = diagnostics_for("Deploys went smoothly \u{2014} no surprises this week.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("rewrite the sentence, or use a comma, colon, or parentheses")
        );
    }

    #[test]
    fn flags_mid_sentence_en_dash() {
        let diags = diagnostics_for("The plan changed \u{2013} nobody expected that.\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP018");
    }

    #[test]
    fn allows_en_dash_numeric_range() {
        let src = "Latency dropped from 120\u{2013}140ms to 95\u{2013}110ms this week.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn allows_spaced_en_dash_numeric_range() {
        let src = "| Hashtags | 3 \u{2013} 5 |\n\nPost 2 \u{2013} 3 times a week.\n";
        assert!(diagnostics_for(src).is_empty());
    }

    #[test]
    fn flags_en_dash_with_lopsided_spacing_between_digits() {
        let diags = diagnostics_for("Hired in 2024 \u{2013}5 people joined the team.\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn flags_spaced_em_dash_between_digits() {
        let diags = diagnostics_for("We shipped 3 \u{2014} 5 of them broke.\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn flags_en_dash_with_one_digit_and_one_word_neighbor() {
        let diags = diagnostics_for("See page 5\u{2013}onward for the rest of the appendix.\n");
        assert_eq!(diags.len(), 1);
    }

    #[test]
    fn allows_en_dash_block_initial_attribution() {
        let diags = diagnostics_for("\u{2013} Oscar Wilde\n");
        assert!(diags.is_empty());
    }

    #[test]
    fn allows_dialogue_run_but_flags_its_mid_line_dash() {
        let src = "\u{2014} Voc\u{ea} viu?\n\u{2014} Vi. \u{2014} respondeu ela.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!((diags[0].line, diags[0].col), (2, 7));
    }

    #[test]
    fn allows_dialogue_runs_of_any_length_in_any_dash_form() {
        assert!(diagnostics_for("\u{2014} Oi.\n\u{2014} Tudo bem?\n\u{2014} Tudo.\n").is_empty());
        assert!(diagnostics_for("-- Oi.\n\u{2014} Tudo bem?\n").is_empty());
        assert!(diagnostics_for("> \u{2014} Oi.\n> \u{2014} Tudo bem?\n").is_empty());
    }

    #[test]
    fn wrapped_dash_line_does_not_launder_the_dash_line_below_it() {
        let src = "Prose that wraps right here\n\u{2014} continued\n\u{2014} and again\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 2);
        assert_eq!((diags[0].line, diags[1].line), (2, 3));
    }

    #[test]
    fn flags_wrapped_dash_line_under_a_non_dash_opening_line() {
        let src = "The rollout finished cleanly and every check passed without issue at all\n\u{2014} except for one flaky integration test.\n";
        let diags = diagnostics_for(src);
        assert_eq!(diags.len(), 1);
        assert_eq!((diags[0].line, diags[0].col), (2, 1));
    }
}
