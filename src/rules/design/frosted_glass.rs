use super::{call_args, declared, first_in_lists, length_px, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::ClassToken;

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

// `var()` radii count
fn blurs(value: &str) -> bool {
    call_args(value, "blur").any(|radius| length_px(radius.trim()) != Some(0.0))
}

fn frosts(token: &ClassToken) -> bool {
    let size = token.utility.strip_prefix("backdrop-blur");
    size.is_some_and(|s| !matches!(s, "-none" | "-0" | "-[0]" | "-[0px]"))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for block in style.blocks() {
        if let Some(d) = declared(block, "backdrop-filter").filter(|d| blurs(&d.normalized)) {
            let message = format!("{}: {} frosts whatever sits behind it", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
    for token in first_in_lists(style, frosts) {
        let message = format!("{} frosts whatever sits behind it", token.text);
        report(rule, ctx, style, token.start, message, FIX, out);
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

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { backdrop-filter: blur(0.5rem) }", 1),
                ("a { backdrop-filter: blur(var(--b)) }", 1),
                ("a { backdrop-filter: blur(0) }", 0),
                ("a { backdrop-filter: blur(8px); backdrop-filter: none }", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<p class=\"backdrop-blur-0\">x</p>", 0),
                ("<p class=\"backdrop-blur-[0px]\">x</p>", 0),
                ("<p class=\"backdrop-blur-none md:backdrop-blur\">x</p>", 1),
            ],
        );
    }
}
