use super::literals::{reach, required_literals, Reach};
use super::{merge_overlapping, ProseDoc};
use crate::rules::panels::PANELS;
use aho_corasick::{AhoCorasick, AhoCorasickKind};
use regex::{Captures, Match, Regex};
use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::{LazyLock, OnceLock};

// pieces are concatenated: a const cannot be formatted
pub struct Panel {
    pieces: &'static [&'static str],
    re: OnceLock<Regex>,
    slot: OnceLock<usize>,
    reach: OnceLock<Reach>,
}

impl Panel {
    pub(crate) const fn new(pieces: &'static [&'static str]) -> Panel {
        Panel {
            pieces,
            re: OnceLock::new(),
            slot: OnceLock::new(),
            reach: OnceLock::new(),
        }
    }

    pub(crate) fn find_in<'h>(&self, doc: &'h ProseDoc) -> Vec<Match<'h>> {
        self.search(doc, self.regions(doc), |hay, at| {
            self.find_at(hay, at).map(|m| (m, m.end()))
        })
    }

    pub(crate) fn captures_in<'h>(&self, doc: &'h ProseDoc) -> Vec<Captures<'h>> {
        self.search(doc, self.regions(doc), |hay, at| {
            let caps = self.captures_at(hay, at)?;
            let end = caps.get_match().end();
            Some((caps, end))
        })
    }

    fn search<'h, T>(
        &self,
        doc: &'h ProseDoc,
        regions: Vec<Region>,
        next: impl Fn(&'h str, usize) -> Option<(T, usize)>,
    ) -> Vec<T> {
        let mut found = Vec::new();
        for (mut at, end) in regions {
            while let Some((hit, hit_end)) = next(&doc.masked[..end], at) {
                found.push(hit);
                at = hit_end;
            }
        }
        found
    }

    // every match lies inside exactly one region
    fn regions(&self, doc: &ProseDoc) -> Vec<Region> {
        let hits = doc.panel_hits.get_or_init(|| SCAN.run(&doc.masked));
        match (self.slot.get(), hits) {
            (Some(&slot), Some(hits)) => {
                let near = hits[slot].iter();
                merge(near.map(|&(end, literal)| region(doc, end, SCAN.reach[literal])))
            }
            _ => vec![(0, doc.masked.len())],
        }
    }

    // each match must hold one of these bytes
    pub(crate) fn find_near<'h>(&self, doc: &'h ProseDoc, bytes: &[usize]) -> Vec<Match<'h>> {
        let reach = *self.reach.get_or_init(|| reach(&self.pieces.concat()));
        let near = bytes.iter().map(|&byte| region(doc, byte, reach));
        self.search(doc, merge(near), |hay, at| {
            self.find_at(hay, at).map(|m| (m, m.end()))
        })
    }
}

impl Deref for Panel {
    type Target = Regex;

    fn deref(&self) -> &Regex {
        self.re
            .get_or_init(|| Regex::new(&self.pieces.concat()).unwrap())
    }
}

type Region = (usize, usize);

fn region(doc: &ProseDoc, literal_end: usize, reach: Reach) -> Region {
    let text = doc.masked.as_str();
    let (mut start, mut end) = match reach.gaps {
        Some(gaps) => (
            start_after_gaps(text, literal_end, gaps),
            end_before_gaps(text, literal_end, gaps),
        ),
        None => (0, text.len()),
    };
    if reach.one_line {
        let line = doc.line_span(literal_end - 1);
        start = start.max(line.0);
        end = end.min(line.1);
    }
    if reach.sees_line_end && end < text.len() {
        end = doc.line_span(end).1;
    }
    (start, end)
}

fn start_after_gaps(text: &str, from: usize, gaps: usize) -> usize {
    let before = text[..from].char_indices().rev();
    before
        .map(|(i, c)| (i + c.len_utf8(), c.is_whitespace()))
        .scan(false, opens_gap)
        .flatten()
        .nth(gaps)
        .unwrap_or(0)
}

fn end_before_gaps(text: &str, from: usize, gaps: usize) -> usize {
    let after = text[from..].char_indices();
    after
        .map(|(i, c)| (from + i, c.is_whitespace()))
        .scan(false, opens_gap)
        .flatten()
        .nth(gaps)
        .unwrap_or(text.len())
}

fn opens_gap(in_gap: &mut bool, (edge, blank): (usize, bool)) -> Option<Option<usize>> {
    let was_blank = std::mem::replace(in_gap, blank);
    Some((blank && !was_blank).then_some(edge))
}

fn merge(regions: impl Iterator<Item = Region>) -> Vec<Region> {
    let mut regions: Vec<Region> = regions.collect();
    regions.sort_unstable();
    merge_overlapping(regions)
}

// ASCII letters whose Unicode case folding leaves ASCII
const FOLDS_BEYOND_ASCII: [&str; 2] = ["\u{17F}", "\u{212A}"];

pub(super) type PanelHits = Vec<Vec<(usize, usize)>>;

struct Scan {
    automaton: AhoCorasick,
    // by literal; empty marks a folding exception
    owners: Vec<Vec<Owner>>,
    reach: Vec<Reach>,
    panels: usize,
}

struct Owner {
    panel: usize,
    reach: usize,
}

static SCAN: LazyLock<Scan> = LazyLock::new(|| {
    let mut by_literal: BTreeMap<String, Vec<Owner>> = BTreeMap::new();
    let mut reach = Vec::new();
    let mut panels = 0;
    for panel in PANELS {
        let Some(literals) = required_literals(&panel.pieces.concat()) else {
            continue;
        };
        for literal in literals {
            let owner = Owner {
                panel: panels,
                reach: reach.len(),
            };
            by_literal.entry(literal.text).or_default().push(owner);
            reach.push(literal.reach);
        }
        panel.slot.get_or_init(|| panels);
        panels += 1;
    }
    by_literal.extend(FOLDS_BEYOND_ASCII.map(|c| (c.to_string(), Vec::new())));
    Scan {
        automaton: AhoCorasick::builder()
            .ascii_case_insensitive(true)
            .kind(Some(AhoCorasickKind::DFA))
            .build(by_literal.keys())
            .unwrap(),
        owners: by_literal.into_values().collect(),
        reach,
        panels,
    }
});

impl Scan {
    // literal end and reach; none means search everything
    fn run(&self, text: &str) -> Option<PanelHits> {
        let mut hits = vec![Vec::new(); self.panels];
        for m in self.automaton.find_overlapping_iter(text) {
            let owners = &self.owners[m.pattern().as_usize()];
            if owners.is_empty() {
                return None;
            }
            for owner in owners {
                hits[owner.panel].push((m.end(), owner.reach));
            }
        }
        Some(hits)
    }
}

// builds the literal scan without compiling panels
pub fn prewarm_scan() {
    LazyLock::force(&SCAN);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn assert_exact(text: &str) {
        let doc = ProseDoc::parse(text);
        for panel in PANELS {
            let found: Vec<_> = panel.find_in(&doc).iter().map(|m| m.range()).collect();
            let plain: Vec<_> = panel.find_iter(&doc.masked).map(|m| m.range()).collect();
            assert_eq!(found, plain, "{} on {text:?}", panel.as_str());
        }
    }

    fn assert_exact_under(dir: &Path) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                assert_exact_under(&path);
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                assert_exact(&text);
                assert_exact(&text.replace('s', "\u{17F}").replace('K', "\u{212A}"));
                assert_exact(&text.to_uppercase());
                assert_exact(&text.replace('\n', " "));
                assert_exact(&text.replace(". ", ".\r\n").replace(' ', "\u{A0}"));
            }
        }
    }

    #[test]
    fn panels_find_what_their_plain_regex_finds() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_exact_under(&root.join("tests/fixtures"));
        assert_exact_under(&root.join("docs"));
    }

    #[test]
    fn panels_are_exact_on_shuffled_phrases() {
        let phrases: Vec<String> = PANELS
            .iter()
            .flat_map(|p| p.as_str().split(['|', '(', ')', '?', '[', ']']))
            .filter(|part| part.len() > 3 && !part.contains(['\\', '{', '^']))
            .map(str::to_string)
            .collect();
        let glue = [
            " ", "\n", ", ", ". ", "\u{E9} ", "'s ", "\n\n- ", "? ", "_HERE ", "1: ",
        ];
        for step in 1..=6 {
            let mut text = String::new();
            for (i, _) in phrases.iter().enumerate() {
                text.push_str(&phrases[i * step * 7 % phrases.len()]);
                text.push_str(glue[(i * step + i / 3) % glue.len()]);
            }
            for line in text.split_inclusive("\n\n") {
                assert_exact(line);
            }
            assert_exact(&text);
        }
    }

    #[test]
    fn a_region_spans_the_gaps_a_match_may_hold() {
        static THREE: Panel = Panel::new(&[r"\w+,\s+\w+,\s+and\s+\w+"]);
        let doc = ProseDoc::parse("so a b,\n c,  and\u{A0}d e f g h i j. x, y, and z\n");
        let comma = doc.masked.find("c,").unwrap() + 2;
        let near = THREE.find_near(&doc, &[comma]);
        let texts: Vec<_> = near.iter().map(Match::as_str).collect();
        assert_eq!(texts, ["b,\n c,  and\u{A0}d"]);
        assert!(THREE.find_near(&doc, &[]).is_empty());
    }

    #[test]
    fn every_panel_consumes_text() {
        for panel in PANELS {
            assert!(!panel.is_match(""), "{}", panel.as_str());
        }
    }

    #[test]
    fn an_absent_literal_leaves_the_regex_uncompiled() {
        static RARE: Panel = Panel::new(&[r"(?i)zzyzx road"]);
        let doc = ProseDoc::parse("Nothing here.\n");
        assert_eq!(RARE.regions(&doc), [(0, doc.masked.len())], "unlisted");
        let cliche = &crate::prose_words::CLICHE_PHRASES;
        assert!(cliche.regions(&doc).is_empty());
    }
}
