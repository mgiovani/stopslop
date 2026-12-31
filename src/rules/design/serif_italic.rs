use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP107",
    name: "Italic serif display text",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const DISPLAY: [&str; 7] = [
    "text-3xl", "text-4xl", "text-5xl", "text-6xl", "text-7xl", "text-8xl", "text-9xl",
];
const FIX: &str = "set the word upright, or give the whole page a serif voice";

fn is_display(element: &Element) -> bool {
    let large = |e: &Element| e.classes.iter().any(|t| DISPLAY.contains(&t.utility));
    large(element) || matches!(element.heading_level(), Some(1 | 2))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, element) in markup.elements.iter().enumerate() {
        let italic = element.resting().find(|t| t.utility == "italic");
        let title = || is_display(element) || markup.ancestors(i).any(is_display);
        if let Some(italic) = italic.filter(|_| element.has("font-serif") && title()) {
            let message = "an italic serif word dresses up the title";
            report(rule, ctx, style, italic.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_italic_serif_in_titles_only() {
        let cases = [
            (
                "<h1>Tides, <em class=\"font-serif italic\">simply</em></h1>",
                1,
            ),
            ("<p class=\"text-5xl font-serif italic\">Tides</p>", 1),
            ("<p class=\"font-serif italic\">Tides</p>", 0),
            ("<h1 class=\"font-serif\">Tides</h1>", 0),
            ("<h1 class=\"italic\">Tides</h1>", 0),
        ];
        assert_counts(&RULE, Lang::Html, &cases);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<p class=\"text-3xl font-serif italic\">x</p>", 1),
                ("<p class=\"text-4xl font-serif italic\">x</p>", 1),
                ("<p class=\"text-6xl font-serif italic\">x</p>", 1),
                ("<p class=\"text-7xl font-serif italic\">x</p>", 1),
                ("<p class=\"text-8xl font-serif italic\">x</p>", 1),
                ("<p class=\"text-9xl font-serif italic\">x</p>", 1),
                ("<p class=\"text-2xl font-serif italic\">x</p>", 0),
                ("<h2 class=\"font-serif italic\">x</h2>", 1),
                ("<h3 class=\"font-serif italic\">x</h3>", 0),
                ("<h1 class=\"font-serif hover:italic\">x</h1>", 0),
            ],
        );
    }
}
