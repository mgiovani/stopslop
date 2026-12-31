use super::{findings::is_body_copy, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP111",
    name: "Tight line height in body text",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const SPACINGS: [&str; 2] = ["leading-none", "leading-tight"];
const FIX: &str = "use leading-normal or leading-relaxed for paragraphs";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let markup = &style.markup;
    for (i, element) in markup.elements.iter().enumerate() {
        if !is_body_copy(markup, i) {
            continue;
        }
        if let Some(token) = element.resting().find(|t| SPACINGS.contains(&t.utility)) {
            let message = format!("{} packs the lines of a paragraph together", token.text);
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
            ("p", "leading-tight", &*long, 1),
            ("h2", "leading-tight", &*long, 0),
            ("p", "leading-tight", "Tides", 0),
            ("p", "leading-relaxed", &*long, 0),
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
                ("<p class=\"leading-none\">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</p>", 1),
                ("<li class=\"leading-none\">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</li>", 1),
                ("<p class=\"leading-none\">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</p>", 0),
                ("<p class=\"md:leading-none\">aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa</p>", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <p className=\"leading-none\">{copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.copy.body}</p>;", 0),
            ],
        );
    }
}
