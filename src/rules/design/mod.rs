pub mod blinking_cursor;
pub mod bounce_motion;
pub mod broken_image;
pub mod buried_image;
pub mod card;
pub mod chromatic_glow;
pub mod clickable_div;
pub mod clipped_popover;
pub mod color_blob;
pub mod cream_background;
pub mod crushed_tracking;
pub mod dead_link;
pub mod default_font;
pub mod edge_bar;
pub mod emoji_icon;
pub mod endless_animation;
mod findings;
pub mod flat_spacing;
pub mod flat_type;
pub mod frosted_glass;
pub mod gradient_sprawl;
pub mod gradient_text;
pub mod gray_on_color;
pub mod hairline_shadow;
pub mod hard_shadow;
pub mod hex_utilities;
pub mod hover_shift;
pub mod hover_zoom;
pub mod huge_z_index;
pub mod icon_tile;
pub mod identical_cards;
pub mod justified_text;
pub mod line_pattern;
pub mod locked_zoom;
pub mod long_caps;
pub mod long_measure;
pub mod long_title;
pub mod loose_tracking;
pub mod lost_focus;
pub mod low_contrast;
pub mod marquee;
pub mod missing_alt;
pub mod mobile_viewport_height;
pub mod motion;
pub mod nested_cards;
pub mod numbered_label;
pub mod organic_clip;
pub mod palette_sprawl;
pub mod pulsing_dot;
pub mod purple_gradient;
pub mod radial_halo;
pub mod repeated_text;
pub mod scroll_reveal;
pub mod serif_italic;
pub mod shape_illustration;
pub mod side_bar;
pub mod skipped_heading;
pub mod spaced_caps;
pub mod sparkles_icon;
pub mod stock_image;
pub mod text_colors;
pub mod tight_leading;
pub mod tiny_text;
pub mod title_pill;
pub mod transition_all;
pub mod unnamed_icon_button;
pub mod unpadded_box;
pub mod viewport_width;
pub mod violet_accent;
pub mod violet_hex;
pub mod violet_theme;

use crate::color::{colors_in, parse_hsl_triplet, Rgba};
use crate::context::LintContext;
use crate::diagnostic::Diagnostic;
use crate::registry::RuleDef;
use crate::style::{ClassToken, Decl, Element, StyleDoc};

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

// `bg-red-500/50` splits into `bg` and `red`
pub(crate) fn hue_utility(utility: &str) -> Option<(&str, &str)> {
    let (rest, shade) = utility.split('/').next()?.rsplit_once('-')?;
    if shade.is_empty() || !shade.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.rsplit_once('-')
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

pub(crate) fn declared<'b, 'a>(block: &'b [Decl<'a>], property: &str) -> Option<&'b Decl<'a>> {
    // the last one wins the cascade
    block.iter().rfind(|d| unprefixed(&d.property) == property)
}

pub(crate) fn first_in_lists<'d, 'a>(
    style: &'d StyleDoc<'a>,
    hit: impl Fn(&ClassToken) -> bool + 'd,
) -> impl Iterator<Item = &'d ClassToken<'a>> {
    let lists = style.class_lists();
    lists.filter_map(move |list| list.iter().find(|t| hit(t)))
}

// `border-l-4` on side `l` is 4
pub(crate) fn side_border_px(utility: &str, sides: &[&str]) -> Option<f32> {
    let (side, width) = utility.strip_prefix("border-")?.split_once('-')?;
    let arbitrary = width.strip_prefix('[').and_then(|w| w.strip_suffix(']'));
    let is_side = sides.contains(&side);
    is_side.then(|| length_px(arbitrary.unwrap_or(width)))?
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
const PX_PER_STEP: f32 = 4.0;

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

// `w-10` and `w-[40px]` are both 40px
pub(crate) fn utility_px(utility: &str, prefix: &str) -> Option<f32> {
    let size = utility.strip_prefix(prefix)?.strip_prefix('-')?;
    match size.strip_prefix('[') {
        Some(arbitrary) => length_px(arbitrary.strip_suffix(']')?),
        None => size.parse::<f32>().ok().map(|steps| steps * PX_PER_STEP),
    }
}

pub(crate) fn resting_px(element: &Element, prefixes: &[&str]) -> Option<f32> {
    prefixes
        .iter()
        .find_map(|p| element.resting().find_map(|t| utility_px(t.utility, p)))
}

fn is_px_width(width: &str) -> bool {
    let is_step = !width.starts_with('0') && width.bytes().all(|b| b.is_ascii_digit());
    is_step || width.starts_with('[') && width.ends_with("px]")
}

// all four sides
pub(crate) fn is_border(utility: &str) -> bool {
    utility == "border" || utility.strip_prefix("border-").is_some_and(is_px_width)
}

const NO_FILL: [&str; 12] = [
    "auto",
    "center",
    "clip-text",
    "contain",
    "cover",
    "fixed",
    "local",
    "no-repeat",
    "none",
    "repeat",
    "scroll",
    "transparent",
];

pub(crate) fn is_fill(utility: &str) -> bool {
    let value = utility.strip_prefix("bg-");
    value.is_some_and(|v| !NO_FILL.contains(&v))
}

pub(crate) fn is_component(element: &Element) -> bool {
    element.tag.starts_with(|c: char| c.is_ascii_uppercase())
}

pub(crate) fn is_rounded(element: &Element) -> bool {
    let square = ["rounded-none", "rounded-full"];
    element
        .resting()
        .any(|t| t.utility.starts_with("rounded") && !square.contains(&t.utility))
}

// a component without classes anchors at its tag
pub(crate) fn anchor(element: &Element) -> usize {
    element.classes.first().map_or(element.start, |t| t.start)
}

pub(crate) fn token_color(value: &str) -> Option<Rgba> {
    let value = value.split('!').next().unwrap_or_default();
    parse_hsl_triplet(value).or_else(|| colors_in(value).first().copied())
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

    #[test]
    fn borders_and_fills_are_told_from_their_lookalikes() {
        for (utility, border) in [
            ("border", true),
            ("border-2", true),
            ("border-[1.5px]", true),
            ("border-0", false),
            ("border-red-500", false),
            ("border-[#fff]", false),
            ("border-b", false),
        ] {
            assert_eq!(is_border(utility), border, "{utility}");
        }
        for (utility, fill) in [
            ("bg-white", true),
            ("bg-primary/10", true),
            ("bg-transparent", false),
            ("bg-cover", false),
            ("p-4", false),
        ] {
            assert_eq!(is_fill(utility), fill, "{utility}");
        }
    }

    #[test]
    fn utility_px_reads_steps_and_arbitrary_lengths() {
        let cases = [("w-10", 40.0), ("w-0.5", 2.0), ("w-[2rem]", 32.0)];
        for (utility, px) in cases {
            assert_eq!(utility_px(utility, "w"), Some(px), "{utility}");
        }
        for utility in ["w-full", "w-[50%]", "wide-10", "h-10", "w"] {
            assert_eq!(utility_px(utility, "w"), None, "{utility}");
        }
    }
}
