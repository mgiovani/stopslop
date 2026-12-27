use super::{anchor, is_component, is_fill, is_rounded, report, resting_px};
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

fn is_icon(element: &Element) -> bool {
    let is_photo = ["Avatar", "Image"]
        .iter()
        .any(|t| element.tag.starts_with(t));
    element.is(&["svg", "i"]) || is_component(element) && !is_photo
}

fn holds_one_icon(markup: &Markup, index: usize) -> bool {
    let mut children = markup.children(index);
    match (children.next(), markup.texts_within(index)) {
        (Some(only), []) => is_icon(only) && children.next().is_none(),
        // `{feature.icon}`
        (None, [text]) => text.is_dynamic && text.text.to_ascii_lowercase().contains("icon"),
        _ => false,
    }
}

fn is_tile(markup: &Markup, index: usize) -> bool {
    let tile = &markup.elements[index];
    let width = resting_px(tile, &["size", "w"]);
    let height = resting_px(tile, &["size", "h"]);
    width.is_some_and(|w| TILE_PX.contains(&w))
        && width == height
        && is_rounded(tile)
        && tile.resting().any(|t| is_fill(t.utility))
        && holds_one_icon(markup, index)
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

    #[test]
    fn reads_inline_svg_and_icon_props_but_no_photos() {
        let tile = |fill: &str, body: &str| {
            count(&format!(
                "<div className=\"size-10 rounded-lg {fill}\">{body}</div>"
            ))
        };
        assert_eq!(tile("bg-muted", "<svg><path d=\"M0 0\" /></svg>"), 1);
        assert_eq!(tile("bg-muted", "{feature.icon}"), 1);
        assert_eq!(tile("bg-muted", "{feature.count}"), 0);
        assert_eq!(tile("bg-muted", "<img src=\"/me.png\" />"), 0);
        assert_eq!(tile("bg-muted", "<AvatarImage />"), 0);
        assert_eq!(tile("bg-muted", "<Zap /><Zap />"), 0);
        assert_eq!(tile("bg-transparent", "<Zap />"), 0);
    }

    #[test]
    fn size_bounds_and_card_titles() {
        let tile = |size: &str| {
            count(&format!(
                "<div className=\"size-{size} rounded-lg bg-muted\"><Zap /></div>"
            ))
        };
        assert_eq!(["7", "8", "20", "21"].map(tile), [0, 1, 1, 0]);
        let src = "const a = <p><i className=\"size-10 rounded-lg bg-muted\"><Zap /></i><CardTitle>x</CardTitle></p>;\n";
        assert_eq!(lint(&RULE, Lang::Tsx, src).len(), 1);
    }
}
