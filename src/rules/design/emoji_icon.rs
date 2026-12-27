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

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for text in style
        .markup
        .texts
        .iter()
        .filter(|t| !t.is_dynamic && !t.text.is_ascii())
    {
        if let Some(emoji) = EMOJI_RE.find(text.text) {
            let message = format!("{} stands in for an icon", emoji.as_str());
            report(rule, ctx, style, text.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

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
}
