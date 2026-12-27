use super::{
    motion::{is_animation, motion_named, Motion},
    report,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP095",
    name: "Auto-scrolling strip",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "show the items in a still row or grid";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in style.decls.iter().filter(|d| is_animation(&d.property)) {
        if motion_named(&d.normalized) == Motion::Marquee {
            let message = format!("{}: {} scrolls content on its own", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for element in &style.markup.elements {
        let animated = element.classes.iter().find(|t| {
            let name = t.utility.strip_prefix("animate-");
            name.is_some_and(|n| motion_named(n) == Motion::Marquee)
        });
        let start = animated.map(|t| t.start);
        if element.is(&["marquee"]) || start.is_some() {
            let message = "this strip scrolls on its own";
            report(
                rule,
                ctx,
                style,
                start.unwrap_or(element.start),
                message,
                FIX,
                out,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_the_tag_the_class_and_the_keyframes() {
        let html = [
            ("<marquee>news</marquee>", 1),
            ("<div class=\"animate-marquee\">x</div>", 1),
            ("<div class=\"marquee\">x</div>", 0),
        ];
        assert_counts(&RULE, Lang::Html, &html);
        let css = [
            ("a { animation: ticker 20s linear infinite }", 1),
            (".marquee { color: red }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &css);
    }
}
