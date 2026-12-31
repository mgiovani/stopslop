use super::{
    hue_utility,
    palette_sprawl::HUES,
    report,
    text_colors::{colors_its_text, text_on_fill},
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP104",
    name: "Gray text on a colored fill",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const GRAYS: [&str; 5] = ["gray", "slate", "zinc", "neutral", "stone"];
const PALE: [&str; 3] = ["-50", "-100", "-200"];
const NEAR_BLACK: [&str; 2] = ["-900", "-950"];
const FIX: &str = "use a lighter or darker shade of the fill's own hue";

fn hue_of(utility: &str) -> &str {
    hue_utility(utility).map_or("", |(_, hue)| hue)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    let elements = markup.elements.iter().enumerate();
    for (i, pair) in elements.flat_map(|(i, e)| text_on_fill(e).map(move |pair| (i, pair))) {
        let (text, fill) = (pair.text.utility, pair.fill.utility);
        let is_gray =
            GRAYS.contains(&hue_of(text)) && !NEAR_BLACK.iter().any(|s| text.ends_with(s));
        let is_colored = HUES.contains(&hue_of(fill)) && !PALE.iter().any(|s| fill.ends_with(s));
        // unreadable pairs belong to the contrast rule
        if is_colored && is_gray && !pair.is_unreadable() && colors_its_text(markup, i) {
            let message = format!("{} looks washed out on {}", pair.text.text, pair.fill.text);
            report(rule, ctx, style, pair.text.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_class_counts;

    #[test]
    fn flags_readable_gray_on_a_strong_hue() {
        assert_class_counts(
            &RULE,
            &[
                ("bg-blue-800 text-gray-200", 1),
                ("bg-yellow-300 text-slate-800", 1),
                ("bg-emerald-500 text-slate-950", 0),
                ("bg-blue-50 text-gray-700", 0),
                ("bg-gray-800 text-gray-200", 0),
                ("bg-blue-800 text-blue-100", 0),
                ("bg-blue-500 text-gray-400", 0),
                ("bg-yellow-300 text-slate-900", 0),
                ("bg-blue-100 text-gray-700", 0),
                ("bg-blue-200 text-gray-800", 0),
                ("bg-blue-800 text-neutral-200", 1),
                ("bg-blue-800 text-stone-200", 1),
            ],
        );
    }

    #[test]
    fn a_gray_icon_is_not_gray_text() {
        let icon = "<i class=\"bg-blue-800 text-gray-200\"><svg></svg></i>\n";
        assert!(crate::testing::lint(&RULE, Lang::Html, icon).is_empty());
    }
}
