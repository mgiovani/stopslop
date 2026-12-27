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

const ICONS: [&str; 8] = [
    "Sparkle",
    "SparkleIcon",
    "Sparkles",
    "SparklesIcon",
    "Wand2",
    "Wand2Icon",
    "WandSparkles",
    "WandSparklesIcon",
];
const FIX: &str = "pick an icon that shows what the feature does";

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let is_stock = |name| ICONS.contains(&name);
    let mut icons = style.markup.elements.iter();
    if let Some(icon) = icons.find(|e| e.tag.rsplit('.').next().is_some_and(is_stock)) {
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

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <Sparkle />;", 1),
                ("const a = <SparkleIcon />;", 1),
                ("const a = <SparklesIcon />;", 1),
                ("const a = <Wand2 />;", 1),
                ("const a = <Wand2Icon />;", 1),
                ("const a = <WandSparkles />;", 1),
                ("const a = <WandSparklesIcon />;", 1),
                ("const a = <Icons.Sparkles />;", 1),
            ],
        );
    }
}
