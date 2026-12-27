use super::{report, side_border_px};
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
const NEUTRALS: [&str; 9] = [
    "border",
    "gray",
    "input",
    "muted",
    "neutral",
    "slate",
    "stone",
    "transparent",
    "zinc",
];
const FIX: &str = "use a full border, a tint or an icon";

fn is_bar(token: &ClassToken) -> bool {
    let width = side_border_px(token.utility, &["l", "r", "s", "e"]);
    width.is_some_and(|px| px >= MIN_PX)
}

// `border-gray-200` and `border-l-transparent` draw a divider
fn is_neutral(token: &ClassToken) -> bool {
    let border = token.utility.strip_prefix("border-");
    border.is_some_and(|b| b.split(['-', '/']).any(|part| NEUTRALS.contains(&part)))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for element in &style.markup.elements {
        let is_spinner = element.has("rounded-full") || element.has("animate-spin");
        // a quote bar is the convention
        if element.is(&["blockquote"]) || is_spinner || element.resting().any(is_neutral) {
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

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<div class=\"border-l-2\">x</div>", 1),
                ("<div class=\"border-r-4\">x</div>", 1),
                ("<div class=\"border-e-4 border-red-500\">x</div>", 1),
                ("<div class=\"hover:border-l-4\">x</div>", 0),
                (
                    "<div class=\"border-l-4 border-t-transparent animate-spin\">x</div>",
                    0,
                ),
                ("<div class=\"border-l-2 border-l-transparent\">x</div>", 0),
                ("<div class=\"w-64 border-r-2 border-gray-200\">x</div>", 0),
                ("<div class=\"border-l-4 rounded-full\">x</div>", 0),
            ],
        );
    }
}
