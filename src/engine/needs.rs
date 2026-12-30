use super::Settings;
use crate::groups;
use crate::lang::{self, Lang};
use crate::registry::{RuleDef, RULES};

fn has_custom_rules(settings: &Settings) -> bool {
    settings
        .custom_rules
        .iter()
        .any(|cr| settings.enabled.contains(cr.code()))
}

pub(super) fn rules_for(
    settings: &Settings,
    lang: Lang,
) -> impl Iterator<Item = &'static RuleDef> + '_ {
    let rules = RULES.iter().copied();
    rules.filter(move |r| r.langs.contains(&lang) && settings.enabled.contains(r.code))
}

fn is_design(rule: &RuleDef) -> bool {
    groups::group_of(rule.code) == "design"
}

// a rule reading ctx.style must join design
pub(super) fn wants_style(settings: &Settings, lang: Lang) -> bool {
    lang::STYLE_LANGS.contains(&lang) && rules_for(settings, lang).any(is_design)
}

pub(super) fn only_design(settings: &Settings, lang: Lang) -> bool {
    !has_custom_rules(settings) && rules_for(settings, lang).all(is_design)
}

pub(super) fn has_rules_for(settings: &Settings, lang: Lang) -> bool {
    has_custom_rules(settings) || rules_for(settings, lang).next().is_some()
}
