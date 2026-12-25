use super::literals::{span, Literal, Span};
use super::reach::Reach;
use super::scan::{distinct, SCAN};
use super::trim::{compiled, without_absent};
use super::{merge_overlapping, ProseDoc};
use regex::{Captures, Match, Regex};
use std::ops::Deref;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{LazyLock, OnceLock};

// pieces are concatenated: a const cannot be formatted
pub struct Panel {
    pieces: &'static [&'static str],
    // Unicode word classes make ASCII copies worthwhile
    has_words: bool,
    re: OnceLock<Regex>,
    ascii: OnceLock<Regex>,
    // trimmed to the first document, ASCII last
    first: [OnceLock<Option<Trimmed>>; 2],
    slot: OnceLock<usize>,
    span: OnceLock<Span>,
    gated: AtomicUsize,
}

struct Trimmed {
    present: Vec<usize>,
    re: Regex,
}

// past this, compiling costs less than gating
const GATED_BYTES: usize = 1 << 17;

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
            gated: AtomicUsize::new(0),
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
        let whole = self.whole(ascii);
        if let (None, Some(present)) = (whole.get(), present) {
            let first = &self.first[usize::from(ascii)];
            let first = first.get_or_init(|| self.trimmed_to(present, ascii));
            let holds_all = |t: &&Trimmed| present.iter().all(|l| t.present.contains(l));
            if let Some(trimmed) = first.as_ref().filter(holds_all) {
                return &trimmed.re;
            }
        }
        whole.get_or_init(|| compiled(&self.pattern(), ascii))
    }

    fn whole(&self, ascii: bool) -> &OnceLock<Regex> {
        if ascii && self.has_words {
            &self.ascii
        } else {
            &self.re
        }
    }

    // none when every alternative stays
    fn trimmed_to(&self, present: &[usize], ascii: bool) -> Option<Trimmed> {
        let own = self.slot.get().map_or(0..0, |&slot| SCAN.own[slot].clone());
        let text = |literal: usize| &*SCAN.literals[literal].text;
        let absent: Vec<&str> = own
            .map(text)
            .filter(|absent| !present.iter().any(|&l| text(l) == *absent))
            .collect();
        let whole = self.pattern();
        let pattern = without_absent(&whole, &absent);
        (pattern != whole).then(|| Trimmed {
            present: present.to_vec(),
            re: compiled(&pattern, ascii),
        })
    }

    // for text other than the document
    pub(crate) fn find<'t>(&self, text: &'t str) -> Option<Match<'t>> {
        self.for_text(text)?.find(text)
    }

    pub(crate) fn is_match(&self, text: &str) -> bool {
        self.for_text(text).is_some_and(|re| re.is_match(text))
    }

    pub(crate) fn matches<'t>(
        &self,
        text: &'t str,
    ) -> impl Iterator<Item = Match<'t>> + use<'_, 't> {
        let re = self.for_text(text).into_iter();
        re.flat_map(move |re| re.find_iter(text))
    }

    // none when a required literal is missing
    pub(crate) fn for_text(&self, text: &str) -> Option<&Regex> {
        let ascii = text.is_ascii();
        if let Some(whole) = self.whole(ascii).get() {
            return Some(whole);
        }
        if self.gated.fetch_add(text.len(), Relaxed) > GATED_BYTES {
            return Some(self.regex_for(None, ascii));
        }
        let scan = LazyLock::force(&SCAN);
        let slot = self.slot.get();
        let present = slot.and_then(|&slot| scan.present(slot, text));
        if present.as_ref().is_some_and(Vec::is_empty) {
            return None;
        }
        Some(self.regex_for(present.as_deref(), ascii))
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
    let mut from = gaps.map_or(0, |gaps| doc.gaps().before(text, start, gaps));
    if rest_of_line {
        from = doc.line_span(from).0;
    }
    let Reach {
        gaps, rest_of_line, ..
    } = span.after;
    let mut to = gaps.map_or(text.len(), |gaps| doc.gaps().after(text, end, gaps));
    if rest_of_line || span.sees_line_end {
        to = doc.line_span(to).1;
    }
    (from, to)
}

fn merge(regions: impl Iterator<Item = Region>) -> Vec<Region> {
    let mut regions: Vec<Region> = regions.collect();
    regions.sort_unstable();
    merge_overlapping(regions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::panels::{PANELS, TEXT_PANELS};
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
                let Some(Trimmed { re, .. }) = panel.trimmed_to(&present, text.is_ascii()) else {
                    continue;
                };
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

    #[test]
    fn gated_texts_hold_no_match() {
        let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        let lines = lines_under(Path::new(fixtures));
        let mut matched = 0;
        for panel in TEXT_PANELS {
            let plain = Regex::new(&panel.pattern()).unwrap();
            LazyLock::force(&SCAN);
            let Some(&slot) = panel.slot.get() else {
                continue;
            };
            for line in &lines {
                let gated = SCAN.present(slot, line).is_some_and(|l| l.is_empty());
                let hit = plain.is_match(line);
                assert!(!(gated && hit), "{plain} on {line:?}");
                matched += usize::from(hit);
            }
        }
        assert!(matched > 100, "{matched}");
    }

    fn lines_under(dir: &Path) -> Vec<String> {
        let entries = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
        entries
            .flat_map(|path| {
                if path.is_dir() {
                    return lines_under(&path);
                }
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                text.lines()
                    .flat_map(|l| [l.trim().to_string(), l.trim().to_uppercase()])
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_trimmed_text_panel_finds_what_its_plain_regex_finds() {
        let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        let lines = lines_under(Path::new(fixtures));
        LazyLock::force(&SCAN);
        let mut trimmed: Vec<(usize, Vec<usize>)> = Vec::new();
        for panel in TEXT_PANELS {
            let Some(&slot) = panel.slot.get() else {
                continue;
            };
            let plain = Regex::new(&panel.pattern()).unwrap();
            for line in &lines {
                let present = SCAN.present(slot, line).unwrap_or_default();
                if present.is_empty() || trimmed.contains(&(slot, present.clone())) {
                    continue;
                }
                if let Some(Trimmed { re, .. }) = panel.trimmed_to(&present, line.is_ascii()) {
                    let range = |re: &Regex| re.find(line).map(|m| m.range());
                    assert_eq!(range(&re), range(&plain), "{plain} on {line:?}");
                }
                trimmed.push((slot, present));
            }
        }
        assert!(trimmed.len() > 100, "{}", trimmed.len());
    }

    #[test]
    fn a_long_s_text_is_still_searched() {
        let panel = &crate::rules::rhetoric::recap::POSITIVE_CONCLUSION_PHRASE;
        LazyLock::force(&SCAN);
        assert!(panel.is_match("the \u{17F}ky's the limit"));
    }
}
