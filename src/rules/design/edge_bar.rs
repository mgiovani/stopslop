use super::{declared, is_rounded, length_px, report, side_border_px, split_top};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{ClassToken, Decl};
pub static RULE: RuleDef = RuleDef {
    code: "SLOP100",
    name: "Accent bar on a rounded edge",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_PX: f32 = 3.0;
const FIX: &str = "square the corners or drop the bar";

fn is_thick(border: &Decl) -> bool {
    let width = split_top(&border.normalized, char::is_whitespace).find_map(length_px);
    width.is_some_and(|px| px >= MIN_PX) && !border.normalized.contains("transparent")
}

// a full circle is a spinner
fn is_rounded_corner(radius: &Decl) -> bool {
    let value = &*radius.normalized;
    !value.contains("50%") && length_px(value).is_some_and(|px| px > 0.0)
}

fn is_bar(token: &ClassToken) -> bool {
    side_border_px(token.utility, &["t", "b"]).is_some_and(|px| px >= MIN_PX)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks() {
        let bar = ["border-top", "border-bottom"]
            .iter()
            .find_map(|side| declared(block, side).filter(|d| is_thick(d)));
        let corner = declared(block, "border-radius").filter(|d| is_rounded_corner(d));
        if let Some((bar, _)) = bar.zip(corner) {
            let message = format!(
                "{}: {} bends around rounded corners",
                bar.property, bar.value
            );
            report(rule, ctx, style, bar.start, message, FIX, out);
        }
    }
    for element in style.markup.elements.iter().filter(|e| is_rounded(e)) {
        if let Some(bar) = element.resting().find(|t| is_bar(t)) {
            let message = format!("{} bends around rounded corners", bar.text);
            report(rule, ctx, style, bar.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn needs_a_thick_bar_and_a_rounded_corner() {
        let cases = [
            ("a { border-top: 4px solid #06c; border-radius: 8px }", 1),
            ("a { border-top: 4px solid #06c }", 0),
            ("a { border-top: 1px solid #06c; border-radius: 8px }", 0),
            ("a { border-top: 4px solid #06c; border-radius: 50% }", 0),
            ("a { border-top: 4px solid #06c; border-radius: 0 }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(
            &RULE,
            &[
                ("rounded-lg border-t-4", 1),
                ("border-t-4", 0),
                ("rounded-full border-b-4 animate-spin", 0),
                ("rounded-lg border-t", 0),
            ],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { border-bottom: 3px solid #06c; border-radius: 8px }", 1),
                ("a { border-top: 2px solid #06c; border-radius: 8px }", 0),
                (
                    "a { border-top: 4px solid transparent; border-radius: 8px }",
                    0,
                ),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<div class=\"rounded-lg border-b-4\">x</div>", 1),
                ("<div class=\"rounded-lg border-t-8\">x</div>", 1),
                ("<div class=\"rounded-lg border-t-[6px]\">x</div>", 1),
                ("<div class=\"rounded-lg border-t-2\">x</div>", 0),
                ("<div class=\"rounded-none border-t-4\">x</div>", 0),
            ],
        );
    }
}
