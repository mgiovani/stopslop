pub static GROUPS: &[(&str, &[&str])] = &[
    (
        "artifact",
        &[
            "SLOP001", "SLOP002", "SLOP003", "SLOP004", "SLOP011", "SLOP012", "SLOP013", "SLOP044",
            "SLOP050", "SLOP051", "SLOP060", "SLOP061",
        ],
    ),
    (
        "structure",
        &[
            "SLOP005", "SLOP006", "SLOP007", "SLOP008", "SLOP009", "SLOP010", "SLOP039", "SLOP040",
        ],
    ),
    ("stdlib", &["SLOP037", "SLOP038"]),
    // Formulaic rhetorical shapes: clichés, staged reveals, manufactured significance.
    (
        "rhetoric",
        &[
            "SLOP014", "SLOP017", "SLOP022", "SLOP023", "SLOP024", "SLOP026", "SLOP029", "SLOP030",
            "SLOP031", "SLOP035", "SLOP036", "SLOP127",
        ],
    ),
    (
        "verbosity",
        &[
            "SLOP015", "SLOP016", "SLOP027", "SLOP028", "SLOP032", "SLOP033", "SLOP034", "SLOP041",
            "SLOP042", "SLOP043", "SLOP058", "SLOP059", "SLOP062", "SLOP068",
        ],
    ),
    // Claims with no checkable source behind them.
    ("sourcing", &["SLOP025"]),
    // Typographic, Markdown and whitespace-layout affectations.
    (
        "format",
        &[
            "SLOP018", "SLOP019", "SLOP020", "SLOP021", "SLOP045", "SLOP057",
        ],
    ),
    ("provenance", &["SLOP046", "SLOP047", "SLOP048", "SLOP049"]),
    (
        "design",
        &[
            "SLOP052", "SLOP053", "SLOP054", "SLOP055", "SLOP056", "SLOP063", "SLOP064", "SLOP065",
            "SLOP066", "SLOP067", "SLOP070", "SLOP071", "SLOP072", "SLOP073", "SLOP074", "SLOP075",
            "SLOP076", "SLOP077", "SLOP078", "SLOP079", "SLOP080", "SLOP081", "SLOP082", "SLOP083",
            "SLOP084", "SLOP085", "SLOP086", "SLOP087", "SLOP088", "SLOP089", "SLOP090", "SLOP091",
            "SLOP092", "SLOP093", "SLOP094", "SLOP095", "SLOP096", "SLOP097", "SLOP098", "SLOP099",
            "SLOP100", "SLOP101", "SLOP102", "SLOP103", "SLOP104", "SLOP105", "SLOP106", "SLOP107",
            "SLOP108", "SLOP109", "SLOP110", "SLOP111", "SLOP112", "SLOP113", "SLOP114", "SLOP115",
            "SLOP116", "SLOP117", "SLOP118", "SLOP119", "SLOP120", "SLOP121", "SLOP122", "SLOP123",
            "SLOP124", "SLOP125", "SLOP126",
        ],
    ),
    // house policy: ALL never selects it
    (OPINIONATED, &["OPN001", "OPN002", "OPN003"]),
];

const OPINIONATED: &str = "opinionated";

// ignore and suppressions keep the full ALL
pub fn expand_select(pats: &[String]) -> Vec<String> {
    pats.iter()
        .flat_map(|p| {
            let mut codes = expand(std::slice::from_ref(p));
            if p == "ALL" {
                codes.retain(|c| group_of(c) != OPINIONATED);
            }
            codes
        })
        .collect()
}

pub fn group_of(code: &str) -> &'static str {
    if code.starts_with("SLOP9") {
        return "custom";
    }
    GROUPS
        .iter()
        .find(|(_, codes)| codes.contains(&code))
        .map(|(name, _)| *name)
        .unwrap_or("ungrouped")
}

pub fn expand(pats: &[String]) -> Vec<String> {
    pats.iter()
        .flat_map(|p| {
            if p == "ALL" {
                return crate::registry::RULES
                    .iter()
                    .map(|r| r.code.to_string())
                    .collect::<Vec<_>>();
            }
            match GROUPS.iter().find(|(name, _)| name == p) {
                Some((_, codes)) => codes.iter().map(|c| c.to_string()).collect(),
                None => vec![p.clone()],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::RULES;
    use std::collections::HashSet;

    #[test]
    fn groups_partition_every_rule() {
        let mut seen: HashSet<&str> = HashSet::new();
        for (name, codes) in GROUPS {
            for code in *codes {
                assert!(
                    seen.insert(code),
                    "{code} appears in more than one group ({name})"
                );
                assert!(
                    RULES.iter().any(|r| r.code == *code),
                    "group {name} lists unknown rule {code}"
                );
            }
        }
        for r in RULES {
            assert!(seen.contains(r.code), "rule {} is in no group", r.code);
        }
    }

    #[test]
    fn expand_replaces_group_names_and_passes_codes_through() {
        assert_eq!(expand(&["sourcing".to_string()]), vec!["SLOP025"]);
        assert_eq!(expand(&["SLOP001".to_string()]), vec!["SLOP001"]);
        assert_eq!(expand(&["SLOP".to_string()]), vec!["SLOP"]);
    }

    #[test]
    fn group_of_slop9_prefix_is_custom() {
        assert_eq!(group_of("SLOP900"), "custom");
        assert_eq!(group_of("SLOP999"), "custom");
    }

    #[test]
    fn select_all_skips_opinionated_until_named() {
        let codes =
            |pats: &[&str]| expand_select(&pats.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        assert!(!codes(&["ALL"]).iter().any(|c| c.starts_with("OPN")));
        assert!(codes(&["ALL", "opinionated"]).contains(&"OPN001".to_string()));
        assert_eq!(codes(&["ALL"]).len(), RULES.len() - 3);
    }

    #[test]
    fn expand_all_returns_every_rule_code() {
        let codes = expand(&["ALL".to_string()]);
        assert_eq!(codes.len(), RULES.len());
        for r in RULES {
            assert!(codes.contains(&r.code.to_string()));
        }
    }
}
