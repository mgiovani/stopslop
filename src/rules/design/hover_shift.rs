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

const RESIZING: [&str; 5] = [
    "font-size",
    "font-weight",
    "height",
    "letter-spacing",
    "width",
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
const SPACES: [&str; 17] = [
    "h", "m", "mb", "ml", "mr", "mt", "mx", "my", "p", "pb", "pl", "pr", "pt", "px", "py", "size",
    "w",
];
const FIX: &str = "change color, shadow or underline, which take no space";

fn takes_space(property: &str) -> bool {
    let is_border = property.starts_with("border") && property.ends_with("width");
    let is_box = property.starts_with("margin") || property.starts_with("padding");
    is_border || is_box || RESIZING.contains(&property)
}

fn resizes(token: &ClassToken) -> bool {
    let hovers = token.variant.split(':').any(|v| v == "hover");
    let prefix = token.utility.trim_start_matches('-').split_once('-');
    let is_space = prefix.is_some_and(|(p, _)| SPACES.contains(&p));
    hovers && (is_space || UTILITIES.contains(&token.utility))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in style
        .decls
        .iter()
        .filter(|d| d.selector.ends_with(":hover"))
    {
        if takes_space(&d.property) {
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

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a:hover { border-width: 2px }", 1),
                ("a:hover { border-bottom-width: 2px }", 1),
                ("a:hover { font-size: 2px }", 1),
                ("a:hover { height: 2px }", 1),
                ("a:hover { letter-spacing: 2px }", 1),
                ("a:hover { margin-bottom: 2px }", 1),
                ("a:hover { padding-left: 2px }", 1),
                ("a:hover { width: 2px }", 1),
                ("a:hover { outline-width: 2px }", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<p class=\"hover:mt-1\">x</p>", 1),
                ("<p class=\"hover:-mt-1\">x</p>", 1),
                ("<p class=\"hover:w-40\">x</p>", 1),
                ("<p class=\"hover:pl-2\">x</p>", 1),
                ("<p class=\"hover:size-8\">x</p>", 1),
                ("<p class=\"hover:border-2\">x</p>", 1),
                ("<p class=\"hover:text-lg\">x</p>", 1),
                ("<p class=\"hover:tracking-wide\">x</p>", 1),
                ("<p class=\"hover:font-medium\">x</p>", 1),
                ("<p class=\"hover:shadow-lg\">x</p>", 0),
                ("<p class=\"group-hover:p-4\">x</p>", 0),
            ],
        );
    }
}
