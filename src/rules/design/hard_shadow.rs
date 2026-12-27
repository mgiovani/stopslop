use super::{length_px, report, split_top};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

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
    for d in style.decls.iter().filter(|d| d.property == "box-shadow") {
        if split_top(&d.normalized, |c| c == ',').any(is_hard) {
            let message = format!("{}: {} drops a hard, unblurred shadow", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for list in style.class_lists() {
        let hard = |u: &str| arbitrary_shadow(u).is_some_and(is_hard);
        if let Some(token) = list.iter().find(|t| hard(t.utility)) {
            let message = format!("{} drops a hard, unblurred shadow", token.text);
            report(rule, ctx, style, token.start, message, FIX, out);
        }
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
}
