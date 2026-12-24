use super::report;
use crate::color::{colors_in, parse_hsl_triplet, Rgba};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Decl;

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
const THEME: [&str; 7] = [
    "body", "html", ":root", ":host", ".light", ".theme", "[data-",
];
const FIX: &str = "use white or a brand-specific background";

fn is_page_background(d: &Decl) -> bool {
    match &*d.property {
        // components have a --background of their own
        "--background" | "--color-background" => d
            .selector
            .split(',')
            .any(|s| s.is_empty() || THEME.iter().any(|t| s.trim().starts_with(t))),
        "background" | "background-color" => {
            d.selector.split(',').any(|s| PAGE.contains(&s.trim()))
        }
        _ => false,
    }
}

fn is_cream(c: Rgba) -> bool {
    c.a >= 0.9 && c.b >= MIN_CHANNEL && c.r >= c.g && c.g >= c.b && c.r - c.b >= MIN_WARMTH
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in style.decls.iter().filter(|d| is_page_background(d)) {
        let color = parse_hsl_triplet(d.value).or_else(|| colors_in(d.value).first().copied());
        let computed = d.value.contains("gradient(") || d.value.contains("color-mix(");
        if !computed && color.is_some_and(is_cream) {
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
    }
}
