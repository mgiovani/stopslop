use crate::registry::RULES;
use crate::{custom, groups};

pub(super) fn render_rules(
    custom_rules: &[custom::CustomRule],
    enabled: &std::collections::HashSet<&'static str>,
) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let active = |code: &str| if enabled.contains(code) { "on" } else { "off" };
    writeln!(
        out,
        "{:<8} {:<10} {:<5} {:<8} {:<7} {:<10} NAME",
        "CODE", "GROUP", "TIER", "DEFAULT", "ACTIVE", "NATLANG"
    )
    .unwrap();
    for r in RULES {
        writeln!(
            out,
            "{:<8} {:<10} {:<5} {:<8} {:<7} {:<10} {}",
            r.code,
            groups::group_of(r.code),
            r.tier.label(),
            if r.default_on { "on" } else { "off" },
            active(r.code),
            r.natlangs
                .iter()
                .map(|n| n.label())
                .collect::<Vec<_>>()
                .join(", "),
            r.name,
        )
        .unwrap();
    }
    for cr in custom_rules {
        writeln!(
            out,
            "{:<8} {:<10} {:<5} {:<8} {:<7} {:<10} {}",
            cr.code(),
            "custom",
            cr.tier().label(),
            "on",
            active(cr.code()),
            "en",
            cr.name(),
        )
        .unwrap();
    }
    out
}
