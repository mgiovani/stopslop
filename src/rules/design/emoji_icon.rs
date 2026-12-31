use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::rules::format::heading_style::EMOJI;
use regex::Regex;
use std::sync::LazyLock;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP092",
    name: "Emoji in the interface",
    tier: Tier::B,
    langs: &[Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

static EMOJI_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(EMOJI).unwrap());
const FIX: &str = "use an icon from the set the app already has";

// a country flag is content, `\u{1F1E7}\u{1F1F7}` for Brazil
fn is_flag(emoji: &str) -> bool {
    emoji.starts_with(|c| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    let texts = markup.texts.iter();
    for text in texts.filter(|t| !t.is_dynamic && !t.text.is_ascii()) {
        let role = text.owner.and_then(|o| markup.elements[o].attr("role"));
        if role.is_some_and(|r| r.value == "img") {
            continue;
        }
        if let Some(emoji) = EMOJI_RE.find_iter(text.text).find(|e| !is_flag(e.as_str())) {
            let message = format!("{} stands in for an icon", emoji.as_str());
            report(
                rule,
                ctx,
                style,
                text.start + emoji.start(),
                message,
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
    fn flags_emoji_text_and_leaves_symbols_and_code_alone() {
        let cases = [
            ("const a = <p>\u{1F680} Launch</p>;\n", 1),
            ("const a = <p>{\"\u{2728}\"}</p>;\n", 1),
            ("const a = <p>caf\u{e9} \u{2192} \u{a9} 2024</p>;\n", 0),
            ("const a = \"\u{1F680}\";\n", 0),
            ("const a = <p>{icon ?? \"\u{1F680}\"}</p>;\n", 0),
        ];
        assert_counts(&RULE, Lang::Tsx, &cases);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <p>\u{1F680}\u{1F680} Go</p>;", 1),
                ("const a = <p>\u{26A0} Careful</p>;", 1),
                ("const a = <p>\u{1F1E7}\u{1F1F7} Brasil</p>;", 0),
                ("const a = <p>\u{1F1E7}\u{1F1F7} Go \u{1F680}</p>;", 1),
                (
                    "const a = <i role=\"img\" aria-label=\"party\">\u{1F389}</i>;",
                    0,
                ),
            ],
        );
    }

    #[test]
    fn the_finding_points_at_the_emoji() {
        let src = "const a = <p>\n  Go \u{1F680} now\n</p>;\n";
        let found = lint(&RULE, Lang::Tsx, src);
        assert_eq!((found[0].line, found[0].col), (2, 6));
    }
}
