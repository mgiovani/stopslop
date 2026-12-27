use super::{
    motion::{is_endless, motion_named, Motion},
    report,
};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP086",
    name: "Endless decorative animation",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const FIX: &str = "play it once, or drop it";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in style.decls.iter().filter(|d| d.property == "animation") {
        let is_loading = motion_named(&d.selector.to_ascii_lowercase()) == Motion::Loading;
        // the other motions have their own rules
        let is_decor = motion_named(&d.normalized) == Motion::Other;
        if is_endless(&d.normalized) && is_decor && !is_loading {
            let message = format!("{}: {} never stops", d.property, d.value);
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_infinite_motion_that_shows_no_progress() {
        let cases = [
            ("a { animation: float 6s ease-in-out infinite }", 1),
            ("a { animation: float 6s ease-in-out }", 0),
            ("a { animation: spin 1s linear infinite }", 0),
            (".skeleton { animation: pulse 2s infinite }", 0),
            ("a { animation: marquee 9s infinite }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
    }
}
