use super::{findings::is_body_copy, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP112",
    name: "Wide letter spacing in body text",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const SPACINGS: [&str; 3] = ["tracking-wide", "tracking-wider", "tracking-widest"];
const FIX: &str = "leave body text at its normal spacing";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, element) in markup.elements.iter().enumerate() {
        if element.has("uppercase") || !is_body_copy(markup, i) {
            continue;
        }
        if let Some(token) = element.resting().find(|t| SPACINGS.contains(&t.utility)) {
            let message = format!("{} pulls the words of a paragraph apart", token.text);
            report(rule, ctx, style, token.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_counts, lint};

    #[test]
    fn flags_running_text_only() {
        let long = "tide ".repeat(20);
        for (tag, class, text, count) in [
            ("p", "tracking-wider", &*long, 1),
            ("h2", "tracking-wider", &*long, 0),
            ("p", "tracking-wider", "Tides", 0),
            ("p", "uppercase tracking-wider", &*long, 0),
        ] {
            let src = format!("<{tag} class=\"{class}\">{text}</{tag}>\n");
            assert_eq!(lint(&RULE, Lang::Html, &src).len(), count, "{tag} {class}");
        }
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<p class=\"tracking-widest\">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</p>", 1),
                ("<li class=\"tracking-widest\">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</li>", 1),
                ("<p class=\"tracking-widest\">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</p>", 0),
                ("<p class=\"md:tracking-widest\">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</p>", 0),
            ],
        );
    }
}
