use super::{declared, length_px, report, split_top};
use crate::color::colors_in;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP087",
    name: "Hairline border with a wide shadow",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_BLUR_PX: f32 = 30.0;
const FIX: &str = "keep the border or the shadow, not both";

fn is_hairline(border: &str) -> bool {
    let is_drawn = !border.contains("none") && colors_in(border).iter().all(|c| c.a > 0.0);
    is_drawn && split_top(border, char::is_whitespace).any(|part| length_px(part) == Some(1.0))
}

fn is_wide(shadow: &str) -> bool {
    let blur = split_top(shadow, char::is_whitespace)
        .filter_map(length_px)
        .nth(2);
    !shadow.contains("inset") && blur.is_some_and(|px| px >= MIN_BLUR_PX)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks() {
        let border = declared(block, "border").filter(|d| is_hairline(&d.normalized));
        let shadow = declared(block, "box-shadow")
            .filter(|d| split_top(&d.normalized, |c| c == ',').any(is_wide));
        if let Some((border, _)) = border.zip(shadow) {
            let message = "a 1px border outlines a box that already has a wide, soft shadow";
            report(rule, ctx, style, border.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn needs_both_the_hairline_and_the_wide_blur() {
        let cases = [
            (
                "a { border: 1px solid #eee; box-shadow: 0 20px 40px #0001 }",
                1,
            ),
            (
                "a { box-shadow: 0 1px 2px #000, 0 9px 60px #0001; border: 1px solid }",
                1,
            ),
            (
                "a { border: 1px solid #eee; box-shadow: 0 1px 3px #0001 }",
                0,
            ),
            (
                "a { border: 2px solid #eee; box-shadow: 0 20px 40px #0001 }",
                0,
            ),
            (
                "a { border: 1px solid #eee; box-shadow: inset 0 0 40px #0001 }",
                0,
            ),
            (
                "a { border: 1px solid #eee } b { box-shadow: 0 20px 40px #0001 }",
                0,
            ),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { border: 1px solid; box-shadow: 0 9px 30px #000 }", 1),
                ("a { border: 1px solid; box-shadow: 0 9px 29px #000 }", 0),
                ("a { border: 1px none; box-shadow: 0 9px 40px #000 }", 0),
                (
                    "a { border: .0625rem solid; box-shadow: 0 9px 40px #000 }",
                    1,
                ),
                (
                    "a { border: 1px solid transparent; box-shadow: 0 9px 40px #000 }",
                    0,
                ),
                (
                    "a { border: 1px solid rgba(0, 0, 0, 0); box-shadow: 0 9px 40px #000 }",
                    0,
                ),
            ],
        );
    }
}
