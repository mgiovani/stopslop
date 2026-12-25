use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP071",
    name: "Spaced uppercase label",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_EM: f32 = 0.05;
const FIX: &str = "drop the tracking or write it in sentence case";

fn is_wide(utility: &str) -> bool {
    let Some(size) = utility.strip_prefix("tracking-") else {
        return false;
    };
    let em = size.strip_prefix('[').and_then(|s| s.strip_suffix("em]"));
    matches!(size, "wider" | "widest")
        || em.is_some_and(|n| n.parse::<f32>().is_ok_and(|n| n >= MIN_EM))
}

// shortcut: merges ternary branches; split lists per string
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for list in &style.class_lists {
        let has = |utility| list.iter().any(|t| t.utility == utility);
        if !has("uppercase") || has("normal-case") {
            continue;
        }
        if let Some(token) = list.iter().find(|t| is_wide(t.utility)) {
            let message = format!(
                "uppercase with {} is the spaced label generated pages repeat",
                token.text
            );
            report(rule, ctx, style, token.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::diagnostics_for as run;
    use super::*;

    fn html(class: &str) -> usize {
        let src = format!("<p class=\"{class}\">x</p>\n");
        run(&RULE, Lang::Html, &src).len()
    }

    #[test]
    fn flags_wide_tracking_on_uppercase() {
        for class in [
            "uppercase tracking-wider",
            "tracking-widest text-xs uppercase",
            "md:uppercase md:tracking-[0.2em]",
            "uppercase tracking-[.05em]",
        ] {
            assert_eq!(html(class), 1, "{class}");
        }
    }

    #[test]
    fn either_half_alone_or_tight_tracking_stays_quiet() {
        for class in [
            "tracking-widest",
            "uppercase",
            "uppercase tracking-wide",
            "uppercase tracking-tight",
            "uppercase tracking-[0.04em]",
            "uppercase tracking-[2px]",
            "normal-case tracking-wider",
            "uppercase md:normal-case md:tracking-wider",
        ] {
            assert_eq!(html(class), 0, "{class}");
        }
    }

    #[test]
    fn reads_tsx_and_keeps_lists_apart() {
        let tsx = |src| run(&RULE, Lang::Tsx, src).len();
        assert_eq!(
            tsx("const a = <p className=\"uppercase tracking-widest\" />;\n"),
            1
        );
        assert_eq!(
            tsx("const a = <p className=\"uppercase\"><i className=\"tracking-widest\" /></p>;\n"),
            0
        );
    }
}
