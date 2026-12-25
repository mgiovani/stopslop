pub mod chromatic_glow;
pub mod cream_background;
pub mod default_font;
pub mod gradient_text;
pub mod line_pattern;
pub mod palette_sprawl;
pub mod purple_gradient;
pub mod radial_halo;
pub mod spaced_caps;
pub mod tiny_text;
pub mod violet_accent;
pub mod violet_hex;
pub mod violet_theme;

use crate::color::{colors_in, parse_hsl_triplet, Rgba};
use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::registry::RuleDef;
use crate::style::{Decl, StyleDoc};

pub(crate) const STOP_PREFIXES: [&str; 3] = ["from-", "via-", "to-"];

pub(crate) fn is_gradient_stop(u: &str) -> bool {
    STOP_PREFIXES.iter().any(|p| u.starts_with(p))
}

pub(crate) fn report(
    rule: &'static RuleDef,
    ctx: &LintContext,
    style: &StyleDoc,
    byte: usize,
    message: impl Into<String>,
    fix: &str,
    out: &mut Vec<Diagnostic>,
) {
    let (line, col) = style.line_col(byte);
    out.push(Diagnostic::at_fix(rule, ctx, line, col, message, fix));
}

pub(crate) fn is_gradient_utility(u: &str) -> bool {
    u.starts_with("bg-gradient-to-")
        || u.starts_with("bg-linear-")
        || u.starts_with("bg-radial")
        || u.starts_with("bg-conic")
        || (u.starts_with("bg-[") && u.contains("gradient("))
}

pub(crate) fn is_gradient(value: &str) -> bool {
    value.contains("gradient(")
}

pub(crate) fn unprefixed(property: &str) -> &str {
    property.strip_prefix("-webkit-").unwrap_or(property)
}

// masks shape content, they draw nothing
pub(crate) fn is_mask(d: &Decl) -> bool {
    unprefixed(&d.property).starts_with("mask")
}

pub(crate) fn is_gradient_background(d: &Decl) -> bool {
    matches!(unprefixed(&d.property), "background" | "background-image")
        && is_gradient(&d.normalized)
}

// top level only: commas inside calls stay
pub(crate) fn split_top(value: &str, is_separator: fn(char) -> bool) -> impl Iterator<Item = &str> {
    let mut depth = 0usize;
    value
        .split(move |c: char| {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0 && is_separator(c)
        })
        .map(str::trim)
        .filter(|part| !part.is_empty())
}

pub(crate) fn call_args<'v>(value: &'v str, name: &'v str) -> impl Iterator<Item = &'v str> {
    let mut from = 0;
    // resume past each call: nested ones rescan
    std::iter::from_fn(move || loop {
        let start = from + value[from..].find(name)? + name.len();
        from = start;
        let Some(rest) = value[start..].strip_prefix('(') else {
            continue;
        };
        let mut depth = 1usize;
        let end = rest.find(|c| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let args = &rest[..end.unwrap_or(rest.len())];
        from = start + 1 + args.len();
        return Some(args);
    })
}

const PX_PER_REM: f32 = 16.0;

// em reads as rem: font size is unknown
pub(crate) fn length_px(token: &str) -> Option<f32> {
    let relative = token
        .strip_suffix("rem")
        .or_else(|| token.strip_suffix("em"));
    match relative {
        Some(n) => n.parse::<f32>().ok().map(|n| n * PX_PER_REM),
        None => token.strip_suffix("px").unwrap_or(token).parse().ok(),
    }
}

pub(crate) fn token_color(value: &str) -> Option<Rgba> {
    let value = value.split('!').next().unwrap_or_default();
    parse_hsl_triplet(value).or_else(|| colors_in(value).first().copied())
}

#[cfg(test)]
pub(crate) fn diagnostics_for(
    rule: &'static crate::registry::RuleDef,
    lang: crate::lang::Lang,
    src: &str,
) -> Vec<crate::diagnostic::Diagnostic> {
    use crate::context::{extract, LintContext};
    use crate::lang::{ts_language, Lang, ALL_NATLANGS};
    use crate::prose::ProseDoc;
    use crate::style::StyleDoc;

    let doc;
    let tree;
    let (style, comments) = match lang {
        Lang::Html => {
            doc = ProseDoc::parse_html(src);
            (StyleDoc::from_html(&doc, src), Vec::new())
        }
        _ => {
            let mut p = tree_sitter::Parser::new();
            p.set_language(&ts_language(lang)).unwrap();
            tree = p.parse(src, None).unwrap();
            let (comments, strings, index) = extract(&tree, src, lang);
            let style = StyleDoc::for_code(lang, &index, src, &strings).unwrap();
            (style, comments)
        }
    };
    let ctx = LintContext {
        display_path: "t".into(),
        source: src,
        index: None,
        lang,
        comments: &comments,
        strings: &[],
        is_test_path: false,
        is_stub_file: false,
        deps: None,
        prose: None,
        image: None,
        style: Some(&style),
        natlangs: ALL_NATLANGS,
    };
    let mut out = Vec::new();
    (rule.check)(rule, &ctx, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_args_yields_outer_calls_once() {
        let args = |v| call_args(v, "f").collect::<Vec<_>>();
        assert_eq!(args("f(a, g(b)) f(c)"), ["a, g(b)", "c"]);
        assert_eq!(args("f(f(a)) f"), ["f(a)"]);
        assert_eq!(args("f(f(a"), ["f(a"]);
    }

    #[test]
    fn length_px_reads_units() {
        let cases = [("2px", 2.0), ("0.5rem", 8.0), ("1em", 16.0), ("4", 4.0)];
        for (token, px) in cases {
            assert_eq!(length_px(token), Some(px), "{token}");
        }
        assert_eq!(length_px("50%"), None);
    }
}
