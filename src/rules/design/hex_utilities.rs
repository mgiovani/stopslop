use super::{is_gradient_stop, report, violet_hex::HEX};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP105",
    name: "Hard-coded hex utilities",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MAX_HEXES: usize = 2;
const FIX: &str = "add the color to the theme and use its name";

// gradient stops have their own rule
fn is_hex(token: &ClassToken) -> bool {
    let value = token.utility.split_once("-[#").map(|(_, hex)| hex);
    value.is_some_and(|hex| hex.starts_with(|c: char| c.is_ascii_hexdigit()))
        && !is_gradient_stop(token.utility)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let found: Vec<_> = style
        .class_lists()
        .flatten()
        .filter(|t| is_hex(t))
        .collect();
    if found.len() <= MAX_HEXES {
        return;
    }
    // their own rule marks violet shades
    let mut anchors = found[MAX_HEXES..].iter().chain(&found);
    if let Some(token) = anchors.find(|t| !HEX.is_match(t.utility)) {
        let message = format!(
            "{} utilities in this file hard-code a hex color",
            found.len()
        );
        report(rule, ctx, style, token.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_class_counts;

    #[test]
    fn flags_the_third_hex_once() {
        assert_class_counts(
            &RULE,
            &[
                ("bg-[#0b1a30] text-[#fff] border-[#123] ring-[#456]", 1),
                ("bg-[#0b1a30] text-[#fff]", 0),
                ("bg-[#0b1a30] text-[#fff] from-[#123]", 0),
                ("bg-[#0b1a30] text-[#fff] border-[#8b5cf6]", 1),
                ("bg-[#6366f1] text-[#8b5cf6] border-[#7c3aed]", 0),
                ("bg-[#0b1a30] text-[#fff] w-[12px]", 0),
            ],
        );
    }

    #[test]
    fn counts_every_hex_and_marks_one_that_is_not_violet() {
        let src = "<i class=\"bg-[#6366f1] text-[#222] border-[#333] ring-[#444]\">x</i>\n";
        let found = crate::testing::lint(&RULE, Lang::Html, src);
        assert!(found[0].message.starts_with("4 utilities"));
        assert_eq!(found[0].col, 36);
    }
}
