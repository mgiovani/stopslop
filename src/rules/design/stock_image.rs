use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP126",
    name: "Placeholder or stock image",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

// the placeholder rule owns placehold.co and friends
const HOSTS: [&str; 4] = [
    "images.pexels.com",
    "images.unsplash.com",
    "picsum.photos",
    "placeholder.svg",
];
const FIX: &str = "use a picture of the real product, place or person";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for element in &style.markup.elements {
        let Some(source) = element.attr("src") else {
            continue;
        };
        if let Some(host) = HOSTS.iter().find(|h| source.value.contains(**h)) {
            let message = format!("this image comes from {host}");
            report(rule, ctx, style, source.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_known_filler_sources() {
        let cases = [
            (
                "<img src=\"https://images.unsplash.com/photo-1\" alt=\"\">",
                1,
            ),
            ("<img src=\"/placeholder.svg\" alt=\"\">", 1),
            ("<img src=\"/pier.jpg\" alt=\"\">", 0),
            ("<a href=\"https://picsum.photos\">Photos</a>", 0),
        ];
        assert_counts(&RULE, Lang::Html, &cases);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[(
                "<img src=\"https://images.pexels.com/photos/1.jpg\" alt=\"\">",
                1,
            )],
        );
    }
}
