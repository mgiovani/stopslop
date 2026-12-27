use super::{is_gradient_stop, is_gradient_utility, report, violet_hex::HEX};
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

// gradient and violet shades have their own rules
fn is_hex(token: &ClassToken) -> bool {
    let value = token.utility.split_once("-[#").map(|(_, hex)| hex);
    value.is_some_and(|hex| hex.starts_with(|c: char| c.is_ascii_hexdigit()))
        && !is_gradient_stop(token.utility)
        && !is_gradient_utility(token.utility)
        && !HEX.is_match(token.utility)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let mut found = style.class_lists().flatten().filter(|t| is_hex(t));
    if let Some(extra) = found.nth(MAX_HEXES) {
        let count = MAX_HEXES + 1 + found.count();
        let message = format!("{count} utilities in this file hard-code a hex color");
        report(rule, ctx, style, extra.start, message, FIX, out);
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
                ("bg-[#0b1a30] text-[#fff] border-[#8b5cf6]", 0),
                ("bg-[#0b1a30] text-[#fff] w-[12px]", 0),
            ],
        );
    }
}
