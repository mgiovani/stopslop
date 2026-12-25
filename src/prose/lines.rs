use super::ProseDoc;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct ColumnMemo {
    last: Cell<(usize, usize)>,
    checkpoints: RefCell<BTreeMap<usize, Vec<usize>>>,
}

impl ColumnMemo {
    pub(crate) fn line_col(&self, starts: &[usize], source: &str, byte: usize) -> (usize, usize) {
        const STRIDE: usize = 1024;
        let byte = source.floor_char_boundary(byte.min(source.len()));
        let line = line_index(starts, byte);
        let start = starts[line];
        let (last, col) = self.last.get();
        let (from, base) = if (start..=byte).contains(&last) {
            (last, col)
        } else {
            (start, 0)
        };
        let column = if byte - from < STRIDE {
            base + source[from..byte].chars().count()
        } else {
            let mut lines = self.checkpoints.borrow_mut();
            let counts = lines.entry(start).or_insert_with(|| vec![0]);
            let block = (byte - start) / STRIDE;
            let boundary = |n| source.floor_char_boundary(start + n * STRIDE);
            while counts.len() <= block {
                let n = counts.len();
                counts.push(counts[n - 1] + source[boundary(n - 1)..boundary(n)].chars().count());
            }
            counts[block] + source[boundary(block)..byte].chars().count()
        };
        self.last.set((byte, column));
        (line + 1, column + 1)
    }
}

pub(super) fn line_index(line_starts: &[usize], byte: usize) -> usize {
    match line_starts.binary_search(&byte) {
        Ok(i) => i,
        Err(0) => 0,
        Err(i) => i - 1,
    }
}

pub(crate) fn compute_line_col(line_starts: &[usize], text: &str, byte: usize) -> (usize, usize) {
    let idx = line_index(line_starts, byte);
    let line_start = line_starts[idx];
    let col = 1 + text[line_start..byte.min(text.len())].chars().count();
    (idx + 1, col)
}

pub(crate) fn compute_line_starts(source: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (i, b) in source.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

pub(super) fn compute_line_spans(source: &str, line_starts: &[usize]) -> Vec<(usize, usize)> {
    line_starts
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let e = line_starts
                .get(i + 1)
                .map(|&next| next - 1)
                .unwrap_or(source.len());
            (s, e)
        })
        .collect()
}

// split_whitespace().count(), vectorized where a line is ASCII
pub(crate) fn count_words(text: &str) -> usize {
    text.split_inclusive('\n')
        .map(|line| {
            if line.is_ascii() {
                count_ascii_words(line.as_bytes())
            } else {
                line.split_whitespace().count()
            }
        })
        .sum()
}

fn count_ascii_words(text: &[u8]) -> usize {
    let blank = |b: u8| (b == b' ') | (b.wrapping_sub(b'\t') < 5);
    let Some((&first, rest)) = text.split_first() else {
        return 0;
    };
    let mut words = usize::from(!blank(first));
    // a u8 counter holds one chunk
    for (before, at) in text.chunks(255).zip(rest.chunks(255)) {
        let openings = before.iter().zip(at);
        let openings = openings.map(|(&b, &a)| u8::from(blank(b) & !blank(a)));
        words += usize::from(openings.sum::<u8>());
    }
    words
}

pub(crate) fn span_contains(spans: &[(usize, usize)], byte: usize) -> bool {
    let idx = spans.partition_point(|&(s, _)| s <= byte);
    idx > 0 && byte < spans[idx - 1].1
}

pub fn first_byte_per_line(
    doc: &ProseDoc,
    bytes: impl Iterator<Item = usize>,
) -> BTreeMap<usize, usize> {
    let mut by_line: BTreeMap<usize, usize> = BTreeMap::new();
    for byte in bytes {
        let line = doc.line_col(byte).0;
        let entry = by_line.entry(line).or_insert(byte);
        if byte < *entry {
            *entry = byte;
        }
    }
    by_line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_counted_as_split_whitespace_counts_them() {
        let long = "ab c\t d ".repeat(200);
        for text in [
            "",
            " ",
            "a",
            " a ",
            "a\u{A0}b c\nd  e",
            "a\u{B}b\u{C}c\r\nd\u{1C}e",
            "\n\n",
            "x\u{2003}y\n z",
            &long,
            &long[1..],
        ] {
            assert_eq!(
                count_words(text),
                text.split_whitespace().count(),
                "{text:?}"
            );
        }
    }
}
