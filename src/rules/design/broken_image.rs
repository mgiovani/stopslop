use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP116",
    name: "Image without a source",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "point src at a real file or remove the image";

// lazy loaders fill it in later
fn is_filled_later(img: &Element) -> bool {
    let sources = |name: &str| name.starts_with("data-") || name.eq_ignore_ascii_case("srcset");
    img.has_spread || img.attrs.iter().any(|a| sources(a.name))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for img in style.markup.elements.iter().filter(|e| e.is(&["img"])) {
        let source = img.attr("src").map_or("", |a| a.value.trim());
        if matches!(source, "" | "#") && !is_filled_later(img) {
            let message = "this image has no source, so it renders broken";
            report(rule, ctx, style, img.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_missing_empty_and_hash_sources() {
        let html = [
            ("<img alt=\"Pier\">", 1),
            ("<img src=\"\" alt=\"Pier\">", 1),
            ("<img src=\"#\" alt=\"Pier\">", 1),
            ("<img src=\"/pier.jpg\" alt=\"Pier\">", 0),
            ("<img data-src=\"/pier.jpg\" alt=\"Pier\">", 0),
        ];
        assert_counts(&RULE, Lang::Html, &html);
        let tsx = [
            ("const a = <img src={pier} alt=\"Pier\" />;\n", 0),
            ("const a = <img alt=\"Pier\" {...props} />;\n", 0),
        ];
        assert_counts(&RULE, Lang::Tsx, &tsx);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<img srcset=\"/a.jpg 2x\" alt=\"Pier\">", 0),
                ("<img src=\" \" alt=\"Pier\">", 1),
                ("<img :src=\"photo\" alt=\"Pier\">", 0),
            ],
        );
    }
}
