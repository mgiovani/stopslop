use super::{call_args, length_px, report};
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

fn grows(factor: &str) -> bool {
    factor.trim().parse::<f32>().is_ok_and(|n| n > 1.0)
}

fn lifts(offset: &str) -> bool {
    length_px(offset.trim()).is_some_and(|px| px < 0.0)
}

fn moves(d: &Decl) -> bool {
    let value = &*d.normalized;
    let call = |name, test: fn(&str) -> bool| {
        call_args(value, name).any(|args| args.split(',').next_back().is_some_and(test))
    };
    match &*d.property {
        "scale" => grows(value),
        "transform" => {
            call("scale", grows) || call("translatey", lifts) || call("translate", lifts)
        }
        _ => false,
    }
}

fn zooms(token: &ClassToken) -> bool {
    let scale = token.utility.strip_prefix("scale-");
    let factor = scale.and_then(|s| match s.strip_prefix('[') {
        Some(arbitrary) => arbitrary.strip_suffix(']')?.parse().ok(),
        None => s.parse::<f32>().ok().map(|percent| percent / 100.0),
    });
    token.variant.contains("hover:")
        && (factor.is_some_and(|f| f > 1.0) || token.utility.starts_with("-translate-y-"))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let hovered = style.decls.iter().filter(|d| d.selector.contains(":hover"));
    for d in hovered.filter(|d| moves(d)) {
        let message = format!("{}: {} moves the element on hover", d.property, d.value);
        report(rule, ctx, style, d.start, message, FIX, out);
    }
    for list in style.class_lists() {
        if let Some(token) = list.iter().find(|t| zooms(t)) {
            let message = format!("{} moves the element on hover", token.text);
            report(rule, ctx, style, token.start, message, FIX, out);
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
}
