use super::{hue_utility, is_gradient_stop, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;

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

pub(crate) const HUES: [&str; 17] = [
    "red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "sky", "blue",
    "indigo", "violet", "purple", "fuchsia", "pink", "rose",
];

fn takes_a_color(prefix: &str) -> bool {
    matches!(
        prefix,
        "text"
            | "bg"
            | "border"
            | "ring"
            | "ring-offset"
            | "inset-ring"
            | "inset-ring-offset"
            | "inset-shadow"
            | "fill"
            | "stroke"
            | "outline"
            | "decoration"
            | "accent"
            | "caret"
            | "divide"
            | "shadow"
            | "placeholder"
            | "from"
            | "via"
            | "to"
            | "border-x"
            | "border-y"
            | "border-t"
            | "border-r"
            | "border-b"
            | "border-l"
            | "border-s"
            | "border-e"
    )
}

const MAX_HUES: usize = 4;
// the violet rules already flag these tokens
const OWNED: [&str; 3] = ["indigo", "violet", "purple"];
const FIX: &str = "keep to the brand hues and status colors";

fn hue<'a>(token: &ClassToken<'a>) -> Option<&'a str> {
    let (prefix, name) = hue_utility(token.utility)?;
    (HUES.contains(&name) && takes_a_color(prefix)).then_some(name)
}

fn anchor<'t, 'a>(
    tokens: &[(&'t ClassToken<'a>, &str)],
    late: &[&str],
) -> Option<&'t ClassToken<'a>> {
    let free = || tokens.iter().filter(|(_, name)| !OWNED.contains(name));
    let solid = || free().filter(|(t, _)| !is_gradient_stop(t.utility));
    solid()
        .find(|(_, name)| late.contains(name))
        .or_else(|| solid().next())
        .or_else(|| free().next())
        .map(|(token, _)| *token)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let tokens: Vec<(&ClassToken, &str)> = style
        .class_lists()
        .flatten()
        .filter_map(|t| Some((t, hue(t)?)))
        .collect();
    let mut seen: Vec<&str> = Vec::new();
    for (_, name) in &tokens {
        if !seen.contains(name) {
            seen.push(name);
        }
    }
    if seen.len() <= MAX_HUES {
        return;
    }
    if let Some(token) = anchor(&tokens, &seen[MAX_HUES..]) {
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
    use super::*;
    use crate::testing::lint;

    fn html(classes: &str) -> Vec<Diagnostic> {
        lint(
            &RULE,
            Lang::Html,
            &format!("<a class=\"{classes}\">x</a>\n"),
        )
    }

    const FOUR: &str = "bg-red-500 text-blue-500 border-green-500 ring-amber-500";

    #[test]
    fn hue_reads_what_the_tailwind_pattern_reads() {
        let pattern = regex::Regex::new(
            r"^(?:text|bg|border(?:-[xytrblse])?|(?:inset-)?ring(?:-offset)?|inset-shadow|fill|stroke|outline|decoration|accent|caret|divide|shadow|placeholder|from|via|to)-(red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)-(?-u:\d+)(?:/.*)?$",
        )
        .unwrap();
        let mut prefixes: Vec<String> = [
            "text",
            "bg",
            "ring",
            "ring-offset",
            "inset-ring",
            "inset-ring-offset",
            "inset-shadow",
            "inset",
            "fill",
            "stroke",
            "outline",
            "decoration",
            "accent",
            "caret",
            "divide",
            "shadow",
            "placeholder",
            "from",
            "via",
            "to",
            "border",
            "border-",
            "border-xy",
            "",
            "bg-foo",
            "-bg",
            "gap",
            "TEXT",
        ]
        .map(String::from)
        .to_vec();
        prefixes.extend(('a'..='z').map(|side| format!("border-{side}")));
        for prefix in &prefixes {
            for name in HUES.into_iter().chain(["gray", "", "Red"]) {
                for tail in [
                    "-500",
                    "-5",
                    "-",
                    "",
                    "-500/50",
                    "-/50",
                    "-500/a-1/b",
                    "-500-",
                    "-٣",
                    "-5a",
                ] {
                    let utility = format!("{prefix}-{name}{tail}");
                    let token = ClassToken {
                        literal: 0,
                        text: &utility,
                        start: 0,
                        variant: "",
                        utility: &utility,
                    };
                    let expected = pattern
                        .captures(&utility)
                        .map(|c| c.get(1).unwrap().as_str());
                    assert_eq!(hue(&token), expected, "{utility}");
                }
            }
        }
    }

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
        for owned in ["bg-indigo-600", "bg-violet-600", "bg-purple-600"] {
            let d = html(&format!("{FOUR} {owned} text-teal-500"));
            assert!(d[0].message.starts_with("text-teal-500 "), "{owned}");
        }
    }

    #[test]
    fn a_palette_of_gradient_stops_is_still_reported() {
        let d = html("from-red-500 via-green-500 to-blue-500 from-teal-500 to-pink-500");
        assert_eq!(d.len(), 1);
        assert!(d[0].message.starts_with("from-red-500 "));
    }
}
