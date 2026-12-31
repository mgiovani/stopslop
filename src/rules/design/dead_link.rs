use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP121",
    name: "Link to nowhere",
    tier: Tier::B,
    langs: &[Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const FIX: &str = "link the real page, or use a button for an action";

const HANDLERS: [&str; 14] = [
    "data-bs-toggle",
    "data-toggle",
    "onclick",
    "onclickcapture",
    "onkeydown",
    "onkeyup",
    "onmousedown",
    "onmouseup",
    "onpointerdown",
    "onpointerup",
    "onpress",
    "ontouchend",
    "ontouchstart",
    "role",
];

fn acts(element: &Element) -> bool {
    element.has_spread || HANDLERS.iter().any(|h| element.attr(h).is_some())
}

fn is_dead(href: &str) -> bool {
    let href = href.trim();
    matches!(href, "#" | "") || href.starts_with("javascript:")
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, link) in markup.elements.iter().enumerate() {
        // `is` would take `<link>` too
        if !matches!(link.tag, "a" | "Link") {
            continue;
        }
        let Some(href) = link.attr("href").filter(|a| is_dead(a.value)) else {
            continue;
        };
        // `asChild` hands the wrapper's handler down
        let parent = link.parent.map(|p| &markup.elements[p]);
        let is_wired = parent.is_some_and(|p| p.attr("asChild").is_some());
        // a handler makes it a button in disguise
        if !is_wired && !acts(link) && !markup.children(i).any(acts) {
            report(
                rule,
                ctx,
                style,
                href.start,
                "this link goes nowhere",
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
    fn flags_placeholder_targets_without_a_handler() {
        let cases = [
            ("const a = <a href=\"#\">Terms</a>;\n", 1),
            ("const a = <Link href=\"#\">Terms</Link>;\n", 1),
            ("const a = <a href=\"#top\">Up</a>;\n", 0),
            ("const a = <a href=\"#\" onClick={open}>Open</a>;\n", 0),
            ("const a = <a href={url}>Terms</a>;\n", 0),
        ];
        assert_counts(&RULE, Lang::Tsx, &cases);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <a href=\"\">Terms</a>;", 1),
                ("const a = <a href={\"#\"}>Terms</a>;", 1),
                ("const a = <a href=\"javascript:void(0)\">Terms</a>;", 1),
                ("const a = <a href={url || \"#\"}>Terms</a>;", 0),
                ("const a = <a href=\"#\" role=\"button\">Open</a>;", 0),
                ("const a = <a href=\"#\" {...props}>Open</a>;", 0),
                ("const a = <a href=\"#\" onKeyDown={go}>Open</a>;", 0),
                ("const a = <a href=\"#\" onMouseUp={go}>Open</a>;", 0),
                ("const a = <a href=\"#\" onMouseEnter={glow}>Open</a>;", 1),
                (
                    "const a = <a href=\"#\" data-bs-toggle=\"dropdown\">Open</a>;",
                    0,
                ),
                ("const a = <link rel=\"preload\" href=\"\" />;", 0),
                (
                    "const a = <Trigger asChild><a href=\"#\">Menu</a></Trigger>;",
                    0,
                ),
                (
                    "const a = <Link href=\"#\" passHref><a onClick={open}>Open</a></Link>;",
                    0,
                ),
            ],
        );
    }
}
