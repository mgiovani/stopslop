use super::line_pattern::is_line_pattern;
use super::purple_gradient::is_purple_blue;
use super::{call_args, is_mask, report, split_top};
use crate::color::{colors_in, parse};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP066",
    name: "Radial halo",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MAX_END_ALPHA: f32 = 0.05;
const MAX_EDGE_WIDTH: f32 = 0.05;
const FIX: &str = "drop the halo or use a flat background";

// the color leads a stop, positions follow
fn stop_color(stop: &str) -> &str {
    let end = match (stop.find('('), stop.find(char::is_whitespace)) {
        (Some(open), space) if space.is_none_or(|s| open < s) => stop.rfind(')').map(|i| i + 1),
        (_, space) => space,
    };
    &stop[..end.unwrap_or(stop.len())]
}

// px stops draw dots and rings instead
fn has_pixel_stop(stop: &str) -> bool {
    split_top(stop, char::is_whitespace)
        .filter_map(|t| t.strip_suffix("px"))
        .any(|n| n.parse::<f32>().is_ok_and(|n| n != 0.0))
}

fn is_color_stop(stop: &str) -> bool {
    stop.starts_with("var(") || !colors_in(stop).is_empty()
}

fn position(stop: &str) -> Option<(f32, &str)> {
    let last = split_top(stop, char::is_whitespace).last()?;
    let unit =
        last.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'));
    let number = last[..last.len() - unit.len()].parse().ok()?;
    Some((number, unit))
}

// equal positions cut an edge, nothing fades
fn is_hard_edge(before: &str, last: &str) -> bool {
    position(before)
        .zip(position(last))
        .is_some_and(|((b, from), (l, to))| (from == to || l == 0.0) && l - b <= MAX_EDGE_WIDTH)
}

fn is_tinted(stop: &str) -> bool {
    stop.starts_with("var(")
        || stop.starts_with("color-mix(")
        || colors_in(stop).iter().any(|c| c.a > MAX_END_ALPHA)
}

fn is_halo(args: &str) -> bool {
    // sizes like 600px precede the stops
    let stops: Vec<&str> = split_top(args, |c| c == ',')
        .skip_while(|s| !is_color_stop(s))
        .collect();
    let Some((last, before)) = stops.split_last() else {
        return false;
    };
    let fades = parse(stop_color(last)).is_some_and(|c| c.a <= MAX_END_ALPHA);
    let lit = before.iter().copied().any(is_tinted);
    let hard = before.last().is_some_and(|b| is_hard_edge(b, last));
    fades && lit && !hard && !stops.iter().any(|s| has_pixel_stop(s))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks() {
        let halo = block.iter().find(|d| {
            call_args(&d.normalized, "radial-gradient").any(is_halo)
                && !is_mask(d)
                && !is_line_pattern(&d.normalized)
                && !is_purple_blue(&colors_in(&d.normalized))
        });
        if let Some(d) = halo {
            let message = format!(
                "{} fades a radial gradient into a halo behind the content",
                d.property
            );
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::diagnostics_for as run;
    use super::*;

    fn css(value: &str) -> usize {
        run(&RULE, Lang::Css, &format!(".a {{ background: {value}; }}")).len()
    }

    #[test]
    fn flags_soft_radial_fades() {
        for hit in [
            "radial-gradient(circle at 15% 20%, rgba(122, 56, 232, 0.14), transparent 45%)",
            "radial-gradient(60% 50% at 50% 0%, oklch(0.55 0.22 295 / 0.35), transparent 70%)",
            "radial-gradient(1200px 600px at 15% -10%, #c9a24c, rgba(0,0,0,0) 60%), #08070a",
            "radial-gradient(at 20% 0%, color-mix(in oklab, var(--g) 18%, transparent) 0px, transparent 50%)",
            "radial-gradient(circle, var(--glow), transparent 70%)",
            "radial-gradient(circle, rgb(1 2 3), rgb(1 2 3 / 0.05))",
            "Radial-Gradient(#7C3AED 10%, Transparent 20%)",
            "radial-gradient(circle, #7c3aed 80vw, transparent 70%)",
        ] {
            assert_eq!(css(hit), 1, "{hit}");
        }
    }

    #[test]
    fn solid_ends_dots_and_other_gradients_stay_quiet() {
        for miss in [
            "radial-gradient(circle, #111, #222)",
            "radial-gradient(circle, #111, rgba(0,0,0,0.06))",
            "radial-gradient(circle, transparent, transparent 70%)",
            "radial-gradient(circle, #000 1px, transparent 1px)",
            "radial-gradient(circle, var(--bg) 6px, transparent 6.5px)",
            "radial-gradient(circle, transparent, #000)",
            "linear-gradient(#7c3aed, transparent)",
            "repeating-radial-gradient(circle, #000 0%, transparent 10%)",
            "radial-gradient(circle, rgba(255,255,255,.3) 10%, transparent 10.01%)",
            "radial-gradient(circle, #000 20%, transparent 0)",
            "radial-gradient(#d7d7d7 0.1em, transparent 0.1em)",
        ] {
            assert_eq!(css(miss), 0, "{miss}");
        }
    }

    #[test]
    fn unreadable_last_stops_and_masks_stay_quiet() {
        assert_eq!(
            css("radial-gradient(circle, #fff, transparent 50%, navy)"),
            0
        );
        assert_eq!(
            css("radial-gradient(circle, #fff, transparent 50%, $brand)"),
            0
        );
        let mask = ".a { -webkit-mask-image: radial-gradient(#000 40%, transparent 80%); }";
        assert!(run(&RULE, Lang::Css, mask).is_empty());
    }

    #[test]
    fn a_halo_over_grid_lines_belongs_to_the_line_rule() {
        let src = "radial-gradient(#7c3aed, transparent), linear-gradient(#eee 1px, transparent 1px), linear-gradient(90deg, #eee 1px, transparent 1px)";
        assert_eq!(css(src), 0);
    }

    #[test]
    fn a_purple_blue_halo_belongs_to_the_gradient_rule() {
        assert_eq!(css("radial-gradient(#667eea, #764ba2, transparent)"), 0);
    }

    #[test]
    fn flags_a_style_element_in_html() {
        let src = "<style>body { background: radial-gradient(#7c3aed, transparent); }</style>\n";
        assert_eq!(run(&RULE, Lang::Html, src).len(), 1);
    }
}
