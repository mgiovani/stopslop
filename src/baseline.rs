use crate::diagnostic::Diagnostic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const DEFAULT_PATH: &str = ".stopslop-baseline.json";

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Baseline {
    // counted, not a set: messages repeat per file
    accepted: BTreeMap<String, usize>,
}

// ignore lines and digits so edits stay baselined
pub fn fingerprint(d: &Diagnostic) -> String {
    let message: String = d
        .message
        .chars()
        .map(|c| if c.is_ascii_digit() { '#' } else { c })
        .collect();
    format!(
        "{}|{}|{}",
        d.code,
        crate::paths::strip_dot_slash(&d.path),
        message
    )
}

// old ./-keyed baselines must keep matching
fn normalize_keys(accepted: BTreeMap<String, usize>) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for (key, count) in accepted {
        let normalized = match key.split_once('|') {
            Some((code, rest)) => match rest.split_once('|') {
                Some((path, message)) => {
                    format!("{code}|{}|{message}", crate::paths::strip_dot_slash(path))
                }
                None => key,
            },
            None => key,
        };
        *out.entry(normalized).or_insert(0) += count;
    }
    out
}

impl Baseline {
    pub fn load(path: &Path) -> anyhow::Result<Baseline> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            anyhow::anyhow!(
                "reading baseline {}: {e} (create one with --write-baseline)",
                path.display()
            )
        })?;
        let b: Baseline = serde_json::from_str(&text)
            .map_err(|e| anyhow::anyhow!("parsing baseline {}: {e}", path.display()))?;
        Ok(Baseline {
            accepted: normalize_keys(b.accepted),
        })
    }

    pub fn write(path: &Path, diags: &[Diagnostic]) -> anyhow::Result<usize> {
        let mut accepted: BTreeMap<String, usize> = BTreeMap::new();
        for d in diags {
            *accepted.entry(fingerprint(d)).or_insert(0) += 1;
        }
        let text = serde_json::to_string_pretty(&Baseline { accepted })?;
        std::fs::write(path, text + "\n")
            .map_err(|e| anyhow::anyhow!("writing baseline {}: {e}", path.display()))?;
        Ok(diags.len())
    }

    pub fn filter(&self, diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
        let mut remaining = self.accepted.clone();
        diags
            .into_iter()
            .filter(|d| match remaining.get_mut(&fingerprint(d)) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    false
                }
                _ => true,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Tier;

    fn diag(code: &'static str, path: &str, line: usize, message: &str) -> Diagnostic {
        Diagnostic {
            code,
            name: "test",
            tier: Tier::A,
            path: path.to_string(),
            line,
            col: 1,
            message: message.to_string(),
            fix: None,
        }
    }

    #[test]
    fn fingerprint_ignores_line_and_digits() {
        let a = diag(
            "SLOP015",
            "a.md",
            3,
            "high density (7 occurrences vs threshold 5)",
        );
        let b = diag(
            "SLOP015",
            "a.md",
            91,
            "high density (8 occurrences vs threshold 5)",
        );
        assert_eq!(fingerprint(&a), fingerprint(&b));
    }

    #[test]
    fn fingerprint_separates_code_path_and_message() {
        let a = diag("SLOP014", "a.md", 1, "cliché");
        assert_ne!(
            fingerprint(&a),
            fingerprint(&diag("SLOP014", "b.md", 1, "cliché"))
        );
        assert_ne!(
            fingerprint(&a),
            fingerprint(&diag("SLOP016", "a.md", 1, "cliché"))
        );
    }

    #[test]
    fn fingerprint_ignores_dot_slash_prefix() {
        assert_eq!(
            fingerprint(&diag("SLOP017", "x.md", 1, "density high")),
            fingerprint(&diag("SLOP017", "./x.md", 9, "density high"))
        );
    }

    #[test]
    fn baseline_absorbs_across_path_spellings() {
        let written = baseline_of(&[diag("SLOP017", "x.md", 1, "density high")]);
        assert!(written
            .filter(vec![diag("SLOP017", "./x.md", 4, "density high")])
            .is_empty());

        let legacy = Baseline {
            accepted: normalize_keys(BTreeMap::from([(
                "SLOP017|./x.md|density high".to_string(),
                1,
            )])),
        };
        assert!(legacy
            .filter(vec![diag("SLOP017", "x.md", 4, "density high")])
            .is_empty());
    }

    fn baseline_of(diags: &[Diagnostic]) -> Baseline {
        let mut accepted = BTreeMap::new();
        for d in diags {
            *accepted.entry(fingerprint(d)).or_insert(0) += 1;
        }
        Baseline { accepted }
    }

    #[test]
    fn filter_drops_accepted_and_keeps_new() {
        let baseline = baseline_of(&[diag("SLOP014", "a.md", 1, "stock cliché")]);
        let kept = baseline.filter(vec![
            diag("SLOP014", "a.md", 40, "stock cliché"), // same finding, moved
            diag("SLOP014", "b.md", 1, "stock cliché"),  // new file
        ]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].path, "b.md");
    }

    #[test]
    fn accepted_count_bounds_how_many_are_absorbed() {
        let d = diag("SLOP025", "a.md", 3, "unsourced weasel attribution");
        let baseline = baseline_of(std::slice::from_ref(&d));
        let kept = baseline.filter(vec![
            d.clone(),
            diag("SLOP025", "a.md", 9, "unsourced weasel attribution"),
        ]);
        assert_eq!(
            kept.len(),
            1,
            "a second, NEW occurrence must still be reported"
        );
    }

    #[test]
    fn removing_one_occurrence_reports_nothing() {
        let d = diag("SLOP025", "a.md", 3, "unsourced weasel attribution");
        let baseline = baseline_of(&[d.clone(), d.clone()]);
        assert!(baseline.filter(vec![d]).is_empty());
    }

    #[test]
    fn write_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("baseline.json");
        let d = diag("SLOP014", "a.md", 1, "stock cliché");
        let n = Baseline::write(&path, &[d.clone(), d.clone()]).unwrap();
        assert_eq!(n, 2);
        let loaded = Baseline::load(&path).unwrap();
        assert!(loaded.filter(vec![d.clone(), d.clone()]).is_empty());
        assert_eq!(loaded.filter(vec![d.clone(), d.clone(), d]).len(), 1);
    }
}
