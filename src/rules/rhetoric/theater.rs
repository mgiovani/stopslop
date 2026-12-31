use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{NatLang, PROSE_LANGS};
use crate::prose::Panel;
use crate::registry::RuleDef;

pub static RULE: RuleDef = RuleDef {
    code: "SLOP127",
    name: "\"Theater\" as a put-down",
    tier: Tier::C,
    langs: PROSE_LANGS,
    natlangs: &[NatLang::En],
    default_on: false,
    path_gated: false,
    check,
};

pub(crate) static THEATER: Panel = Panel::new(&[
    r"(?i)(?-u:\b)(?:accessibility|agile|alignment|compliance|coverage|design|documentation|engineering|governance|innovation|metrics|performance|privacy|process|productivity|quality|review|safety|security|strategy|testing|validation)[ \t]+theat(?:er|re)(?-u:\b)",
]);

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(doc) = ctx.prose else { return };
    for m in THEATER.find_in(doc) {
        let (line, col) = doc.line_col(m.start());
        let message = format!("\"{}\" dismisses without saying what fails", m.as_str());
        let fix = "name the check that does not work and why";
        out.push(Diagnostic::at_fix(rule, ctx, line, col, message, fix));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::testing::assert_counts;

    #[test]
    fn flags_the_metaphor_not_the_building() {
        let cases = [
            ("The audit is security theater.\n", 1),
            ("Standups became Productivity Theatre last year.\n", 1),
            ("We met at the movie theater.\n", 0),
            ("The home theater needs a new amplifier.\n", 0),
            ("`security theater`\n", 0),
        ];
        assert_counts(&RULE, Lang::Md, &cases);
    }

    #[test]
    fn every_field_word_counts() {
        let words = "accessibility agile alignment compliance coverage design documentation \
                     engineering governance innovation metrics performance privacy process \
                     productivity quality review safety security strategy testing validation";
        for word in words.split_whitespace() {
            let src = format!("The new step is {word} theater.\n");
            assert_eq!(
                crate::testing::lint(&RULE, Lang::Md, &src).len(),
                1,
                "{word}"
            );
        }
    }
}
