use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP075",
    name: "Skipped heading level",
    tier: Tier::B,
    langs: &[Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let mut previous = None;
    for element in &style.markup.elements {
        // another component starts its own outline
        if element.parent.is_none() {
            previous = None;
        }
        let Some(level) = element.heading_level() else {
            continue;
        };
        if let Some(before) = previous.filter(|p| level > p + 1) {
            let message = format!("h{level} follows h{before}, skipping a heading level");
            let fix = format!("use h{} and set the size with classes", before + 1);
            report(rule, ctx, style, element.start, message, &fix, out);
        }
        previous = Some(level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    fn count(body: &str) -> usize {
        let src = format!("const a = <main>{body}</main>;\n");
        lint(&RULE, Lang::Tsx, &src).len()
    }

    #[test]
    fn flags_a_jump_of_two_levels() {
        assert_eq!(count("<h1>a</h1><h3>b</h3>"), 1);
        assert_eq!(count("<h2>a</h2><div><h4>b</h4></div>"), 1);
    }

    #[test]
    fn steps_climbs_first_headings_and_other_components_stay_quiet() {
        assert_eq!(count("<h1>a</h1><h2>b</h2><h3>c</h3><h2>d</h2>"), 0);
        assert_eq!(count("<h4>a</h4><h1>b</h1>"), 0);
        let two = "const a = <h1>x</h1>;\nconst b = <div><h3>y</h3></div>;\n";
        assert!(lint(&RULE, Lang::Tsx, two).is_empty());
    }
}
