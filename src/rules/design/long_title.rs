use super::{anchor, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP106",
    name: "Oversized long title",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const HUGE: [&str; 4] = ["text-6xl", "text-7xl", "text-8xl", "text-9xl"];
const MIN_CHARS: usize = 40;
const FIX: &str = "shorten the title or set it smaller";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, title) in markup.elements.iter().enumerate() {
        // breakpoint sizes count: desktop is where it shows
        let is_huge = title.classes.iter().any(|t| HUGE.contains(&t.utility));
        if !title.is(&["h1"]) || !is_huge {
            continue;
        }
        let fixed = markup.texts_within(i).iter().filter(|t| !t.is_dynamic);
        let chars: usize = fixed.map(|t| t.text.chars().count()).sum();
        if chars >= MIN_CHARS {
            let message = format!("a {chars}-character title fills the screen at this size");
            report(rule, ctx, style, anchor(title), message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    #[test]
    fn needs_both_length_and_size() {
        let long = "Tide tables for every small harbor on the coast";
        for (class, text, count) in [
            ("text-4xl md:text-7xl", long, 1),
            ("text-7xl", "Tide tables", 0),
            ("text-4xl", long, 0),
        ] {
            let src = format!("<h1 class=\"{class}\">{text}</h1>\n");
            assert_eq!(lint(&RULE, Lang::Html, &src).len(), count, "{class} {text}");
        }
    }
}
