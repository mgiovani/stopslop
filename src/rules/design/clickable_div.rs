use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP119",
    name: "Clickable element without a role",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const PLAIN: [&str; 6] = ["div", "li", "p", "section", "span", "td"];
const HELPERS: [&str; 5] = ["role", "tabindex", "onkeydown", "onkeyup", "onkeypress"];
const FIX: &str = "use a button or a link";

// a click outside a dialog closes it
fn is_backdrop(element: &Element) -> bool {
    element.has("inset-0")
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for element in style
        .markup
        .elements
        .iter()
        .filter(|e| PLAIN.contains(&e.tag))
    {
        let click = element
            .attr("onclick")
            .filter(|a| !a.value.contains("stopPropagation"));
        let is_helped = element.has_spread || HELPERS.iter().any(|h| element.attr(h).is_some());
        if let Some(click) = click.filter(|_| !is_helped && !is_backdrop(element)) {
            let message = format!("the keyboard cannot reach this clickable {}", element.tag);
            report(rule, ctx, style, click.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_plain_tags_that_only_answer_a_mouse() {
        let cases = [
            ("const a = <div onClick={open}>x</div>;\n", 1),
            (
                "const a = <div role=\"button\" onClick={open}>x</div>;\n",
                0,
            ),
            ("const a = <div tabIndex={0} onClick={open}>x</div>;\n", 0),
            (
                "const a = <div onClick={(e) => e.stopPropagation()}>x</div>;\n",
                0,
            ),
            (
                "const a = <div className=\"fixed inset-0\" onClick={close} />;\n",
                0,
            ),
            ("const a = <button onClick={open}>x</button>;\n", 0),
            ("const a = <Row onClick={open}>x</Row>;\n", 0),
        ];
        assert_counts(&RULE, Lang::Tsx, &cases);
    }
}
