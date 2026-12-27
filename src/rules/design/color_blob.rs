use super::{call_args, length_px, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP085",
    name: "Blurred color blob",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_BLUR_PX: f32 = 30.0;
const FIX: &str = "drop the blob or use a real image";

fn is_heavy(radius: &str) -> bool {
    length_px(radius.trim()).is_some_and(|px| px >= MIN_BLUR_PX)
}

fn is_heavy_blur(token: &ClassToken) -> bool {
    token.utility.strip_prefix("blur-").is_some_and(|size| {
        let arbitrary = size.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
        matches!(size, "2xl" | "3xl") || arbitrary.is_some_and(is_heavy)
    })
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let filters = style.decls.iter().filter(|d| d.property == "filter");
    for d in filters.filter(|d| call_args(&d.normalized, "blur").any(is_heavy)) {
        let message = format!("{}: {} blurs a shape into a glow", d.property, d.value);
        report(rule, ctx, style, d.start, message, FIX, out);
    }
    for element in &style.markup.elements {
        let floats = ["absolute", "fixed", "rounded-full"];
        let blur = element.classes.iter().find(|t| is_heavy_blur(t));
        if let Some(blur) = blur.filter(|_| floats.iter().any(|u| element.has(u))) {
            let message = format!("{} blurs a shape into a glow", blur.text);
            report(rule, ctx, style, blur.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_heavy_blurs_on_floating_shapes() {
        let cases = [
            (".orb { filter: blur(80px) }", 1),
            (".orb { filter: blur(4px) }", 0),
            (".orb { backdrop-filter: blur(80px) }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(
            &RULE,
            &[
                ("absolute bg-blue-300 blur-3xl", 1),
                ("rounded-full blur-[120px]", 1),
                ("absolute blur-sm", 0),
                ("blur-3xl", 0),
            ],
        );
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                (".o { filter: blur(30px) }", 1),
                (".o { filter: blur(29px) }", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<div class=\"fixed blur-2xl\">x</div>", 1),
                ("<div class=\"absolute blur-xl\">x</div>", 0),
            ],
        );
    }
}
