use super::{
    report,
    text_colors::{colors_its_text, text_on_fill},
};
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
        for pair in text_on_fill(element) {
            // icons need less contrast than words
            if pair.is_unreadable() && colors_its_text(markup, i) {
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

    #[test]
    fn thresholds_sit_just_under_wcag() {
        assert_class_counts(
            &RULE,
            &[
                ("bg-sky-600 text-white", 1),
                ("bg-gray-100 text-gray-500", 0),
                ("bg-sky-500 text-white text-2xl", 1),
                ("bg-amber-600 text-white text-2xl", 0),
                ("bg-green-600 text-white text-xl", 1),
                ("bg-green-600 text-white text-xl font-bold", 0),
                ("bg-green-600 text-white text-4xl/tight", 0),
                ("bg-green-600 text-white text-[40px]", 0),
                ("bg-green-600 text-white text-[1.25rem] font-bold", 0),
                ("bg-green-600 text-white text-[1.25rem]", 1),
                (
                    "{% if on %} bg-green-500 {% else %} text-white {% endif %}",
                    0,
                ),
            ],
        );
    }

    #[test]
    fn blends_and_ambiguous_colors_stay_quiet() {
        let quiet = [
            "bg-gradient-to-r",
            "bg-linear-to-r",
            "bg-radial from-black",
            "bg-conic",
            "bg-[linear-gradient(90deg,#000,#111)]",
            "bg-[url(/hero.jpg)]",
            "bg-opacity-50",
            "text-opacity-50",
            "bg-clip-text",
            "text-gray-900",
            "bg-black",
        ];
        for extra in quiet {
            let class = format!("bg-white text-gray-400 {extra}");
            assert_class_counts(&RULE, &[(&class, 0)]);
        }
    }

    #[test]
    fn only_text_that_wears_the_pair_counts() {
        let on_green = |attrs: &str, body: &str| {
            format!("const a = <p {attrs} className=\"bg-green-500 text-white\">{body}</p>;\n")
        };
        let count = |src: &str| crate::testing::lint(&RULE, Lang::Tsx, src).len();
        for (body, expected) in [
            ("<b className=\"text-sm\">x</b>", 1),
            ("<b className=\"text-black\">x</b>", 0),
            ("<b className=\"bg-card\"><i>x</i></b>", 0),
            ("<b className=\"text-black\">x</b> y", 1),
            ("<Check /><b className=\"sr-only\">Done</b>", 0),
            ("<Button>x</Button>", 0),
            ("{on ? <Check /> : <X />}", 0),
            ("{on && <Check />}", 0),
            ("{all.map((x) => <b className=\"text-black\">{x}</b>)}", 0),
            ("{all.map((x) => <b>{x}</b>)}", 1),
            ("<b style={{ color: \"#000\" }}>x</b>", 0),
        ] {
            assert_eq!(count(&on_green("", body)), expected, "{body}");
        }
        for attrs in ["disabled", "aria-hidden", "style={{ backgroundColor: c }}"] {
            assert_eq!(count(&on_green(attrs, "x")), 0, "{attrs}");
        }
        assert_eq!(count(&on_green("style={{ width: 1 }}", "x")), 1);
        let split =
            "const a = <h1 className={cn(\"text-4xl\", \"bg-green-600 text-white\")}>x</h1>;\n";
        assert_eq!(count(split), 0);
    }
}
