use super::{is_gradient_stop, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;
use regex::Regex;
use std::sync::LazyLock;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP063",
    name: "Palette sprawl",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

static HUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:text|bg|border(?:-[xytrblse])?|(?:inset-)?ring(?:-offset)?|inset-shadow|fill|stroke|outline|decoration|accent|caret|divide|shadow|placeholder|from|via|to)-(red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)-(?-u:\d+)(?:/.*)?$",
    )
    .unwrap()
});

const MAX_HUES: usize = 4;
// the violet rules already flag these tokens
const OWNED: [&str; 3] = ["indigo", "violet", "purple"];
const FIX: &str = "keep to the brand hues and status colors";

fn hue<'a>(token: &ClassToken<'a>) -> Option<&'a str> {
    HUE.captures(token.utility)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let mut seen: Vec<&str> = Vec::new();
    let mut extra = None;
    for token in style.class_lists.iter().flatten() {
        let Some(name) = hue(token) else { continue };
        if !seen.contains(&name) {
            seen.push(name);
        }
        let past_cap = seen.iter().position(|s| *s == name) >= Some(MAX_HUES);
        let owned = OWNED.contains(&name) || is_gradient_stop(token.utility);
        if past_cap && !owned && extra.is_none() {
            extra = Some(token);
        }
    }
    // the fifth hue may only be owned
    if extra.is_none() && seen.len() > MAX_HUES {
        extra =
            style.class_lists.iter().flatten().find(|t| {
                hue(t).is_some_and(|n| !OWNED.contains(&n)) && !is_gradient_stop(t.utility)
            });
    }
    if let Some(token) = extra {
        let message = format!(
            "{} is part of a palette of {} tailwind hues: {}",
            token.text,
            seen.len(),
            seen.join(", ")
        );
        report(rule, ctx, style, token.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::diagnostics_for as run;
    use super::*;

    fn html(classes: &str) -> Vec<Diagnostic> {
        run(
            &RULE,
            Lang::Html,
            &format!("<a class=\"{classes}\">x</a>\n"),
        )
    }

    const FOUR: &str = "bg-red-500 text-blue-500 border-green-500 ring-amber-500";

    #[test]
    fn flags_the_first_token_of_the_fifth_hue_once() {
        let d = html(&format!("{FOUR} bg-pink-500 bg-teal-500"));
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].col, 1 + 10 + FOUR.len() + 1);
        assert!(d[0]
            .message
            .ends_with("6 tailwind hues: red, blue, green, amber, pink, teal"));
    }

    #[test]
    fn four_hues_neutrals_and_repeats_stay_quiet() {
        assert!(html(FOUR).is_empty());
        let neutrals = "bg-slate-500 text-gray-500 bg-zinc-100 bg-stone-50 text-neutral-900";
        assert!(html(&format!("{FOUR} {neutrals} text-red-900 bg-blue-50/20")).is_empty());
        assert!(html(&format!("{FOUR} text-pink bg-primary-500")).is_empty());
    }

    #[test]
    fn counts_variants_opacity_and_gradient_stops() {
        let src = "hover:bg-red-500 md:text-blue-500/50 from-green-400 to-amber-200 text-sky-600";
        assert_eq!(html(src).len(), 1);
        let src = "border-s-red-500 border-e-blue-500 inset-ring-green-500 inset-shadow-amber-500 text-teal-500";
        assert_eq!(html(src).len(), 1);
    }

    #[test]
    fn anchors_off_tokens_another_rule_owns() {
        let d = html(&format!("{FOUR} bg-violet-600 from-pink-500 text-red-500"));
        assert_eq!(d.len(), 1);
        assert!(d[0].message.starts_with("bg-red-500 "));
        let d = html(&format!("{FOUR} bg-violet-600 text-teal-500"));
        assert!(d[0].message.starts_with("text-teal-500 "));
    }
}
