use super::{
    motion::{endless, motion_named, overshoots, Motion},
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
    for d in style.blocks().filter_map(endless) {
        // the other motions have their own rules
        let is_decor = motion_named(&d.normalized) == Motion::Other && !overshoots(&d.normalized);
        let shows_loading =
            |selector: &str| motion_named(&selector.to_ascii_lowercase()) == Motion::Loading;
        if is_decor && ![d.selector, d.root].into_iter().any(shows_loading) {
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

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { animation: shimmer 2s infinite }", 0),
                ("a { animation: progress 2s infinite }", 0),
                ("a { animation: rotate 2s infinite }", 0),
                ("a { animation: bounce 2s infinite }", 0),
                ("a { animation: blink 2s infinite }", 0),
                (".Loader { animation: pulse 2s infinite }", 0),
                (".download { animation: float 2s infinite }", 1),
                (".spinner { .dot { animation: pulse 1s infinite } }", 0),
                (".hero { .dot { animation: pulse 1s infinite } }", 1),
                ("@media print { .hero { animation: pulse 1s infinite } }", 1),
                (".circular .path { animation: dash 1.5s infinite }", 0),
                (".lds-ring div { animation: lds-ring 1.2s infinite }", 0),
                (".typing-indicator span { animation: wave 1s infinite }", 0),
                (".placeholder { animation: pulse 1.5s infinite }", 0),
                (
                    "[aria-busy=\"true\"]::after { animation: sweep 1s infinite }",
                    0,
                ),
                (
                    "a { -webkit-animation: float 2s infinite; animation: float 2s infinite }",
                    1,
                ),
                (
                    "a { animation-name: float; animation-iteration-count: infinite }",
                    1,
                ),
                (
                    "a { animation-name: float; animation-iteration-count: 2 }",
                    0,
                ),
                (
                    "a { animation: float 2s cubic-bezier(.6, -.5, .2, 1.5) infinite }",
                    0,
                ),
            ],
        );
    }
}
