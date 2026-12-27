use super::{call_args, report, split_top, unprefixed};
use crate::color::colors_in;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
pub static RULE: RuleDef = RuleDef {
    code: "SLOP101",
    name: "Image buried under a gradient",
    tier: Tier::C,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const MIN_COVER: f32 = 0.85;
const FIX: &str = "thin the overlay or drop the image";

fn hides_everything(layer: &str) -> bool {
    let stops = call_args(layer, "linear-gradient").flat_map(colors_in);
    let mut stops = stops.map(|c| c.a).peekable();
    stops.peek().is_some() && stops.all(|alpha| alpha >= MIN_COVER)
}

// the first layer paints on top
fn is_buried(value: &str) -> bool {
    let mut layers = split_top(value, |c| c == ',').skip_while(|layer| !hides_everything(layer));
    layers.next().is_some() && layers.any(|layer| layer.contains("url("))
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for d in &style.decls {
        let paints = matches!(unprefixed(&d.property), "background" | "background-image");
        if paints && is_buried(&d.normalized) {
            let message = "a near-opaque gradient covers the image below it";
            report(rule, ctx, style, d.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn needs_an_opaque_gradient_over_an_image() {
        let over = "a { background: linear-gradient(rgba(0,0,0,.9), rgba(9,9,9,.95)), url(a.jpg) }";
        let thin = "a { background: linear-gradient(rgba(0,0,0,.4), rgba(9,9,9,.95)), url(a.jpg) }";
        let below = "a { background: url(a.png), linear-gradient(#000, #111) }";
        let cases = [
            (over, 1),
            (thin, 0),
            (below, 0),
            ("a { background: url(a.jpg) }", 0),
        ];
        assert_counts(&RULE, Lang::Css, &cases);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Css,
            &[
                ("a { background-image: linear-gradient(rgba(0,0,0,.85), rgba(0,0,0,.85)), url(a.jpg) }", 1),
                ("a { background: linear-gradient(rgba(0,0,0,.84), rgba(0,0,0,.9)), url(a.jpg) }", 0),
            ],
        );
    }
}
