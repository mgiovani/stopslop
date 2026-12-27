use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP113",
    name: "Justified text",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "align it to the start";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let aligned = style.decls.iter().filter(|d| d.property == "text-align");
    let declared = aligned
        .filter(|d| d.normalized.starts_with("justify"))
        .map(|d| d.start);
    let utilities = style
        .class_lists()
        .flatten()
        .filter(|t| t.utility == "text-justify")
        .map(|t| t.start);
    for start in declared.chain(utilities) {
        let message = "justified text opens uneven gaps between words";
        report(rule, ctx, style, start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_declarations_and_utilities() {
        let cases = [
            ("p { text-align: justify }", 1),
            ("p { text-align: left }", 0),
            ("p { justify-content: center }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(&RULE, &[("text-justify", 1), ("justify-between", 0)]);
    }
}
