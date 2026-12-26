use super::grams::Grams;
use super::literals::{required_literals, Literal, Span};
use super::panel::Panel;
use super::reach::Reach;
use crate::rules::panels::{PANELS, TEXT_PANELS};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::LazyLock;

// `just panel-literals` writes it; stale lines are recomputed
const TABLE: &str = include_str!("panel_literals.tsv");
const NO_LITERALS: &str = "-";

// ASCII letters whose Unicode case folding leaves ASCII
const FOLDS_BEYOND_ASCII: [char; 2] = ['\u{17F}', '\u{212A}'];

// by panel: literal end, and the literal
pub(super) type PanelHits = Vec<Vec<(usize, usize)>>;

pub(super) struct Scan {
    grams: Grams,
    // by distinct text
    owners: Vec<Vec<Owner>>,
    pub(super) literals: Vec<Literal>,
    // by panel, positions in literals
    pub(super) own: Vec<Range<usize>>,
}

struct Owner {
    panel: usize,
    literal: usize,
}

pub(super) static SCAN: LazyLock<Scan> = LazyLock::new(|| {
    let mut by_text: BTreeMap<String, Vec<Owner>> = BTreeMap::new();
    let mut all = Vec::new();
    let mut own: Vec<Range<usize>> = Vec::new();
    let mut lines = TABLE.lines();
    for (i, panel) in PANELS.iter().chain(TEXT_PANELS).enumerate() {
        let line = lines.next().and_then(|l| l.strip_prefix(&key(panel)));
        let literals = line.map_or_else(|| required_literals(&panel.pattern()), read);
        let Some(literals) = literals else { continue };
        let first = all.len();
        for literal in literals {
            let owner = Owner {
                panel: own.len(),
                literal: all.len(),
            };
            // short texts are searched directly
            if i < PANELS.len() {
                let text = literal.text.to_string();
                by_text.entry(text).or_default().push(owner);
            }
            all.push(literal);
        }
        panel.listed_as(own.len());
        own.push(first..all.len());
    }
    Scan {
        grams: Grams::new(by_text.keys().map(String::as_str)),
        owners: by_text.into_values().collect(),
        literals: all,
        own,
    }
});

impl Scan {
    // none means search everything
    pub(super) fn run(&self, text: &str) -> Option<PanelHits> {
        if folds_beyond_ascii(text) {
            return None;
        }
        let mut hits = vec![Vec::new(); self.own.len()];
        self.grams.scan(text, |distinct, end| {
            for owner in &self.owners[distinct] {
                hits[owner.panel].push((end, owner.literal));
            }
        });
        Some(hits)
    }

    // one panel's literals, for a short text
    pub(super) fn present(&self, panel: usize, text: &str) -> Option<Vec<usize>> {
        if folds_beyond_ascii(text) {
            return None;
        }
        let own = self.own[panel].clone();
        Some(
            own.filter(|&l| holds(text, &self.literals[l].text))
                .collect(),
        )
    }
}

fn folds_beyond_ascii(text: &str) -> bool {
    !text.is_ascii() && FOLDS_BEYOND_ASCII.iter().any(|&c| text.contains(c))
}

fn holds(text: &str, literal: &str) -> bool {
    let literal = literal.as_bytes();
    let mut windows = text.as_bytes().windows(literal.len());
    windows.any(|w| w[0].eq_ignore_ascii_case(&literal[0]) && w.eq_ignore_ascii_case(literal))
}

pub(super) fn distinct(literals: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut all: Vec<usize> = literals.collect();
    all.sort_unstable();
    all.dedup();
    all
}

// FNV-1a over the pattern
fn key(panel: &Panel) -> String {
    let bytes = panel.pieces().iter().flat_map(|p| p.bytes());
    let hash = bytes.fold(0xCBF2_9CE4_8422_2325_u64, |hash, b| {
        (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01B3)
    });
    format!("{hash:016x}\t")
}

fn read(line: &'static str) -> Option<Vec<Literal>> {
    if line == NO_LITERALS {
        return None;
    }
    let mut fields = line.split('\t');
    let mut literals = Vec::new();
    while let Some(text) = fields.next() {
        let mut field = || fields.next().unwrap_or_default();
        let span = Span {
            before: Reach::read(field()),
            after: Reach::read(field()),
            sees_line_end: field() == "$",
        };
        literals.push(Literal {
            text: text.into(),
            span,
        });
    }
    Some(literals)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(panel: &Panel) -> String {
        let Some(literals) = required_literals(&panel.pattern()) else {
            return key(panel) + NO_LITERALS;
        };
        let fields = literals.iter().map(|Literal { text, span }| {
            assert!(!text.contains(['\t', '\n', '\r']), "{text:?}");
            let end = if span.sees_line_end { "$" } else { "" };
            let (before, after) = (span.before.written(), span.after.written());
            format!("{text}\t{before}\t{after}\t{end}")
        });
        key(panel) + &fields.collect::<Vec<_>>().join("\t")
    }

    #[test]
    fn the_literal_table_is_current() {
        let current: String = PANELS
            .iter()
            .chain(TEXT_PANELS)
            .map(|p| line(p) + "\n")
            .collect();
        if std::env::var_os("STOPSLOP_WRITE_PANEL_LITERALS").is_some() {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/prose/panel_literals.tsv");
            std::fs::write(path, &current).unwrap();
            return;
        }
        assert!(
            current == TABLE,
            "a panel changed: run `just panel-literals`"
        );
    }
}
