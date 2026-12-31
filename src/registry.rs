use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, NatLang};

pub type CheckFn = fn(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>);

pub struct RuleDef {
    pub code: &'static str, // "SLOP001"
    pub name: &'static str,
    pub tier: Tier,
    pub langs: &'static [Lang], // rule runs only for these langs
    pub natlangs: &'static [NatLang],
    pub default_on: bool,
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
    &crate::rules::artifact::bare_prose::RULE,       // SLOP060
    &crate::rules::artifact::filename_comment::RULE, // SLOP061
    &crate::rules::verbosity::import_narration::RULE, // SLOP062
    &crate::rules::design::palette_sprawl::RULE,     // SLOP063
    &crate::rules::design::cream_background::RULE,   // SLOP064
    &crate::rules::design::chromatic_glow::RULE,     // SLOP065
    &crate::rules::design::radial_halo::RULE,        // SLOP066
    &crate::rules::design::line_pattern::RULE,       // SLOP067
    &crate::rules::verbosity::template_doc::RULE,    // SLOP068
    &crate::rules::design::default_font::RULE,       // SLOP070
    &crate::rules::design::spaced_caps::RULE,        // SLOP071
    &crate::rules::design::tiny_text::RULE,          // SLOP072
    &crate::rules::design::nested_cards::RULE,       // SLOP073
    &crate::rules::design::identical_cards::RULE,    // SLOP074
    &crate::rules::design::skipped_heading::RULE,    // SLOP075
    &crate::rules::design::icon_tile::RULE,          // SLOP076
    &crate::rules::design::title_pill::RULE,         // SLOP077
    &crate::rules::design::numbered_label::RULE,     // SLOP078
    &crate::rules::design::repeated_text::RULE,      // SLOP079
    &crate::rules::design::clipped_popover::RULE,    // SLOP080
    &crate::rules::design::unpadded_box::RULE,       // SLOP081
    &crate::rules::design::frosted_glass::RULE,      // SLOP082
    &crate::rules::design::transition_all::RULE,     // SLOP083
    &crate::rules::design::hover_zoom::RULE,         // SLOP084
    &crate::rules::design::color_blob::RULE,         // SLOP085
    &crate::rules::design::endless_animation::RULE,  // SLOP086
    &crate::rules::design::hairline_shadow::RULE,    // SLOP087
    &crate::rules::design::side_bar::RULE,           // SLOP088
    &crate::rules::design::gradient_sprawl::RULE,    // SLOP089
    &crate::rules::design::scroll_reveal::RULE,      // SLOP090
    &crate::rules::design::sparkles_icon::RULE,      // SLOP091
    &crate::rules::design::emoji_icon::RULE,         // SLOP092
    &crate::rules::design::pulsing_dot::RULE,        // SLOP093
    &crate::rules::design::bounce_motion::RULE,      // SLOP094
    &crate::rules::design::marquee::RULE,            // SLOP095
    &crate::rules::design::blinking_cursor::RULE,    // SLOP096
    &crate::rules::design::hard_shadow::RULE,        // SLOP097
    &crate::rules::design::organic_clip::RULE,       // SLOP098
    &crate::rules::design::shape_illustration::RULE, // SLOP099
    &crate::rules::design::edge_bar::RULE,           // SLOP100
    &crate::rules::design::buried_image::RULE,       // SLOP101
    &crate::rules::design::flat_spacing::RULE,       // SLOP102
    &crate::rules::design::low_contrast::RULE,       // SLOP103
    &crate::rules::design::gray_on_color::RULE,      // SLOP104
    &crate::rules::design::hex_utilities::RULE,      // SLOP105
    &crate::rules::design::long_title::RULE,         // SLOP106
    &crate::rules::design::serif_italic::RULE,       // SLOP107
    &crate::rules::design::flat_type::RULE,          // SLOP108
    &crate::rules::design::long_caps::RULE,          // SLOP109
    &crate::rules::design::crushed_tracking::RULE,   // SLOP110
    &crate::rules::design::tight_leading::RULE,      // SLOP111
    &crate::rules::design::loose_tracking::RULE,     // SLOP112
    &crate::rules::design::justified_text::RULE,     // SLOP113
    &crate::rules::design::long_measure::RULE,       // SLOP114
    &crate::rules::design::hover_shift::RULE,        // SLOP115
    &crate::rules::design::broken_image::RULE,       // SLOP116
    &crate::rules::design::missing_alt::RULE,        // SLOP117
    &crate::rules::design::unnamed_icon_button::RULE, // SLOP118
    &crate::rules::design::clickable_div::RULE,      // SLOP119
    &crate::rules::design::lost_focus::RULE,         // SLOP120
    &crate::rules::design::dead_link::RULE,          // SLOP121
    &crate::rules::design::huge_z_index::RULE,       // SLOP122
    &crate::rules::design::mobile_viewport_height::RULE, // SLOP123
    &crate::rules::design::viewport_width::RULE,     // SLOP124
    &crate::rules::design::locked_zoom::RULE,        // SLOP125
    &crate::rules::design::stock_image::RULE,        // SLOP126
    &crate::rules::rhetoric::theater::RULE,          // SLOP127
    &crate::rules::opinionated::docstring::RULE,
    &crate::rules::opinionated::comment_words::RULE,
    &crate::rules::opinionated::file_length::RULE,
];

#[cfg(test)]
mod tests {
    use super::*;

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
