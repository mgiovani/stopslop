mod convert;
mod parse;

pub use convert::hsl;
pub use parse::parse_hsl_triplet;

use parse::{function_args, parse_hex, parse_hsl, parse_oklab, parse_oklch, parse_rgb};
use regex::Regex;
use std::ops::RangeInclusive;
use std::sync::LazyLock;

pub const MIN_SATURATION: f32 = 0.35;
pub const VIOLET_HUE: RangeInclusive<f32> = 248.0..=285.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

const NAMED: &[(&str, [u8; 3])] = &[
    ("black", [0, 0, 0]),
    ("white", [255, 255, 255]),
    ("red", [255, 0, 0]),
    ("green", [0, 128, 0]),
    ("blue", [0, 0, 255]),
    ("purple", [128, 0, 128]),
    ("violet", [238, 130, 238]),
    ("indigo", [75, 0, 130]),
    ("magenta", [255, 0, 255]),
    ("fuchsia", [255, 0, 255]),
    ("cyan", [0, 255, 255]),
    ("aqua", [0, 255, 255]),
    ("pink", [255, 192, 203]),
    ("orange", [255, 165, 0]),
    ("yellow", [255, 255, 0]),
    ("gray", [128, 128, 128]),
    ("grey", [128, 128, 128]),
];

static COLOR_RE: LazyLock<Regex> = LazyLock::new(|| {
    let names = NAMED.iter().map(|(n, _)| *n).collect::<Vec<_>>().join("|");
    Regex::new(&format!(
        r"(?i-u)#[0-9a-f]{{8}}(?-u:\b)|#[0-9a-f]{{6}}(?-u:\b)|#[0-9a-f]{{3,4}}(?-u:\b)|(?-u:\b)(?:rgba?|hsla?|oklch|oklab)\((?u:[^()]*)\)|(?-u:\b)(?:{names}|transparent)(?-u:\b)"
    ))
    .unwrap()
});

pub fn parse(token: &str) -> Option<Rgba> {
    let t = token.trim().to_ascii_lowercase();
    if let Some(hex) = t.strip_prefix('#') {
        return parse_hex(hex);
    }
    if t == "transparent" {
        return Some(Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0.0,
        });
    }
    if let Some(args) = function_args(&t, &["rgba", "rgb"]) {
        return parse_rgb(args);
    }
    if let Some(args) = function_args(&t, &["hsla", "hsl"]) {
        return parse_hsl(args);
    }
    if let Some(args) = function_args(&t, &["oklch"]) {
        return parse_oklch(args);
    }
    if let Some(args) = function_args(&t, &["oklab"]) {
        return parse_oklab(args);
    }
    NAMED
        .iter()
        .find(|(n, _)| *n == t)
        .map(|&(_, [r, g, b])| Rgba { r, g, b, a: 1.0 })
}

// bounds keep hex and oklch() stops agreeing
pub fn is_violet(c: Rgba) -> bool {
    let (h, s, _) = hsl(c);
    s >= MIN_SATURATION && VIOLET_HUE.contains(&h)
}

pub fn colors_in(value: &str) -> Vec<Rgba> {
    let opaque = opaque_spans(value);
    COLOR_RE
        .find_iter(value)
        .filter(|m| !opaque.iter().any(|&(s, e)| m.start() >= s && m.start() < e))
        .filter(|m| m.as_str().starts_with('#') || is_standalone(value, m.start(), m.end()))
        .filter_map(|m| parse(m.as_str()))
        .collect()
}

fn is_standalone(value: &str, start: usize, end: usize) -> bool {
    let glue = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/');
    !value[..start].chars().next_back().is_some_and(glue)
        && !value[end..].chars().next().is_some_and(glue)
}

fn opaque_spans(value: &str) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = value
        .match_indices("/*")
        .map(|(at, _)| {
            let end = value[at..].find("*/").map_or(value.len(), |e| at + e + 2);
            (at, end)
        })
        .collect();
    for opener in ["var(", "url("] {
        let mut from = 0;
        while let Some(at) = value[from..].find(opener) {
            let start = from + at;
            let mut depth = 0usize;
            let mut end = value.len();
            for (i, c) in value[start..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            end = start + i + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            spans.push((start, end));
            from = end;
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::convert::hsl;
    use super::parse::parse_hsl_triplet;
    use super::*;

    fn rgb(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 1.0 }
    }

    #[test]
    fn parses_hex_in_every_length() {
        assert_eq!(parse("#7c3aed"), Some(rgb(0x7c, 0x3a, 0xed)));
        assert_eq!(parse("#FFF"), Some(rgb(255, 255, 255)));
        assert_eq!(parse("#00000000").map(|c| c.a), Some(0.0));
        assert_eq!(parse("#12345"), None);
        assert_eq!(parse("#ggg"), None);
    }

    #[test]
    fn parses_functional_notation_in_both_syntaxes() {
        assert_eq!(parse("rgb(124, 58, 237)"), Some(rgb(124, 58, 237)));
        assert_eq!(parse("rgb(124 58 237 / 50%)").map(|c| c.a), Some(0.5));
        assert_eq!(parse("rgba(0,0,0,.25)").map(|c| c.a), Some(0.25));
        assert_eq!(parse("hsl(0, 100%, 50%)"), Some(rgb(255, 0, 0)));
        assert_eq!(parse("hsl(240deg 100% 50%)"), Some(rgb(0, 0, 255)));
        assert_eq!(parse("rgb(1, 2)"), None);
        assert_eq!(parse("var(--x)"), None);
    }

    #[test]
    fn parses_named_colors_and_transparent() {
        assert_eq!(parse("White"), Some(rgb(255, 255, 255)));
        assert_eq!(parse("transparent").map(|c| c.a), Some(0.0));
        assert_eq!(parse("rebeccapurple"), None);
    }

    #[test]
    fn colors_in_finds_tokens_with_spans_and_skips_non_colors() {
        let v = "linear-gradient(135deg, #667eea 0%, rgba(118, 75, 162, .9) 100%, var(--x))";
        let found = colors_in(v);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], rgb(0x66, 0x7e, 0xea));
        assert_eq!((found[1].r, found[1].a), (118, 0.9));
        assert!(colors_in("url(#abcdefg) 12px").is_empty());
    }

    #[test]
    fn hsl_places_violet_in_the_purple_band() {
        let (h, s, _) = hsl(rgb(0x7c, 0x3a, 0xed));
        assert!((255.0..290.0).contains(&h), "{h}");
        assert!(s > 0.8);
        assert_eq!(hsl(rgb(128, 128, 128)).1, 0.0);
    }

    #[test]
    fn identifiers_and_calls_that_hold_color_words_are_not_colors() {
        assert!(colors_in("var(--indigo)").is_empty());
        assert!(colors_in("url(purple.png) no-repeat").is_empty());
        assert!(colors_in("url(#abcabc)").is_empty());
        assert!(colors_in("var(--a, #7c3aed)").is_empty());
        assert!(colors_in("my-purple-box").is_empty());
        assert_eq!(colors_in("red url(blue.png) white").len(), 2);
        assert!(colors_in("url(\"x.png\") var(--a, rgb(1 2 3))").is_empty());
        assert!(colors_in("var(--a, #7c3aed").is_empty());
        assert!(colors_in("url(#7c3aed").is_empty());
        assert_eq!(colors_in("var(--a) #7c3aed").len(), 1);
    }

    #[test]
    fn multiline_and_tab_separated_arguments_parse() {
        assert_eq!(parse("rgb(1,\n\t2,\t3)"), Some(rgb(1, 2, 3)));
    }

    #[test]
    fn oklch_reads_tailwind_v4_palette_values() {
        let violet = parse("oklch(0.606 0.25 292.717)").unwrap();
        let (h, sat, _) = hsl(violet);
        assert!((240.0..290.0).contains(&h) && sat > 0.5, "{h} {sat}");
        let blue = parse("oklch(0.623 0.214 259.815)").unwrap();
        let (h, sat, _) = hsl(blue);
        assert!((205.0..235.0).contains(&h) && sat > 0.5, "{h} {sat}");
        assert_eq!(parse("oklch(1 0 0)"), Some(rgb(255, 255, 255)));
        assert_eq!(parse("oklch(0 0 0 / 50%)").map(|c| c.a), Some(0.5));
        assert_eq!(parse("oklab(0.5 0.1)"), None);
    }

    #[test]
    fn oklab_matches_oklch_and_colors_in_finds_both() {
        let lch = parse("oklch(0.606 0.25 292.717)").unwrap();
        let (a, b) = (
            0.25 * 292.717_f32.to_radians().cos(),
            0.25 * 292.717_f32.to_radians().sin(),
        );
        assert_eq!(parse(&format!("oklab(0.606 {a} {b})")), Some(lch));
        assert_eq!(
            colors_in("linear-gradient(oklch(0.6 0.2 290), oklab(0.6 0.1 -0.1))").len(),
            2
        );
    }

    #[test]
    fn hsl_triplet_is_the_shadcn_token_format() {
        let (h, s, _) = hsl(parse_hsl_triplet("262.1 83.3% 57.8%").unwrap());
        assert!((255.0..270.0).contains(&h) && s > 0.7, "{h} {s}");
        assert_eq!(parse_hsl_triplet("240 5.9% 10%").map(|c| c.a), Some(1.0));
        assert_eq!(parse_hsl_triplet("#7c3aed"), None);
        assert_eq!(parse_hsl_triplet("262 83 57"), None);
        assert_eq!(parse("262.1 83.3% 57.8%"), None);
    }

    #[test]
    fn is_violet_separates_tailwind_violet_from_blue_indigo_and_fuchsia() {
        for hex in [
            "#8b5cf6", "#7c3aed", "#6d28d9", "#a855f7", "#9333ea", "#7e22ce",
        ] {
            assert!(is_violet(parse(hex).unwrap()), "{hex}");
        }
        for hex in [
            "#6366f1", "#4f46e5", "#3b82f6", "#1d4ed8", "#0000ff", "#d946ef", "#c026d3", "#ff00ff",
            "#808080",
        ] {
            assert!(!is_violet(parse(hex).unwrap()), "{hex}");
        }
        for v4 in [
            "oklch(0.606 0.25 292.717)",
            "oklch(0.541 0.281 293.009)",
            "oklch(0.627 0.265 303.9)",
        ] {
            assert!(is_violet(parse(v4).unwrap()), "{v4}");
        }
        for v4 in [
            "oklch(0.585 0.233 277.117)",
            "oklch(0.511 0.262 276.966)",
            "oklch(0.623 0.214 259.815)",
            "oklch(0.546 0.245 262.881)",
            "oklch(0.667 0.295 322.15)",
        ] {
            assert!(!is_violet(parse(v4).unwrap()), "{v4}");
        }
    }

    #[test]
    fn malformed_and_exotic_angles_and_keywords() {
        assert_eq!(parse("oklch(0.5 0.1 abc)"), None);
        assert_eq!(parse("oklch(0.5 0.1 inf)"), None);
        assert_eq!(parse("oklch(nan 0.1 10)"), None);
        assert_eq!(parse("oklch(-0.5 -0.1 10deg)"), Some(rgb(0, 0, 0)));
        assert_eq!(
            parse("oklch(0.606 0.25 0.8turn)"),
            parse("oklch(0.606 0.25 288)")
        );
        assert_eq!(
            parse("oklch(0.606 0.25 288deg)"),
            parse("oklch(0.606 0.25 288)")
        );
        assert_eq!(
            parse("oklch(0.606 0.25 320grad)"),
            parse("oklch(0.606 0.25 288)")
        );
        assert_eq!(
            parse("oklch(0.606 0.25 5.0265rad)"),
            parse("oklch(0.606 0.25 288)")
        );
        assert_eq!(parse("oklch(0.5 none none)"), parse("oklch(0.5 0 0)"));
        assert_eq!(parse("hsl(0.5turn 100% 50%)"), parse("hsl(180, 100%, 50%)"));
        assert_eq!(parse("oklab(from var(--x) l a b)"), None);
        assert_eq!(parse("oklch(0.5 0.1)"), None);
    }

    #[test]
    fn unitless_hsl_saturation_and_lightness_are_percentages() {
        assert_eq!(parse("hsl(270 80 60)"), parse("hsl(270 80% 60%)"));
        assert_eq!(parse("hsl(270, 80, 60)"), parse("hsl(270, 80%, 60%)"));
        assert_eq!(parse("hsl(270 none 60)"), parse("hsl(270 0% 60%)"));
    }

    #[test]
    fn hsl_triplet_accepts_an_alpha_tail_and_rejects_commas() {
        assert!(parse_hsl_triplet("262.1 83.3% 57.8% / 0.5").is_some_and(|c| c.a == 0.5));
        assert_eq!(parse_hsl_triplet("262, 83%, 58%"), None);
        assert_eq!(parse_hsl_triplet("262 83% 58% 1"), None);
    }
}
