use super::{
    call_args, first_in_lists, length_px, motion::motion_prop, report, split_top, unprefixed,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{ClassToken, Decl};
pub static RULE: RuleDef = RuleDef {
    code: "SLOP084",
    name: "Hover zoom or lift",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const FIX: &str = "change color or underline on hover, and keep the layout still";

fn factor(text: &str) -> Option<f32> {
    let text = text.trim();
    match text.strip_suffix('%') {
        Some(percent) => Some(percent.parse::<f32>().ok()? / 100.0),
        None => text.parse().ok(),
    }
}

fn grows(text: &str) -> bool {
    factor(text).is_some_and(|f| f > 1.0)
}

fn lifts(offset: &str) -> bool {
    length_px(offset.trim()).is_some_and(|px| px < 0.0)
}

fn moves(d: &Decl) -> bool {
    let value = &*d.normalized;
    // y is the second argument
    let lifts_y =
        |name| call_args(value, name).any(|args| args.split(',').nth(1).is_some_and(lifts));
    match unprefixed(&d.property) {
        "scale" => value.split_whitespace().any(grows),
        "translate" => split_top(value, char::is_whitespace)
            .nth(1)
            .is_some_and(lifts),
        "transform" => {
            call_args(value, "scale").any(|args| args.split(',').any(grows))
                || call_args(value, "translatey").any(lifts)
                || lifts_y("translate")
                || lifts_y("translate3d")
        }
        _ => false,
    }
}

fn arbitrary(value: &str) -> Option<&str> {
    value.strip_prefix('[')?.strip_suffix(']')
}

fn zooms(token: &ClassToken) -> bool {
    let is_hover = token.variant.contains("hover:") && !token.variant.contains("not-hover:");
    let scale = token
        .utility
        .strip_prefix("scale-")
        .and_then(|s| match arbitrary(s) {
            Some(value) => factor(value),
            None => s.parse::<f32>().ok().map(|percent| percent / 100.0),
        });
    let up = token.utility.strip_prefix("-translate-y-");
    let down = token
        .utility
        .strip_prefix("translate-y-")
        .and_then(arbitrary);
    let is_moved = up.is_some_and(|u| u != "0") || down.is_some_and(lifts);
    is_hover && (scale.is_some_and(|f| f > 1.0) || is_moved)
}

fn is_hovered(selector: &str) -> bool {
    selector.replace(":not(:hover)", "").contains(":hover")
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks().filter(|b| is_hovered(b[0].selector)) {
        if let Some(d) = block.iter().find(|d| moves(d)) {
            let message = format!("{}: {} moves the element on hover", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for token in first_in_lists(style, zooms) {
        let message = format!("{} moves the element on hover", token.text);
        report(rule, ctx, style, token.start, message, FIX, out);
    }
    let props = style
        .markup
        .elements
        .iter()
        .filter_map(|e| e.attr("whileHover"));
    for prop in props {
        let number = |key| motion_prop(prop.value, key);
        if number("scale").is_some_and(|f| f > 1.0) || number("y").is_some_and(|y| y < 0.0) {
            report(
                rule,
                ctx,
                style,
                prop.start,
                "whileHover moves the element",
                FIX,
                out,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_counts, lint};

    #[test]
    fn flags_growth_and_lift_under_hover_only() {
        let cases = [
            ("a:hover { transform: scale(1.05) }", 1),
            ("a:hover { transform: translateY(-4px) }", 1),
            ("a:hover { transform: translate(0, -2px) }", 1),
            ("a:hover { scale: 1.1 }", 1),
            ("a:hover { transform: scale(0.98) }", 0),
            ("a:hover { transform: translateY(0) }", 0),
            ("a:hover { transform: translateX(-4px) }", 0),
            ("a { transform: scale(1.05) }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        for (class, count) in [
            ("hover:scale-105", 1),
            ("group-hover:scale-[1.02]", 1),
            ("hover:-translate-y-1", 1),
            ("scale-105", 0),
            ("hover:scale-95", 0),
            ("hover:translate-x-1", 0),
        ] {
            let src = format!("const a = <a className=\"{class}\" />;\n");
            assert_eq!(lint(&RULE, Lang::Tsx, &src).len(), count, "{class}");
        }
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a:hover { transform: scale(1) }", 0),
                ("a:hover { scale: 1 }", 0),
                ("a:hover { scale: 105% }", 1),
                ("a:hover { transform: scale(1.05, 1) }", 1),
                ("a:hover { translate: 0 -4px }", 1),
                ("a:hover { translate: -4px }", 0),
                ("a:hover { transform: translate(-4px) }", 0),
                ("a:hover { transform: translate3d(0, -4px, 0) }", 1),
                (
                    "a:hover { -webkit-transform: scale(1.1); transform: scale(1.1) }",
                    1,
                ),
                ("a:not(:hover) { transform: scale(1.1) }", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <a className=\"hover:scale-100\" />;", 0),
                ("const a = <a className=\"hover:-translate-y-0\" />;", 0),
                ("const a = <a className=\"not-hover:scale-105\" />;", 0),
                ("const a = <a className=\"hover:scale-[103%]\" />;", 1),
                ("const a = <a className=\"hover:translate-y-[-4px]\" />;", 1),
                ("const a = <a className=\"hover:translate-y-[4px]\" />;", 0),
                ("const a = <m.a whileHover={{ scale: 1.05 }} />;", 1),
                ("const a = <m.a whileHover={{ y: -4 }} />;", 1),
                (
                    "const a = <m.a whileHover={{ opacity: 1, scale: 0.98 }} />;",
                    0,
                ),
            ],
        );
    }
}
