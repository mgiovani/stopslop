use super::{report, text_colors::text_on_fill};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP103",
    name: "Low contrast text",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const FIX: &str = "move the text and fill apart, to 4.5:1 or 3:1 for large text";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, element) in markup.elements.iter().enumerate() {
        // icons need less contrast than words
        if markup.texts_within(i).is_empty() {
            continue;
        }
        for pair in text_on_fill(element) {
            if pair.is_unreadable() {
                let message = format!(
                    "{} on {} has a contrast of {:.1}:1",
                    pair.text.text, pair.fill.text, pair.ratio
                );
                report(rule, ctx, style, pair.text.start, message, FIX, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn measures_palette_text_on_a_palette_fill() {
        assert_class_counts(
            &RULE,
            &[
                ("bg-white text-gray-400", 1),
                ("bg-green-500 text-white", 1),
                ("bg-green-500 text-white text-4xl", 1),
                ("bg-blue-500 text-white text-2xl", 0),
                ("bg-blue-700 text-white", 0),
                ("bg-white/50 text-gray-400", 0),
                ("bg-white text-gray-400 opacity-90", 0),
                ("bg-white hover:text-gray-400", 0),
                ("bg-card text-gray-400", 0),
                ("text-gray-400", 0),
            ],
        );
    }

    #[test]
    fn branches_and_icons_stay_quiet() {
        let cases = [
            (
                "const a = <p className={on ? \"bg-green-500\" : \"text-white\"}>x</p>;\n",
                0,
            ),
            (
                "const a = <p className={on ? \"bg-green-500 text-white\" : \"\"}>x</p>;\n",
                1,
            ),
            (
                "const a = <p className=\"bg-green-500 text-white\"><Check /></p>;\n",
                0,
            ),
            (
                "const a = <p className=\"bg-green-500 text-white\">{label}</p>;\n",
                1,
            ),
        ];
        assert_counts(&RULE, Lang::Tsx, &cases);
    }
}
