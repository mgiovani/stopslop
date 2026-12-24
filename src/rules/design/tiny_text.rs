use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP072",
    name: "Tiny arbitrary text",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const MIN_PX: f32 = 12.0;
const FIX: &str = "use text-xs or larger";

fn arbitrary_px(utility: &str) -> Option<f32> {
    // a line height may follow: text-[10px]/4
    let (size, _) = utility.strip_prefix("text-[")?.split_once(']')?;
    let size = size.strip_prefix("length:").unwrap_or(size);
    let (number, scale) = match size.strip_suffix("rem") {
        Some(n) => (n, 16.0),
        None => (size.strip_suffix("px")?, 1.0),
    };
    number.parse::<f32>().ok().map(|n| n * scale)
}

// zero hides inline whitespace, not text
fn is_tiny(utility: &str) -> bool {
    arbitrary_px(utility).is_some_and(|px| px > 0.0 && px < MIN_PX)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for list in &style.class_lists {
        if let Some(token) = list.iter().find(|t| is_tiny(t.utility)) {
            let message = format!("{} sets text below 12px", token.text);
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
    fn flags_arbitrary_sizes_below_twelve_pixels() {
        for class in [
            "text-[10px]",
            "md:text-[11px]",
            "text-[11.5px]",
            "!text-[0.7rem]",
            "text-[10px]/4",
            "text-[length:10px]",
        ] {
            assert_eq!(html(class), 1, "{class}");
        }
    }

    #[test]
    fn twelve_pixels_scale_steps_colours_and_zero_stay_quiet() {
        for class in [
            "text-[12px]",
            "text-[14px]/[10px]",
            "text-[0.75rem]",
            "text-[0px]",
            "text-xs",
            "text-[#111]",
            "text-[0.8em]",
            "w-[10px]",
        ] {
            assert_eq!(html(class), 0, "{class}");
        }
    }

    #[test]
    fn reads_tsx_class_names() {
        let src = "const a = <p className={cn(\"text-[10px]\")} />;\n";
        assert_eq!(run(&RULE, Lang::Tsx, src).len(), 1);
    }
}
