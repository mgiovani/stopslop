use super::{report, split_top, unprefixed};
use crate::color::{colors_in, Rgba};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP065",
    name: "Chromatic glow",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_BLUR_PX: f32 = 4.0;
const MIN_CHROMA: u8 = 30;
// darker tints are elevation shadows
const MIN_BRIGHTNESS: u8 = 128;
const MIN_STRENGTH: f32 = 3.0;
const FIX: &str = "use a neutral shadow or a border";

fn length_px(token: &str) -> Option<f32> {
    let (number, scale) = if let Some(n) = token.strip_suffix("rem") {
        (n, 16.0)
    } else if let Some(n) = token.strip_suffix("em") {
        (n, 16.0)
    } else {
        (token.strip_suffix("px").unwrap_or(token), 1.0)
    };
    number.parse::<f32>().ok().map(|n| n * scale)
}

fn is_vivid(c: Rgba) -> bool {
    let brightest = c.r.max(c.g).max(c.b);
    brightest >= MIN_BRIGHTNESS && brightest - c.r.min(c.g).min(c.b) >= MIN_CHROMA
}

fn is_glow(shadow: &str) -> bool {
    let Some(&color) = colors_in(shadow).first() else {
        return false;
    };
    // an unknown length shifts blur and spread
    if shadow.contains("var(") || shadow.contains("calc(") {
        return false;
    }
    let blur = split_top(shadow, char::is_whitespace)
        .filter_map(length_px)
        .nth(2);
    blur.is_some_and(|b| b > MIN_BLUR_PX && b * color.a >= MIN_STRENGTH) && is_vivid(color)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks() {
        let glow = block.iter().find(|d| {
            matches!(unprefixed(&d.property), "box-shadow" | "text-shadow")
                // focus rings are an accessibility affordance
                && !d.selector.contains(":focus")
                && split_top(d.value, |c| c == ',').any(is_glow)
        });
        if let Some(d) = glow {
            let message = format!("{}: {} is a colored glow", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::diagnostics_for as run;
    use super::*;

    fn css(shadow: &str) -> usize {
        run(&RULE, Lang::Css, &format!(".a {{ box-shadow: {shadow}; }}")).len()
    }

    #[test]
    fn reads_offsets_units_layers_and_text_shadow() {
        for hit in [
            "0 0 20px #7c3aed",
            "0 6px 20px rgba(122, 56, 232, 0.3)",
            "0 0 2em #646cffaa",
            "inset 0 0 1rem 2px hsla(38, 60%, 58%, 0.4)",
            "0 1px 2px #000, 0 0 12px #0ff",
        ] {
            assert_eq!(css(hit), 1, "{hit}");
        }
        for src in [
            "h1 { text-shadow: 0 0 10px rgba(102, 178, 255, 0.5); }",
            "a { -webkit-box-shadow: 0 0 20px #7c3aed; }",
        ] {
            assert_eq!(run(&RULE, Lang::Css, src).len(), 1, "{src}");
        }
    }

    #[test]
    fn pins_blur_chroma_and_alpha() {
        assert_eq!(css("0 0 5px #7c3aed"), 1);
        assert_eq!(css("0 0 4px #7c3aed"), 0);
        assert_eq!(css("0 0 20px rgb(100, 100, 130)"), 1);
        assert_eq!(css("0 0 20px rgb(100, 100, 129)"), 0);
        assert_eq!(css("0 0 20px rgb(50, 50, 128)"), 1);
        assert_eq!(css("0 0 20px rgb(50, 50, 127)"), 0);
        assert_eq!(css("var(--inset) 0 0 6px #7c3aed"), 0);
        assert_eq!(css("0 0 20px /* #7c3aed */ #000"), 0);
        assert_eq!(css("0 0 20px rgba(122, 56, 232, 0.15)"), 1);
        assert_eq!(css("0 0 20px rgba(122, 56, 232, 0.14)"), 0);
        assert_eq!(css("0 10px 30px rgba(0, 0, 0, 0.5)"), 0);
        assert_eq!(css("0 0 0 6px #7c3aed"), 0);
        assert_eq!(css("20px 20px #7c3aed"), 0);
        assert_eq!(css("0 0 20px var(--glow)"), 0);
    }

    #[test]
    fn focus_rings_and_other_properties_stay_quiet() {
        for src in [
            "input:focus { box-shadow: 0 0 8px #66afe9; }",
            "a:focus-visible { box-shadow: 0 0 8px #66afe9; }",
            "a { filter: drop-shadow(0 0 2em #646cff); }",
            ":root { --glow: 0 0 20px #646cff; }",
        ] {
            assert!(run(&RULE, Lang::Css, src).is_empty(), "{src}");
        }
    }

    #[test]
    fn flags_a_style_attribute_in_html() {
        let src = "<p style=\"box-shadow: 0 0 20px #7c3aed\">x</p>\n";
        assert_eq!(run(&RULE, Lang::Html, src).len(), 1);
    }
}
