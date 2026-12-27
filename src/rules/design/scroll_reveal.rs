use super::{motion::motion_prop, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP090",
    name: "Everything fades in on scroll",
    tier: Tier::B,
    langs: &[Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MAX_REVEALS: usize = 2;
const FIX: &str = "show content at once and animate one moment";

fn reveals(element: &Element) -> bool {
    let initial = element.attr("initial");
    let is_hidden = initial.is_some_and(|a| motion_prop(a.value, "opacity") == Some(0.0));
    // modals and tabs fade out again
    let is_toggled = element.attr("exit").is_some();
    element.attr("whileInView").is_some() || is_hidden && !is_toggled
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let mut found = style.markup.elements.iter().filter(|e| reveals(e));
    if let Some(extra) = found.nth(MAX_REVEALS) {
        let count = MAX_REVEALS + 1 + found.count();
        let message = format!("{count} elements start hidden and fade into view");
        report(rule, ctx, style, extra.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_counts, lint};

    fn count(tag: &str, times: usize) -> usize {
        let src = format!("const a = <main>{}</main>;\n", tag.repeat(times));
        lint(&RULE, Lang::Tsx, &src).len()
    }

    #[test]
    fn flags_the_third_reveal_once() {
        let fade = "<motion.p initial={{ opacity: 0, y: 20 }}>x</motion.p>";
        assert_eq!(count(fade, 4), 1);
        assert_eq!(count(fade, 2), 0);
        assert_eq!(count("<motion.p whileInView={{ y: 0 }}>x</motion.p>", 3), 1);
        assert_eq!(
            count("<motion.p initial={{ opacity: 0.5 }}>x</motion.p>", 3),
            0
        );
        assert_eq!(count("<motion.p initial={false}>x</motion.p>", 3), 0);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <p><m.p initial={{ opacity: 0 }} /><m.p initial={{ opacity: 0 }} /><m.p initial={{ opacity: 0 }} /></p>;", 1),
                ("const a = <p><m.p initial={{ opacity: 1 }} /><m.p initial={{ opacity: 1 }} /><m.p initial={{ opacity: 1 }} /></p>;", 0),
                ("const a = <p><m.p initial={{ opacity: 0.5 }} /><m.p initial={{ opacity: 0.5 }} /><m.p initial={{ opacity: 0.5 }} /></p>;", 0),
                ("const a = <p><m.p initial={{ opacity: 0 }} exit={{ opacity: 0 }} /><m.p initial={{ opacity: 0 }} exit={{ opacity: 0 }} /><m.p initial={{ opacity: 0 }} exit={{ opacity: 0 }} /></p>;", 0),
            ],
        );
    }
}
