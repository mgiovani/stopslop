use super::{is_component, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;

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

const TITLED: [&str; 4] = ["Header", "Heading", "Section", "Title"];

// `<Section title>` may render the missing level
fn may_hold_a_heading(element: &Element) -> bool {
    let has_title = element.attr("title").is_some() || element.attr("heading").is_some();
    is_component(element) && (has_title || TITLED.iter().any(|t| element.tag.ends_with(t)))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let elements = &style.markup.elements;
    // each component and prop has its own outline
    let mut roots = Vec::with_capacity(elements.len());
    let mut previous: Option<(usize, usize)> = None;
    let mut end = 0;
    for (i, element) in elements.iter().enumerate() {
        let root = element.parent.map_or(i, |p| roots[p]);
        roots.push(root);
        if may_hold_a_heading(element) {
            previous = None;
        }
        let Some(level) = element.heading_level() else {
            continue;
        };
        // `a ? <h1 /> : <h3 />` renders only one
        let gap = ctx.source.get(end..element.start).unwrap_or_default();
        let is_other_branch =
            gap.trim_matches(|c: char| c.is_whitespace() || "()".contains(c)) == ":";
        end = element.end;
        let before =
            previous.filter(|(r, before)| *r == root && level > before + 1 && !is_other_branch);
        if let Some((_, before)) = before {
            let message = format!("h{level} follows h{before}, skipping a heading level");
            let fix = format!("use h{} and set the size with classes", before + 1);
            report(rule, ctx, style, element.start, message, &fix, out);
        }
        previous = Some((root, level));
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

    #[test]
    fn motion_tags_titled_components_and_props_fill_the_gap() {
        assert_eq!(count("<h1>a</h1><motion.h2>b</motion.h2><h3>c</h3>"), 0);
        assert_eq!(count("<h1>a</h1><motion.h3>c</motion.h3>"), 1);
        assert_eq!(count("<h1>a</h1><Block title=\"b\"><h3>c</h3></Block>"), 0);
        assert_eq!(count("<h1>a</h1><CardTitle>b</CardTitle><h3>c</h3>"), 0);
        assert_eq!(
            count("<h1>a</h1><Tabs head={<h2>b</h2>} foot={<h4>c</h4>} />"),
            0
        );
        assert_eq!(count("<h1>a</h1><Zap /><h3>c</h3>"), 1);
    }

    #[test]
    fn branches_of_one_condition_never_render_together() {
        assert_eq!(count("{on ? <h1>a</h1> : <h3>b</h3>}"), 0);
        assert_eq!(count("{on ? (\n<h1>a</h1>\n) : (\n<h3>b</h3>\n)}"), 0);
        assert_eq!(count("<h1>a</h1>: <h3>b</h3>"), 0);
        assert_eq!(count("{on ? <h1>a</h1> : null}<h3>b</h3>"), 1);
    }

    #[test]
    fn html_is_left_out() {
        assert!(!RULE.langs.contains(&Lang::Html));
    }
}
