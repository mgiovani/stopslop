use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP091",
    name: "Sparkles icon",
    tier: Tier::B,
    langs: &[Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const ICONS: [&str; 5] = [
    "Sparkle",
    "Sparkles",
    "SparklesIcon",
    "Wand2",
    "WandSparkles",
];
const FIX: &str = "pick an icon that shows what the feature does";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let mut icons = style.markup.elements.iter();
    if let Some(icon) = icons.find(|e| ICONS.contains(&e.tag)) {
        let message = format!("<{}> is the stock icon for anything new or smart", icon.tag);
        report(rule, ctx, style, icon.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_the_icon_once_per_file() {
        let cases = [
            ("const a = <p><Sparkles /><Sparkles /></p>;\n", 1),
            ("import { Sparkles } from \"lucide-react\";\n", 0),
            ("const a = <Star />;\n", 0),
        ];
        assert_counts(&RULE, Lang::Tsx, &cases);
    }
}
