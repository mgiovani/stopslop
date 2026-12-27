use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{Element, Markup};
pub static RULE: RuleDef = RuleDef {
    code: "SLOP099",
    name: "Illustration built from basic shapes",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const SHAPES: [&str; 5] = ["circle", "ellipse", "line", "polygon", "rect"];
const MIN_SHAPES: usize = 8;
const MIN_VIEW: f32 = 100.0;
const FIX: &str = "use real artwork, or leave the space empty";

fn is_large(svg: &Element) -> bool {
    let view = svg.attr("viewBox").map_or("", |a| a.value);
    let width = view.split_whitespace().nth(2);
    width.is_some_and(|w| w.parse::<f32>().is_ok_and(|w| w >= MIN_VIEW))
}

// labels and data make it a chart
fn is_chart(markup: &Markup, index: usize) -> bool {
    markup.descendants(index).iter().any(|e| e.is(&["text"]))
        || markup.texts_within(index).iter().any(|t| t.is_dynamic)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, svg) in markup.elements.iter().enumerate() {
        if !svg.is(&["svg"]) || !is_large(svg) || is_chart(markup, i) {
            continue;
        }
        let shapes = markup
            .descendants(i)
            .iter()
            .filter(|e| e.is(&SHAPES))
            .count();
        if shapes >= MIN_SHAPES {
            let message = format!("this large drawing is {shapes} basic shapes");
            report(rule, ctx, style, svg.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_counts, lint};

    fn count(view: &str, body: &str) -> usize {
        let src = format!("<svg viewBox=\"0 0 {view} {view}\">{body}</svg>\n");
        lint(&RULE, Lang::Html, &src).len()
    }

    #[test]
    fn flags_large_drawings_made_of_shapes() {
        let shapes = "<circle r=\"4\"/>".repeat(8);
        assert_eq!(count("400", &shapes), 1);
        assert_eq!(count("24", &shapes), 0);
        assert_eq!(count("400", &"<rect/>".repeat(7)), 0);
        assert_eq!(count("400", &"<path d=\"M0 0\"/>".repeat(9)), 0);
        assert_eq!(count("400", &format!("{shapes}<text>May</text>")), 0);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<svg viewBox=\"0 0 100 100\"><rect/><rect/><rect/><rect/><rect/><rect/><rect/><rect/></svg>", 1),
                ("<svg viewBox=\"0 0 99 99\"><rect/><rect/><rect/><rect/><rect/><rect/><rect/><rect/></svg>", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <svg viewBox=\"0 0 400 400\"><rect /><rect /><rect /><rect /><rect /><rect /><rect /><rect />{label}</svg>;", 0),
            ],
        );
    }
}
