use crate::diagnostic::{Diagnostic, Tier};
use crate::walk::Stats;
use std::collections::{BTreeMap, HashSet};

#[derive(serde::Serialize)]
pub(super) struct RuleCount {
    pub(super) code: &'static str,
    tier: Tier,
    name: &'static str,
    pub(super) count: u64,
    pub(super) files: u64,
}

pub(super) fn rule_counts(diags: &[Diagnostic]) -> Vec<RuleCount> {
    let mut by_code: BTreeMap<&str, (RuleCount, HashSet<&str>)> = BTreeMap::new();
    for d in diags {
        let (row, paths) = by_code.entry(d.code).or_insert_with(|| {
            let row = RuleCount {
                code: d.code,
                tier: d.tier,
                name: d.name,
                count: 0,
                files: 0,
            };
            (row, HashSet::new())
        });
        row.count += 1;
        paths.insert(&d.path);
    }
    let mut rows: Vec<_> = by_code
        .into_values()
        .map(|(mut row, paths)| {
            row.files = paths.len() as u64;
            row
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.count));
    rows
}

fn distinct_files(diags: &[Diagnostic]) -> u64 {
    diags
        .iter()
        .map(|d| d.path.as_str())
        .collect::<HashSet<_>>()
        .len() as u64
}

pub(super) fn stats_json(stats: &Stats, diags: &[Diagnostic]) -> serde_json::Value {
    let mut doc = serde_json::json!(stats);
    doc["findings"] = diags.len().into();
    doc["rules"] = serde_json::json!(rule_counts(diags));
    doc
}

fn plural_files(n: u64) -> String {
    format!("{} file{}", commas(n), if n == 1 { "" } else { "s" })
}

pub fn render_stats(s: &Stats, diags: &[Diagnostic]) -> String {
    let mut out = String::from("\n");
    for (label, value) in [
        ("files", commas(s.files)),
        ("skipped", commas(s.skipped)),
        ("lines", commas(s.lines)),
        ("wall", format!("{:.3}s", s.wall_secs)),
    ] {
        out.push_str(&format!("  {:<10}{:>10}\n", label, value));
    }
    out.push_str(&format!(
        "  {:<10}{:>10} lines/s\n",
        "rate",
        commas(s.lines_per_sec)
    ));
    if diags.is_empty() {
        return out;
    }
    out.push_str(&format!(
        "\n  findings  {} in {}\n",
        commas(diags.len() as u64),
        plural_files(distinct_files(diags))
    ));
    let rows = rule_counts(diags);
    let count_width = rows
        .iter()
        .map(|r| commas(r.count).len())
        .max()
        .unwrap_or(0);
    let name_width = rows.iter().map(|r| r.name.len()).max().unwrap_or(0);
    for r in &rows {
        out.push_str(&format!(
            "  {:>count_width$}  {}  {}  {:<name_width$}  ({})\n",
            commas(r.count),
            r.code,
            r.tier.label(),
            r.name,
            plural_files(r.files),
        ));
    }
    out
}

pub(super) fn commas(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out.chars().rev().collect()
}
