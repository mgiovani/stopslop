use super::{anchor, is_rounded, report, resting_px};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{Element, Markup};
pub static RULE: RuleDef = RuleDef {
    code: "SLOP076",
    name: "Icon tile above a heading",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const TILE_PX: std::ops::RangeInclusive<f32> = 32.0..=80.0;
const FIX: &str = "set the icon beside the heading or drop its box";

fn is_tile(markup: &Markup, index: usize) -> bool {
    let tile = &markup.elements[index];
    let width = resting_px(tile, &["size", "w"]);
    let height = resting_px(tile, &["size", "h"]);
    let is_filled = |e: &Element| e.resting().any(|t| t.utility.starts_with("bg-"));
    width.is_some_and(|w| TILE_PX.contains(&w))
        && width == height
        && is_rounded(tile)
        && is_filled(tile)
        && markup.descendants(index).len() == 1
        && markup.texts_within(index).is_empty()
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for heading in &style.markup.elements {
        let is_title = heading.heading_level().is_some() || heading.tag == "CardTitle";
        let tile = heading.previous.filter(|_| is_title);
        if let Some(tile) = tile.filter(|&i| is_tile(&style.markup, i)) {
            let tile = &style.markup.elements[tile];
            let message = "a rounded icon tile sits on top of the heading";
            report(rule, ctx, style, anchor(tile), message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    fn count(tile: &str) -> usize {
        let src = format!("const a = <div>{tile}<h3>Fast</h3></div>;\n");
        lint(&RULE, Lang::Tsx, &src).len()
    }

    #[test]
    fn flags_a_square_filled_tile_holding_one_icon() {
        assert_eq!(
            count("<div className=\"w-12 h-12 rounded-lg bg-blue-100\"><Zap /></div>"),
            1
        );
        assert_eq!(
            count("<div className=\"size-10 rounded-xl bg-muted\"><svg /></div>"),
            1
        );
    }

    #[test]
    fn avatars_text_and_bare_icons_stay_quiet() {
        for tile in [
            "<div className=\"w-12 h-12 rounded-full bg-blue-100\"><Zap /></div>",
            "<div className=\"w-12 h-12 rounded-lg bg-blue-100\"><b>1</b></div>",
            "<div className=\"w-12 h-6 rounded-lg bg-blue-100\"><Zap /></div>",
            "<div className=\"w-12 h-12 rounded-lg\"><Zap /></div>",
            "<Zap />",
        ] {
            assert_eq!(count(tile), 0, "{tile}");
        }
    }
}
