use super::report;
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP070",
    name: "Default generated font",
    tier: Tier::B,
    langs: &[Lang::Css, Lang::Html],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const PANEL: [&str; 4] = [
    "fraunces",
    "jetbrains mono",
    "cormorant garamond",
    "manrope",
];
const FIX: &str = "pick a typeface that belongs to the brand";

fn first_family(value: &str) -> String {
    let first = value.split([',', '!']).next().unwrap_or_default();
    let name = first.trim().trim_matches(['"', '\'']).to_ascii_lowercase();
    name.strip_suffix(" variable").unwrap_or(&name).to_string()
}

// shortcut: font stylesheet URLs unread; needs a corpus
fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    let found = style.decls.iter().find(|d| {
        (d.property == "font-family" || d.property.starts_with("--font"))
            && PANEL.contains(&first_family(d.value).as_str())
    });
    if let Some(d) = found {
        let message = format!(
            "{}: {} leads with a font generated pages default to",
            d.property, d.value
        );
        report(rule, ctx, style, d.start, message, FIX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::diagnostics_for as run;
    use super::*;

    fn css(src: &str) -> usize {
        run(&RULE, Lang::Css, src).len()
    }

    #[test]
    fn reads_families_tokens_quotes_and_variable_suffixes() {
        for src in [
            "body { font-family: Manrope, sans-serif; }",
            "h1 { font-family: 'Fraunces', serif; }",
            ":root { --font-mono: \"JetBrains Mono\", monospace; }",
            "@theme { --font-display: 'Cormorant Garamond'; }",
            "p { font-family: \"Fraunces Variable\" !important; }",
        ] {
            assert_eq!(css(src), 1, "{src}");
        }
    }

    #[test]
    fn fallbacks_other_fonts_and_other_properties_stay_quiet() {
        for src in [
            "body { font-family: Arial, Manrope, sans-serif; }",
            "body { font-family: Inter, Manrope; }",
            "body { font-family: var(--font-sans); }",
            "body { --brand: Manrope; content: 'Manrope'; }",
        ] {
            assert_eq!(css(src), 0, "{src}");
        }
    }

    #[test]
    fn reports_once_per_file_and_reads_html() {
        assert_eq!(
            css("a { font-family: Manrope } b { font-family: Manrope }"),
            1
        );
        let src = "<p style=\"font-family: Manrope\">x</p>\n";
        assert_eq!(run(&RULE, Lang::Html, src).len(), 1);
    }
}
