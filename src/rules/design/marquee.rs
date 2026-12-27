use super::{
    motion::{is_animation, motion_named, Motion},
    report,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Decl;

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
    let scrolls =
        |d: &&Decl| is_animation(&d.property) && motion_named(&d.normalized) == Motion::Marquee;
    for d in style.blocks().filter_map(|b| b.iter().find(scrolls)) {
        let message = format!("{}: {} scrolls content on its own", d.property, d.value);
        report(rule, ctx, style, d.start, message, FIX, out);
    }
    for element in &style.markup.elements {
        let animated = element.classes.iter().find(|t| {
            let name = t.utility.strip_prefix("animate-");
            name.is_some_and(|n| motion_named(n) == Motion::Marquee)
        });
        let tag = element.is(&["marquee"]).then_some(element.start);
        if let Some(start) = animated.map(|t| t.start).or(tag) {
            report(
                rule,
                ctx,
                style,
                start,
                "this strip scrolls on its own",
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

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { animation-name: marquee }", 1),
                ("a { animation: sticker 1s }", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Html,
            &[("<div class=\"animate-ticker\">x</div>", 1)],
        );
    }
}
