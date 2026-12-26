const GRAM: usize = 4;
const BITS: u32 = 16;
const COMMON: &[u8] = b" etaoinsrhl";

struct Needle {
    key: u32,
    // from literal start to gram end
    lead: usize,
    text: String,
    id: usize,
}

pub(super) struct Grams {
    filter: Vec<u32>,
    needles: Vec<Needle>,
    // by last byte, under one gram long
    short: Vec<Vec<Short>>,
}

struct Short {
    text: String,
    id: usize,
}

fn slot(gram: u32) -> (usize, u32) {
    let hash = gram.wrapping_mul(0x9E37_79B1) >> (32 - BITS);
    ((hash >> 5) as usize, 1 << (hash & 31))
}

// folds case, and some symbols too
fn fold(b: u8) -> u32 {
    u32::from(b | 0x20)
}

fn pack(gram: &[u8]) -> u32 {
    gram.iter().fold(0, |key, &b| (key << 8) | fold(b))
}

impl Grams {
    // takes lowercase literals; ids are their order
    pub(super) fn new<'l>(literals: impl Iterator<Item = &'l str>) -> Grams {
        let mut grams = Grams {
            filter: vec![0; 1 << (BITS - 5)],
            needles: Vec::new(),
            short: std::iter::repeat_with(Vec::new).take(256).collect(),
        };
        for (id, literal) in literals.enumerate() {
            let bytes = literal.as_bytes();
            let common = |gram: &[u8]| gram.iter().filter(|b| COMMON.contains(b)).count();
            let rarest = bytes
                .windows(GRAM)
                .enumerate()
                .min_by_key(|(_, gram)| common(gram));
            let Some((start, gram)) = rarest else {
                let last = bytes[bytes.len() - 1];
                let text = literal.to_string();
                grams.short[fold(last) as usize].push(Short { text, id });
                continue;
            };
            let key = pack(gram);
            let (word, bit) = slot(key);
            grams.filter[word] |= bit;
            grams.needles.push(Needle {
                key,
                lead: start + GRAM,
                text: literal.to_string(),
                id,
            });
        }
        grams.needles.sort_unstable_by_key(|n| n.key);
        grams
    }

    // found receives a literal id and end
    pub(super) fn scan(&self, text: &str, mut found: impl FnMut(usize, usize)) {
        let text = text.as_bytes();
        let mut gram = 0u32;
        for (i, &b) in text.iter().enumerate() {
            gram = (gram << 8) | fold(b);
            let (word, bit) = slot(gram);
            if self.filter[word] & bit != 0 {
                self.compare(gram, text, i + 1, &mut found);
            }
            for short in &self.short[fold(b) as usize] {
                let start = (i + 1).checked_sub(short.text.len());
                let here = start.map(|start| &text[start..=i]);
                if here.is_some_and(|h| h.eq_ignore_ascii_case(short.text.as_bytes())) {
                    found(short.id, i + 1);
                }
            }
        }
    }

    fn compare(&self, key: u32, text: &[u8], at: usize, found: &mut impl FnMut(usize, usize)) {
        let first = self.needles.partition_point(|n| n.key < key);
        for needle in self.needles[first..].iter().take_while(|n| n.key == key) {
            let Some(start) = at.checked_sub(needle.lead) else {
                continue;
            };
            let end = start + needle.text.len();
            let here = text.get(start..end);
            if here.is_some_and(|h| h.eq_ignore_ascii_case(needle.text.as_bytes())) {
                found(needle.id, end);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scan_finds_every_overlapping_occurrence() {
        let literals = [
            "?", "_", "](", "<!--", "http", "aaaa", "aaaaa", "in order", "order to", "s not",
            "note", "gita", "agita", "\u{e9} e",
        ];
        let grams = Grams::new(literals.iter().copied());
        for text in [
            "",
            "a",
            "???",
            "aaaaaaa AAAAA",
            "In Order To note: it's NOT](x_y) <!-- http",
            "\u{e9} e agitagita \u{212A}note\u{17F} n\u{f4}te",
            "note",
            "s no",
        ] {
            let mut found = Vec::new();
            grams.scan(text, |id, end| found.push((end, id)));
            found.sort_unstable();
            let lower = text.to_ascii_lowercase();
            let mut plain = Vec::new();
            for (id, literal) in literals.iter().enumerate() {
                let starts = (0..lower.len())
                    .filter(|&i| lower.as_bytes()[i..].starts_with(literal.as_bytes()));
                plain.extend(starts.map(|i| (i + literal.len(), id)));
            }
            plain.sort_unstable();
            assert_eq!(found, plain, "{text:?}");
        }
    }
}
