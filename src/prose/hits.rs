use super::ProseDoc;
use regex::{Match, Regex};
use std::collections::HashMap;

// frontmatter and URLs are not prose
pub(crate) fn is_prose(doc: &ProseDoc, byte: usize) -> bool {
    !doc.in_frontmatter(byte) && !doc.in_url(byte)
}

pub(crate) fn matches<'h, 'd: 'h>(
    doc: &'h ProseDoc<'d>,
    re: &'h Regex,
) -> impl Iterator<Item = Match<'h>> + 'h {
    re.find_iter(&doc.masked)
        .filter(|m| is_prose(doc, m.start()))
}

pub(crate) fn starts<'h, 'd: 'h>(
    doc: &'h ProseDoc<'d>,
    re: &'h Regex,
) -> impl Iterator<Item = usize> + 'h {
    matches(doc, re).map(|m| m.start())
}

// HashMap order is random and breaks baselines
pub(crate) fn earliest_qualifying(
    tally: &HashMap<String, (usize, usize)>,
    min_count: usize,
) -> Option<&str> {
    tally
        .iter()
        .filter(|&(_, &(count, _))| count >= min_count)
        .min_by_key(|&(_, &(_, first))| first)
        .map(|(phrase, _)| phrase.as_str())
}

#[derive(Default)]
pub(crate) struct Tally {
    pub total: usize,
    // min byte: separate passes arrive out of order
    first: Option<(usize, String)>,
    per_phrase: HashMap<String, (usize, usize)>,
}

impl Tally {
    // counts toward density, never toward repetition
    pub fn count(&mut self, m: Match, weight: usize) {
        self.total += weight;
        if self.first.as_ref().is_none_or(|f| m.start() < f.0) {
            self.first = Some((m.start(), m.as_str().to_lowercase()));
        }
    }

    pub fn add(&mut self, m: Match, weight: usize) {
        self.count(m, weight);
        let entry = self
            .per_phrase
            .entry(m.as_str().to_lowercase())
            .or_insert((0, m.start()));
        entry.0 += 1;
        entry.1 = entry.1.min(m.start());
    }

    pub fn first_byte(&self) -> Option<usize> {
        self.first.as_ref().map(|&(byte, _)| byte)
    }

    pub fn first_phrase(&self) -> Option<&str> {
        self.first.as_ref().map(|(_, phrase)| phrase.as_str())
    }

    pub fn repeated(&self, min_count: usize) -> Option<&str> {
        earliest_qualifying(&self.per_phrase, min_count)
    }
}
