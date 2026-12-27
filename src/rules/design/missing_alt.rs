use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::Element;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP117",
    name: "Image without alt text",
    tier: Tier::C,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "describe it in alt, or set alt=\"\" when it only decorates";

fn is_hidden(img: &Element) -> bool {
    let names = ["aria-hidden", "aria-label", "aria-labelledby", "role"];
    names.iter().any(|name| img.attr(name).is_some())
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    // lucide has an Image icon, without a src
    let is_image = |e: &&Element| e.is(&["img"]) || (e.tag == "Image" && e.attr("src").is_some());
    let images = style.markup.elements.iter().filter(is_image);
    for img in images.filter(|e| !e.has_spread && e.attr("alt").is_none() && !is_hidden(e)) {
        let message = "a screen reader cannot tell what this image shows";
        report(rule, ctx, style, img.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn an_empty_alt_is_an_answer() {
        let html = [
            ("<img src=\"/pier.jpg\">", 1),
            ("<img src=\"/pier.jpg\" alt=\"\">", 0),
            ("<img src=\"/pier.jpg\" alt>", 0),
            ("<img src=\"/pier.jpg\" aria-hidden=\"true\">", 0),
        ];
        assert_counts(&RULE, Lang::Html, &html);
        let tsx = [
            ("const a = <Image src={pier} />;\n", 1),
            ("const a = <Image size={24} />;\n", 0),
            ("const a = <img {...props} />;\n", 0),
        ];
        assert_counts(&RULE, Lang::Tsx, &tsx);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<img src=\"/p.jpg\" aria-label=\"Pier\">", 0),
                ("<img src=\"/p.jpg\" aria-labelledby=\"cap\">", 0),
                ("<img src=\"/p.jpg\" role=\"presentation\">", 0),
                ("<img src=\"/p.jpg\" [alt]=\"name\">", 0),
            ],
        );
    }
}
