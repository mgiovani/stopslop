use super::literals::{span, Literal, Span};
use super::reach::Reach;
use super::scan::{distinct, SCAN};
use super::trim::trimmed;
use super::{merge_overlapping, ProseDoc};
use regex::{Captures, Match, Regex};
use std::ops::Deref;
use std::sync::{LazyLock, OnceLock};

// pieces are concatenated: a const cannot be formatted
pub struct Panel {
    pieces: &'static [&'static str],
    // Unicode word classes make ASCII copies worthwhile
    has_words: bool,
    re: OnceLock<Regex>,
    ascii: OnceLock<Regex>,
    // trimmed to the first document, ASCII last
    first: [OnceLock<(Vec<usize>, Regex)>; 2],
    slot: OnceLock<usize>,
    span: OnceLock<Span>,
}

impl Panel {
    pub(crate) const fn new(pieces: &'static [&'static str]) -> Panel {
        Panel {
            pieces,
            has_words: any_has_words(pieces),
            re: OnceLock::new(),
            ascii: OnceLock::new(),
            first: [const { OnceLock::new() }; 2],
            slot: OnceLock::new(),
            span: OnceLock::new(),
        }
    }

    pub(super) fn pieces(&self) -> &'static [&'static str] {
        self.pieces
    }

    pub(super) fn pattern(&self) -> String {
        self.pieces.concat()
    }

    pub(super) fn listed_as(&self, slot: usize) {
        self.slot.get_or_init(|| slot);
    }

    pub(crate) fn find_in<'h>(&self, doc: &'h ProseDoc) -> Vec<Match<'h>> {
        let (regions, present) = self.regions(doc);
        self.search(doc, regions, present.as_deref(), next_match)
    }

    pub(crate) fn captures_in<'h>(&self, doc: &'h ProseDoc) -> Vec<Captures<'h>> {
        let (regions, present) = self.regions(doc);
        self.search(doc, regions, present.as_deref(), next_captures)
    }

    fn search<'h, T>(
        &self,
        doc: &'h ProseDoc,
        regions: Vec<Region>,
        present: Option<&[usize]>,
        next: impl Fn(&Regex, &'h str, usize) -> Option<(T, usize)>,
    ) -> Vec<T> {
        let mut found = Vec::new();
        for (mut at, end) in regions {
            let re = self.regex_for(present, doc.masked[at..end].is_ascii());
            while let Some((hit, hit_end)) = next(re, &doc.masked[..end], at) {
                found.push(hit);
                at = hit_end;
            }
        }
        found
    }

    // present: the panel's literals this text holds
    fn regex_for(&self, present: Option<&[usize]>, ascii: bool) -> &Regex {
        let ascii = ascii && self.has_words;
        let whole = if ascii { &self.ascii } else { &self.re };
        if let (None, Some(present)) = (whole.get(), present) {
            let first = &self.first[usize::from(ascii)];
            let (kept, re) =
                first.get_or_init(|| (present.to_vec(), self.trimmed_to(present, ascii)));
            if present.iter().all(|literal| kept.contains(literal)) {
                return re;
            }
        }
        if !ascii {
            return self;
        }
        let compile = || trimmed(&self.pattern(), &[], true);
        self.ascii.get_or_init(compile)
    }

    fn trimmed_to(&self, present: &[usize], ascii: bool) -> Regex {
        let own = self.slot.get().map_or(0..0, |&slot| SCAN.own[slot].clone());
        let text = |literal: usize| &*SCAN.literals[literal].text;
        let absent: Vec<&str> = own
            .map(text)
            .filter(|absent| !present.iter().any(|&l| text(l) == *absent))
            .collect();
        trimmed(&self.pattern(), &absent, ascii)
    }

    // for text other than the document
    pub(crate) fn find<'t>(&self, text: &'t str) -> Option<Match<'t>> {
        self.for_text(text)?.find(text)
    }

    pub(crate) fn is_match(&self, text: &str) -> bool {
        self.for_text(text).is_some_and(|re| re.is_match(text))
    }

    // none when a required literal is missing
    fn for_text(&self, text: &str) -> Option<&Regex> {
        let scan = LazyLock::force(&SCAN);
        let slot = self.slot.get();
        let present = slot.and_then(|&slot| scan.present(slot, text));
        if present.as_ref().is_some_and(Vec::is_empty) {
            return None;
        }
        Some(self.regex_for(present.as_deref(), text.is_ascii()))
    }

    // every match lies inside exactly one region
    fn regions(&self, doc: &ProseDoc) -> (Vec<Region>, Option<Vec<usize>>) {
        let hits = doc.panel_hits.get_or_init(|| SCAN.run(&doc.masked));
        let (Some(&slot), Some(hits)) = (self.slot.get(), hits) else {
            return (vec![(0, doc.masked.len())], None);
        };
        let near = hits[slot].iter().map(|&(end, literal)| {
            let Literal { text, span } = &SCAN.literals[literal];
            region(doc, end - text.len(), end, *span)
        });
        let present = distinct(hits[slot].iter().map(|&(_, literal)| literal));
        (merge(near), Some(present))
    }

    // each match must hold one of these bytes
    pub(crate) fn find_near<'h>(&self, doc: &'h ProseDoc, bytes: &[usize]) -> Vec<Match<'h>> {
        self.search(doc, self.around(doc, bytes), None, next_match)
    }

    pub(crate) fn captures_near<'h>(
        &self,
        doc: &'h ProseDoc,
        bytes: &[usize],
    ) -> Vec<Captures<'h>> {
        self.search(doc, self.around(doc, bytes), None, next_captures)
    }

    fn around(&self, doc: &ProseDoc, bytes: &[usize]) -> Vec<Region> {
        if bytes.is_empty() {
            return Vec::new();
        }
        let span = *self.span.get_or_init(|| span(&self.pattern()));
        merge(bytes.iter().map(|&byte| region(doc, byte, byte, span)))
    }
}

fn next_match<'h>(re: &Regex, text: &'h str, at: usize) -> Option<(Match<'h>, usize)> {
    re.find_at(text, at).map(|m| (m, m.end()))
}

fn next_captures<'h>(re: &Regex, text: &'h str, at: usize) -> Option<(Captures<'h>, usize)> {
    let caps = re.captures_at(text, at)?;
    let end = caps.get_match().end();
    Some((caps, end))
}

impl Deref for Panel {
    type Target = Regex;

    fn deref(&self) -> &Regex {
        self.re.get_or_init(|| Regex::new(&self.pattern()).unwrap())
    }
}

const fn any_has_words(pieces: &[&str]) -> bool {
    let mut piece = 0;
    while piece < pieces.len() {
        let bytes = pieces[piece].as_bytes();
        let mut i = 1;
        while i < bytes.len() {
            if bytes[i - 1] == b'\\' && matches!(bytes[i], b'w' | b'W') {
                return true;
            }
            i += 1;
        }
        piece += 1;
    }
    false
}

type Region = (usize, usize);

fn region(doc: &ProseDoc, start: usize, end: usize, span: Span) -> Region {
    let text = doc.masked.as_str();
    let Reach {
        gaps, rest_of_line, ..
    } = span.before;
    let mut from = gaps.map_or(0, |gaps| start_after_gaps(text, start, gaps));
    if rest_of_line {
        from = doc.line_span(from).0;
    }
    let Reach {
        gaps, rest_of_line, ..
    } = span.after;
    let mut to = gaps.map_or(text.len(), |gaps| end_before_gaps(text, end, gaps));
    if rest_of_line || span.sees_line_end {
        to = doc.line_span(to).1;
    }
    (from, to)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::panels::PANELS;
    use std::path::Path;

    fn assert_exact(text: &str) {
        let doc = ProseDoc::parse(text);
        for panel in PANELS {
            let groups =
                |caps: &Captures| -> Vec<_> { caps.iter().map(|g| g.map(|m| m.range())).collect() };
            let found: Vec<_> = panel.captures_in(&doc).iter().map(groups).collect();
            let plain = panel.captures_iter(&doc.masked).map(|c| groups(&c));
            assert_eq!(found, plain.collect::<Vec<_>>(), "{}", panel.as_str());
            let found: Vec<_> = panel.find_in(&doc).iter().map(|m| m.range()).collect();
            let plain: Vec<_> = panel.find_iter(&doc.masked).map(|m| m.range()).collect();
            assert_eq!(found, plain, "{} on {text:?}", panel.as_str());
        }
    }

    // find_in may be past its first document
    fn assert_trimmed_exact(text: &str) {
        let doc = ProseDoc::parse(text);
        for panel in PANELS {
            let (regions, present) = panel.regions(&doc);
            let Some(present) = present else { continue };
            for (start, end) in regions.into_iter().take(1) {
                let text = &doc.masked[start..end];
                let re = panel.trimmed_to(&present, text.is_ascii());
                let groups =
                    |c: Captures| -> Vec<_> { c.iter().map(|g| g.map(|m| m.range())).collect() };
                let found: Vec<_> = re.captures_iter(text).map(groups).collect();
                let plain: Vec<_> = panel.captures_iter(text).map(groups).collect();
                assert_eq!(found, plain, "{re} for {}", panel.as_str());
            }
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
            for (i, line) in text.split_inclusive("\n\n").enumerate() {
                assert_exact(line);
                if i % 6 == step - 1 {
                    assert_trimmed_exact(line);
                }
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
        assert_eq!(RARE.regions(&doc).0, [(0, doc.masked.len())], "unlisted");
        let cliche = &crate::prose_words::CLICHE_PHRASES;
        assert!(cliche.regions(&doc).0.is_empty());
    }
}
