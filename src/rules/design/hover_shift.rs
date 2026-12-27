use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP115",
    name: "Hover that moves the layout",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const RESIZING: [&str; 10] = [
    "border-width",
    "font-size",
    "font-weight",
    "height",
    "letter-spacing",
    "margin",
    "padding",
    "width",
    "margin-top",
    "margin-left",
];
const UTILITIES: [&str; 10] = [
    "font-bold",
    "font-semibold",
    "font-medium",
    "border-2",
    "border-4",
    "tracking-wide",
    "tracking-wider",
    "text-lg",
    "text-xl",
    "text-2xl",
];
const FIX: &str = "change color, shadow or underline, which take no space";

fn resizes(token: &ClassToken) -> bool {
    let hovers = token.variant.split(':').any(|v| v == "hover");
    let pads = ["p-", "px-", "py-"];
    hovers
        && (UTILITIES.contains(&token.utility) || pads.iter().any(|p| token.utility.starts_with(p)))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in style
        .decls
        .iter()
        .filter(|d| d.selector.ends_with(":hover"))
    {
        if RESIZING.contains(&&*d.property) {
            let message = format!("{}: {} pushes its neighbors on hover", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for list in style.class_lists() {
        if let Some(token) = list.iter().find(|t| resizes(t)) {
            let message = format!("{} pushes its neighbors on hover", token.text);
            report(rule, ctx, style, token.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_size_changes_under_hover() {
        let cases = [
            ("a:hover { font-weight: 700 }", 1),
            ("a:hover { padding: 12px }", 1),
            ("a:hover { color: red }", 0),
            ("a:hover .menu { height: 12px }", 0),
            ("a { padding: 12px }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(
            &RULE,
            &[
                ("hover:font-bold", 1),
                ("hover:px-6", 1),
                ("hover:underline", 0),
                ("group-hover:font-bold", 0),
                ("font-bold", 0),
            ],
        );
    }
}
