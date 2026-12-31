use super::{
    motion::{endless, motion_named, Motion},
    report,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP096",
    name: "Fake typing cursor",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "drop it where nobody can type";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in style.blocks().filter_map(endless) {
        let blinks = motion_named(&d.normalized) == Motion::Cursor;
        // editors draw their own caret
        if blinks && !d.selector.to_ascii_lowercase().contains("mirror") {
            let message = format!("{}: {} fakes a typing cursor", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_an_endless_blink_outside_editors() {
        let cases = [
            ("a { animation: blink 1s step-end infinite }", 1),
            ("a { animation: blink 1s 3 }", 0),
            (".CodeMirror-cursor { animation: blink 1s infinite }", 0),
            ("a { animation: pulse 1s infinite }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { animation: typing 1s infinite }", 1),
                ("a { animation: caret 1s infinite }", 1),
                ("a { animation: cursor 1s infinite }", 1),
            ],
        );
    }
}
