use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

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

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for link in style
        .markup
        .elements
        .iter()
        .filter(|e| e.is(&["a", "Link"]))
    {
        // a handler makes it a button in disguise
        let acts = link.has_spread || link.attr("onclick").is_some() || link.attr("role").is_some();
        let target = link.attr("href").filter(|_| !acts);
        if let Some(href) = target.filter(|a| matches!(a.value.trim(), "#" | "")) {
            let message = "this link goes nowhere";
            report(rule, ctx, style, href.start, message, FIX, out);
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
}
