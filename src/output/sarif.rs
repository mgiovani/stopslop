use super::stats::stats_json;
use crate::diagnostic::{Diagnostic, Tier};
use crate::paths::strip_dot_slash;
use crate::registry::RULES;
use crate::walk::Stats;
use std::collections::HashSet;
use std::io::Write;

pub(super) fn emit_sarif(
    diags: &[Diagnostic],
    enabled: &HashSet<&str>,
    stats: Option<&Stats>,
    w: &mut impl Write,
) -> std::io::Result<()> {
    let rules: Vec<_> = RULES
        .iter()
        .filter(|r| enabled.contains(r.code))
        .map(|r| {
            serde_json::json!({
                "id": r.code,
                "shortDescription": { "text": r.name },
                "helpUri": "https://github.com/mgiovani/stopslop/blob/main/docs/rules.md",
            })
        })
        .collect();

    let doc = SarifDoc {
        schema: SARIF_SCHEMA,
        version: "2.1.0",
        runs: [SarifRun {
            tool: SarifTool {
                driver: SarifDriver {
                    name: "stopslop",
                    information_uri: "https://github.com/mgiovani/stopslop",
                    rules,
                },
            },
            results: SarifResults(diags),
            properties: stats.map(|stats| serde_json::json!({ "stats": stats_json(stats, diags) })),
        }],
    };
    serde_json::to_writer_pretty(&mut *w, &doc)?;
    writeln!(w)
}

const SARIF_SCHEMA: &str =
    "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json";

#[derive(serde::Serialize)]
struct SarifDoc<'a> {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: [SarifRun<'a>; 1],
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifRun<'a> {
    tool: SarifTool,
    results: SarifResults<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    properties: Option<serde_json::Value>,
}

#[derive(serde::Serialize)]
struct SarifTool {
    driver: SarifDriver,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifDriver {
    name: &'static str,
    information_uri: &'static str,
    rules: Vec<serde_json::Value>,
}

struct SarifResults<'a>(&'a [Diagnostic]);

impl serde::Serialize for SarifResults<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = s.serialize_seq(Some(self.0.len()))?;
        for d in self.0 {
            seq.serialize_element(&SarifResult {
                rule_id: d.code,
                // SARIF has no notice level for C
                level: match d.tier {
                    Tier::A => "error",
                    Tier::B => "warning",
                    Tier::C => "note",
                },
                message: SarifMessage {
                    text: match &d.fix {
                        Some(fix) => format!("{} (fix: {fix})", d.message),
                        None => d.message.clone(),
                    },
                },
                locations: [SarifLocation {
                    physical_location: SarifPhysicalLocation {
                        artifact_location: SarifArtifactLocation {
                            uri: strip_dot_slash(&d.path),
                        },
                        region: SarifRegion {
                            start_line: d.line,
                            start_column: d.col,
                        },
                    },
                }],
            })?;
        }
        seq.end()
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifResult<'a> {
    rule_id: &'static str,
    level: &'static str,
    message: SarifMessage,
    locations: [SarifLocation<'a>; 1],
}

#[derive(serde::Serialize)]
struct SarifMessage {
    text: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifLocation<'a> {
    physical_location: SarifPhysicalLocation<'a>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifPhysicalLocation<'a> {
    artifact_location: SarifArtifactLocation<'a>,
    region: SarifRegion,
}

#[derive(serde::Serialize)]
struct SarifArtifactLocation<'a> {
    uri: &'a str,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifRegion {
    start_line: usize,
    start_column: usize,
}
