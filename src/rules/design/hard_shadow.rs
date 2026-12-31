use super::{declared, first_in_lists, length_px, report, split_top};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP097",
    name: "Hard offset shadow",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_OFFSET_PX: f32 = 4.0;
const FIX: &str = "use a soft shadow, unless the whole design is this blunt";

fn is_hard(shadow: &str) -> bool {
    let lengths: Vec<f32> = split_top(shadow, |c| c.is_whitespace() || c == '_')
        .filter_map(length_px)
        .collect();
    let [x, y, blur, ..] = lengths[..] else {
        return false;
    };
    !shadow.contains("inset") && blur == 0.0 && x.abs() >= MIN_OFFSET_PX && y.abs() >= MIN_OFFSET_PX
}

fn arbitrary_shadow(utility: &str) -> Option<&str> {
    utility.strip_prefix("shadow-[")?.strip_suffix(']')
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let shadows = style.blocks().filter_map(|b| declared(b, "box-shadow"));
    for d in shadows.filter(|d| split_top(&d.normalized, |c| c == ',').any(is_hard)) {
        let message = format!("{}: {} drops a hard, unblurred shadow", d.property, d.value);
        report(rule, ctx, style, d.start, message, FIX, out);
    }
    let is_token_hard = |t: &ClassToken| arbitrary_shadow(t.utility).is_some_and(is_hard);
    for token in first_in_lists(style, is_token_hard) {
        let message = format!("{} drops a hard, unblurred shadow", token.text);
        report(rule, ctx, style, token.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn needs_both_offsets_and_no_blur() {
        let cases = [
            ("a { box-shadow: 6px 6px 0 #000 }", 1),
            ("a { box-shadow: 6px 6px 0 0 #000 }", 1),
            ("a { box-shadow: 0 6px 0 #000 }", 0),
            ("a { box-shadow: 6px 6px 8px #000 }", 0),
            ("a { box-shadow: 2px 2px 0 #000 }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(
            &RULE,
            &[
                ("shadow-[4px_4px_0_0_#000]", 1),
                ("shadow-[0_4px_0_#000]", 0),
                ("shadow-lg", 0),
            ],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { box-shadow: inset 6px 6px 0 #000 }", 0),
                ("a { box-shadow: -6px -6px 0 #000 }", 1),
                ("a { box-shadow: 4px 4px 0 #000 }", 1),
                ("a { box-shadow: 3px 3px 0 #000 }", 0),
                ("a { box-shadow: 0 0 0 #000, 6px 6px 0 #000 }", 1),
                (
                    "a { -webkit-box-shadow: 6px 6px 0 #000; box-shadow: 6px 6px 0 #000 }",
                    1,
                ),
            ],
        );
    }
}
