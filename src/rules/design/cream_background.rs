use super::{is_gradient, report, split_top, token_color};
use crate::color::Rgba;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Decl;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP064",
    name: "Cream page background",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_CHANNEL: u8 = 209;
const MIN_WARMTH: u8 = 6;
const PAGE: [&str; 3] = ["body", "html", ":root"];
const FIX: &str = "use white or a brand-specific background";

// .light.x is the theme, .lightbox is not
static THEME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?:body|html|:root|:host|\.light|\.theme)(?:[.\[:(]|$)|\[data-(?:theme|mode)[\]=~|^$*\s])",
    )
    .unwrap()
});

fn is_theme(selector: &str) -> bool {
    let combinator = |c: char| c.is_whitespace() || matches!(c, '>' | '+' | '~');
    split_top(selector, combinator).all(|compound| THEME.is_match(compound))
}

fn is_page_background(d: &Decl) -> bool {
    let selector = d.selector.to_ascii_lowercase();
    let mut selectors = split_top(&selector, |c| c == ',');
    match &*d.property {
        // components have a --background of their own
        "--background" | "--color-background" => selector.is_empty() || selectors.any(is_theme),
        "background" | "background-color" => selectors.any(|s| PAGE.contains(&s)),
        _ => false,
    }
}

fn is_cream(c: Rgba) -> bool {
    c.a >= 0.9 && c.b >= MIN_CHANNEL && c.r >= c.g && c.g >= c.b && c.r - c.b >= MIN_WARMTH
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in &style.decls {
        let computed = is_gradient(&d.normalized) || d.normalized.contains("color-mix(");
        let cream = !computed && token_color(&d.normalized).is_some_and(is_cream);
        if cream && is_page_background(d) {
            let message = format!(
                "{}: {} is the cream page background generated pages default to",
                d.property, d.value
            );
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::diagnostics_for as run;
    use super::*;

    fn css(src: &str) -> usize {
        run(&RULE, Lang::Css, src).len()
    }

    #[test]
    fn reads_page_selectors_and_background_tokens() {
        for src in [
            "body { background: #faf7f2; }",
            "html, .x { background-color: rgb(245 240 230); }",
            ":root { --background: 36 33% 96%; }",
            "[data-theme=light], .x { --background: #faf7f2; }",
            ".light { --background: #faf7f2; }",
            ".theme { --background: #faf7f2; }",
            ":host { --background: #faf7f2; }",
            ":host(.a) { --background: #faf7f2; }",
            ".light.x { --background: #faf7f2; }",
            "[data-mode=light] { --background: #faf7f2; }",
            ":root[data-theme='soft light'] { --background: #faf7f2; }",
            ":root:not(.dark *, .dim) { --background: #faf7f2; }",
            "html[data-theme=light] > body { --background: #faf7f2; }",
            "body { @media print { background: #faf7f2; } }",
            "BODY { background: #FAF7F2; }",
            ":root { --background: 36 33% 96% !important; }",
            "body { background: /* old: #222 */ #faf7f2; }",
            "@theme { --color-background: oklch(0.975 0.012 80); }",
            "@media print { body { background: #fdf8f0; } }",
        ] {
            assert_eq!(css(src), 1, "{src}");
        }
    }

    #[test]
    fn leaves_components_and_other_tokens_alone() {
        for src in [
            ".card { background: #faf7f2; }",
            "body .note { background: #faf7f2; }",
            ":root { --cream: #faf7f2; --card: #faf7f2; }",
            "body { color: #faf7f2; }",
            "ion-button { --background: #faf7f2; }",
            ".card { --background: #faf7f2; }",
            ".lightbox { --background: #faf7f2; }",
            ".theme-card { --background: #faf7f2; }",
            "body .card { --background: #faf7f2; }",
            "[data-theme=light] .chip { --background: #faf7f2; }",
            "[data-theme=light]>.chip { --background: #faf7f2; }",
            "[data-theme-preview] { --background: #faf7f2; }",
            "[data-model] { --background: #faf7f2; }",
            "[data-slot=button] { --background: #faf7f2; }",
            ".card { @media (min-width: 1px) { --background: #faf7f2; } }",
        ] {
            assert_eq!(css(src), 0, "{src}");
        }
    }

    #[test]
    fn pins_every_colour_bound() {
        let page = |c: &str| css(&format!("body {{ background: {c}; }}"));
        for hit in ["rgb(215, 212, 209)", "#fff0d1"] {
            assert_eq!(page(hit), 1, "{hit}");
        }
        for miss in [
            "#ffffff",
            "#f5f5f5",
            "rgb(214, 212, 209)",
            "rgb(214, 210, 208)",
            "rgb(250, 240, 201)",
            "rgb(240, 245, 230)",
            "rgb(250, 230, 240)",
            "rgba(250, 247, 242, 0.5)",
            "linear-gradient(#faf7f2, #fff)",
            "color-mix(in srgb, #faf7f2 20%, #111)",
            "/* #faf7f2 */ #000",
        ] {
            assert_eq!(page(miss), 0, "{miss}");
        }
    }

    #[test]
    fn flags_a_style_element_in_html() {
        let src = "<style>body { background: #faf7f2; }</style>\n";
        assert_eq!(run(&RULE, Lang::Html, src).len(), 1);
        let src = "<ion-button style=\"--background: #faf7f2\">x</ion-button>\n";
        assert!(run(&RULE, Lang::Html, src).is_empty());
    }
}
