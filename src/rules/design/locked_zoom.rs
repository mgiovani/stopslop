use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP125",
    name: "Page zoom turned off",
    tier: Tier::C,
    langs: &[Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: false,
    path_gated: false,
    check,
};

const FIX: &str = "use width=device-width, initial-scale=1";

fn locks_zoom(content: &str) -> bool {
    let content = content
        .to_ascii_lowercase()
        .replace(char::is_whitespace, "");
    content.split([',', ';']).any(|part| {
        matches!(
            part,
            "user-scalable=no" | "user-scalable=0" | "maximum-scale=1" | "maximum-scale=1.0"
        )
    })
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for meta in style.markup.elements.iter().filter(|e| e.is(&["meta"])) {
        let is_viewport = meta.attr("name").is_some_and(|a| a.value == "viewport");
        let content = meta.attr("content").filter(|a| locks_zoom(a.value));
        if let Some(content) = content.filter(|_| is_viewport) {
            let message = "readers cannot zoom in on this page";
            report(rule, ctx, style, content.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::lint;

    #[test]
    fn flags_a_locked_viewport() {
        for (content, count) in [
            ("width=device-width, user-scalable=no", 1),
            ("width=device-width, maximum-scale=1.0", 1),
            ("width=device-width, initial-scale=1", 0),
            ("width=device-width, maximum-scale=5", 0),
        ] {
            let src = format!("<meta name=\"viewport\" content=\"{content}\">\n");
            assert_eq!(lint(&RULE, Lang::Html, &src).len(), count, "{content}");
        }
    }
}
