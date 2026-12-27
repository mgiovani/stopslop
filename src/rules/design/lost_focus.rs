use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{ClassToken, Decl};
pub static RULE: RuleDef = RuleDef {
    code: "SLOP120",
    name: "Focus outline removed",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const SIGNALS: [&str; 5] = [
    "background",
    "border",
    "box-shadow",
    "outline",
    "text-decoration",
];
const FIX: &str = "show focus another way, such as focus-visible:ring-2";

fn removes(d: &Decl) -> bool {
    d.property == "outline" && matches!(&*d.normalized, "none" | "0" | "0px")
}

// `:focus:not(:focus-visible)` spares the keyboard
fn loses_focus(selector: &str) -> bool {
    selector.contains(":focus") && !selector.contains(":not(:focus-visible)")
}

fn shows_focus(d: &Decl) -> bool {
    !removes(d) && SIGNALS.iter().any(|s| d.property.starts_with(s)) && d.normalized != "none"
}

fn marks_focus(token: &ClassToken) -> bool {
    let is_gone = matches!(
        token.utility,
        "outline-none" | "outline-hidden" | "outline-0"
    );
    let is_offset = token.utility.starts_with("outline-offset-");
    token.variant.contains("focus") && !is_gone && !is_offset
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks() {
        let removed = block.iter().find(|d| removes(d) && loses_focus(d.selector));
        if let Some(d) = removed.filter(|_| !block.iter().any(shows_focus)) {
            let message = "keyboard users lose track of where they are";
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for list in style.class_lists() {
        let removed = list.iter().find(|t| {
            matches!(t.utility, "outline-none" | "outline-hidden") && t.variant.contains("focus")
        });
        if let Some(token) = removed.filter(|_| !list.iter().any(marks_focus)) {
            let message = format!("{} hides where the keyboard is", token.text);
            report(rule, ctx, style, token.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn a_replacement_signal_keeps_it_quiet() {
        let cases = [
            ("a:focus { outline: none }", 1),
            ("a:focus { outline: 0; box-shadow: 0 0 0 2px blue }", 0),
            ("a:focus { outline: 2px solid blue }", 0),
            ("a { outline: none }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(
            &RULE,
            &[
                ("p-2 focus:outline-none", 1),
                ("focus:outline-none focus:ring-2", 0),
                ("outline-none", 0),
            ],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a:focus { outline: 0px }", 1),
                ("a:focus { outline: none; box-shadow: none }", 1),
                ("a:focus { outline: none; background: #eee }", 0),
                ("a:focus { outline: none; border-color: blue }", 0),
                ("a:focus { outline: none; text-decoration: underline }", 0),
                ("a:focus:not(:focus-visible) { outline: none }", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<p class=\"focus:outline-hidden\">x</p>", 1),
                (
                    "<p class=\"focus:outline-none focus-visible:ring-2\">x</p>",
                    0,
                ),
                (
                    "<p class=\"focus:outline-none focus-visible:outline-2\">x</p>",
                    0,
                ),
                (
                    "<p class=\"focus:outline-none focus:outline-offset-2\">x</p>",
                    1,
                ),
            ],
        );
    }
}
