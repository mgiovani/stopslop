use super::{length_px, report};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP108",
    name: "Flat type scale",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_SIZES: usize = 5;
const MIN_SPREAD: f32 = 1.5;
const FIX: &str = "set titles at least twice the size of body text";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let sizes = style.decls.iter().filter(|d| d.property == "font-size");
    let mut sizes: Vec<(f32, usize)> = sizes
        .filter_map(|d| Some((length_px(&d.normalized)?, d.start)))
        .filter(|(px, _)| *px > 0.0)
        .collect();
    sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
    sizes.dedup_by(|a, b| a.0 == b.0);
    let (Some(least), Some(most)) = (sizes.first(), sizes.last()) else {
        return;
    };
    if sizes.len() >= MIN_SIZES && most.0 / least.0 < MIN_SPREAD {
        let (count, min, max) = (sizes.len(), least.0, most.0);
        let message = format!("{count} font sizes sit between {min}px and {max}px");
        report(rule, ctx, style, most.1, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_counts, lint};

    fn count(sizes: &[&str]) -> usize {
        let rule = |s: &&str| format!("a {{ font-size: {s} }}\n");
        let css: String = sizes.iter().map(rule).collect();
        lint(&RULE, Lang::Css, &css).len()
    }

    #[test]
    fn needs_many_sizes_in_a_narrow_band() {
        assert_eq!(count(&["13px", "14px", "15px", "1rem", "18px"]), 1);
        assert_eq!(count(&["13px", "14px", "15px", "1rem", "32px"]), 0);
        assert_eq!(count(&["13px", "14px", "15px", "15px", "15px"]), 0);
        assert_eq!(count(&["90%", "110%", "1vw", "2vw", "3vw"]), 0);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { font-size: 13px } a { font-size: 14px } a { font-size: 15px } a { font-size: 16px }", 0),
                ("a { font-size: 13px } a { font-size: 14px } a { font-size: 15px } a { font-size: 16px } a { font-size: 1rem }", 0),
                ("a { font-size: 12px } a { font-size: 13px } a { font-size: 14px } a { font-size: 15px } a { font-size: 17.9px }", 1),
                ("a { font-size: 12px } a { font-size: 13px } a { font-size: 14px } a { font-size: 15px } a { font-size: 18px }", 0),
                ("a { font-size: 0 } a { font-size: 13px } a { font-size: 14px } a { font-size: 15px } a { font-size: 16px }", 0),
            ],
        );
    }
}
