use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang};

/// Uniform check fn. Text rules iterate ctx.comments/ctx.strings; AST rules query ctx.nodes().
pub type CheckFn = fn(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>);

pub struct RuleDef {
    pub code: &'static str, // "SLOP001"
    pub name: &'static str,
    pub tier: Tier,
    pub langs: &'static [Lang], // rule runs only for these langs
    /// Natural languages this rule's lexicon is validated on, proven by a fixture. A rule with
    /// no natural-language lexicon (AST shape, punctuation, statistics) declares every language.
    pub natlangs: &'static [NatLang],
    pub default_on: bool, // three-state w/ tier: A+on blocks CI, B+on warns without
    // blocking, B+off is opt-in only (see Tier's doc comment)
    pub path_gated: bool, // honor is_test_path exemption (SLOP005/6/8/9/10)
    pub check: CheckFn,
}

// Each rule module exposes `pub static RULE: RuleDef`.
#[allow(clippy::redundant_static_lifetimes)] // frozen contract signature (PLAN §3), keep verbatim
pub static RULES: &[&'static RuleDef] = &[
    &crate::rules::artifact::elision::RULE,
    &crate::rules::artifact::preamble::RULE,
    &crate::rules::artifact::fence::RULE,
    &crate::rules::artifact::attribution::RULE,
    &crate::rules::structure::empty_catch::RULE,
    &crate::rules::structure::py_except::RULE,
    &crate::rules::structure::type_escape::RULE,
    &crate::rules::structure::stub::RULE,
    &crate::rules::structure::placeholder::RULE,
    &crate::rules::structure::imports::RULE,
    &crate::rules::artifact::residue::RULE,          // SLOP011
    &crate::rules::artifact::citation::RULE,         // SLOP012
    &crate::rules::artifact::template::RULE,         // SLOP013
    &crate::rules::rhetoric::cliche::RULE,           // SLOP014
    &crate::rules::verbosity::hedging::RULE,         // SLOP015
    &crate::rules::verbosity::vocabulary::RULE,      // SLOP016
    &crate::rules::rhetoric::parallelism::RULE,      // SLOP017
    &crate::rules::format::emdash::RULE,             // SLOP018
    &crate::rules::format::boldface::RULE,           // SLOP019
    &crate::rules::format::smartquotes::RULE,        // SLOP020
    &crate::rules::format::heading_style::RULE,      // SLOP021
    &crate::rules::rhetoric::opener::RULE,           // SLOP022
    &crate::rules::rhetoric::contrast::RULE,         // SLOP023
    &crate::rules::rhetoric::puffery::RULE,          // SLOP024
    &crate::rules::sourcing::weasel::RULE,           // SLOP025
    &crate::rules::rhetoric::colon_reveal::RULE,     // SLOP026
    &crate::rules::verbosity::filler::RULE,          // SLOP027
    &crate::rules::verbosity::weak_verb::RULE,       // SLOP028
    &crate::rules::rhetoric::recap::RULE,            // SLOP029
    &crate::rules::rhetoric::fragmentation::RULE,    // SLOP030
    &crate::rules::rhetoric::promo::RULE,            // SLOP031
    &crate::rules::verbosity::hyphen::RULE,          // SLOP032
    &crate::rules::verbosity::sentence_length::RULE, // SLOP033
    &crate::rules::verbosity::synonym_rotation::RULE, // SLOP034
    &crate::rules::rhetoric::outline_section::RULE,  // SLOP035
    &crate::rules::rhetoric::diff_anchor::RULE,      // SLOP036
    &crate::rules::stdlib::reinvent::RULE,           // SLOP037
    &crate::rules::stdlib::redundant_dep::RULE,      // SLOP038
    &crate::rules::structure::wrapper::RULE,         // SLOP039
    &crate::rules::structure::single_impl::RULE,     // SLOP040
    &crate::rules::verbosity::uniformity::RULE,      // SLOP041
    &crate::rules::verbosity::restate::RULE,         // SLOP042
    &crate::rules::verbosity::comment_length::RULE,  // SLOP043
    &crate::rules::artifact::html_title::RULE,       // SLOP044
    &crate::rules::format::code_uniformity::RULE,    // SLOP045
    &crate::rules::provenance::image_prompt::RULE,   // SLOP046
    &crate::rules::provenance::image_source_type::RULE, // SLOP047
    &crate::rules::provenance::image_generator::RULE, // SLOP048
    &crate::rules::provenance::image_spectrum::RULE, // SLOP049
    &crate::rules::artifact::stand_in::RULE,         // SLOP050
    &crate::rules::artifact::demo_block::RULE,       // SLOP051
    &crate::rules::design::gradient_text::RULE,      // SLOP052
    &crate::rules::design::purple_gradient::RULE,    // SLOP053
    &crate::rules::design::violet_hex::RULE,         // SLOP054
    &crate::rules::design::violet_accent::RULE,      // SLOP055
    &crate::rules::design::violet_theme::RULE,       // SLOP056
    &crate::rules::format::separator::RULE,          // SLOP057
    &crate::rules::verbosity::connective_density::RULE, // SLOP058
    &crate::rules::verbosity::sentence_simplicity::RULE, // SLOP059
    &crate::rules::opinionated::docstring::RULE,
    &crate::rules::opinionated::comment_words::RULE,
    &crate::rules::opinionated::file_length::RULE,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Tier C means "the threshold is still provisional" (see `Tier`'s doc comment). A rule
    /// that says so and switches itself on anyway is noise in every user's default run, so the
    /// two are coupled here even though tier and `default_on` are otherwise separate axes.
    #[test]
    fn tier_c_rules_are_default_off() {
        for r in RULES {
            if r.tier == Tier::C {
                assert!(
                    !r.default_on,
                    "{} is Tier C and must not be on by default",
                    r.code
                );
            }
        }
    }

    #[test]
    fn rule_codes_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for r in RULES {
            assert!(seen.insert(r.code), "duplicate rule code {}", r.code);
        }
    }
}
