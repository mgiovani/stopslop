use super::{length_px, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP088",
    name: "Accent bar down one side",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_PX: f32 = 2.0;
const SIDES: [&str; 4] = ["border-l-", "border-r-", "border-s-", "border-e-"];
const FIX: &str = "use a full border, a tint or an icon";

fn is_bar(token: &ClassToken) -> bool {
    let width = SIDES.iter().find_map(|s| token.utility.strip_prefix(s));
    width
        .map(|w| w.trim_start_matches('[').trim_end_matches(']'))
        .and_then(length_px)
        .is_some_and(|px| px >= MIN_PX)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for element in &style.markup.elements {
        // a quote bar is the convention
        if element.is(&["blockquote"]) || element.has("border-transparent") {
            continue;
        }
        if let Some(bar) = element.resting().find(|t| is_bar(t)) {
            let message = format!("{} draws an accent bar down one side", bar.text);
            report(rule, ctx, style, bar.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_thick_side_borders_outside_quotes() {
        assert_class_counts(
            &RULE,
            &[
                ("border-l-4 border-blue-500 pl-4", 1),
                ("border-s-[3px]", 1),
                ("border-l pl-4", 0),
                ("border-l-blue-500", 0),
                ("border-b-4", 0),
                ("border-l-2 border-transparent", 0),
            ],
        );
        let quote = "<blockquote class=\"border-l-4\">x</blockquote>";
        assert_counts(&RULE, Lang::Html, &[(quote, 0)]);
    }
}
