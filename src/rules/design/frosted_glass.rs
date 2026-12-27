use super::{declared, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP082",
    name: "Frosted glass panel",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const FIX: &str = "use a solid surface and a border or shadow";

fn blurs(value: &str) -> bool {
    value.contains("blur(") && !value.contains("blur(0")
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks() {
        if let Some(d) = declared(block, "backdrop-filter").filter(|d| blurs(&d.normalized)) {
            let message = format!("{}: {} frosts whatever sits behind it", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for list in style.class_lists() {
        let blur = list
            .iter()
            .find(|t| t.utility.starts_with("backdrop-blur") && !t.utility.ends_with("-none"));
        if let Some(blur) = blur {
            let message = format!("{} frosts whatever sits behind it", blur.text);
            report(rule, ctx, style, blur.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_class_counts, assert_counts};

    #[test]
    fn flags_a_backdrop_blur_once_per_block() {
        let prefixed = "a { -webkit-backdrop-filter: blur(8px); backdrop-filter: blur(8px) }";
        let cases = [
            (prefixed, 1),
            ("a { backdrop-filter: saturate(2) }", 0),
            ("a { backdrop-filter: blur(0) }", 0),
            ("a { filter: blur(8px) }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
        assert_class_counts(
            &RULE,
            &[
                ("bg-white/10 backdrop-blur-md", 1),
                ("backdrop-blur-none", 0),
                ("blur-md", 0),
            ],
        );
    }
}
