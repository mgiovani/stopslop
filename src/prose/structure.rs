use super::{Heading, ListBlock, ListItem};

// shortcut: Setext headings are skipped
fn heading_match(line: &str) -> Option<(usize, String)> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut ws = 0usize;
    while ws < 3 && i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
        ws += 1;
    }
    let mut level = 0usize;
    while level < 6 && i < bytes.len() && bytes[i] == b'#' {
        i += 1;
        level += 1;
    }
    if level == 0 || i >= bytes.len() || !(bytes[i] == b' ' || bytes[i] == b'\t') {
        return None;
    }
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    let rest = line[i..].trim_end();
    let trailing_stripped = rest.trim_end_matches('#').trim_end();
    Some((level, trailing_stripped.to_string()))
}

// indent counted on source: blanked code inflates it
fn list_item_marker(source: &str, masked: &str, max_indent: usize) -> Option<(usize, bool, usize)> {
    let sbytes = source.as_bytes();
    let bytes = masked.as_bytes();
    let mut i = 0usize;
    let mut ws = 0usize;
    while ws < max_indent && i < sbytes.len() && (sbytes[i] == b' ' || sbytes[i] == b'\t') {
        i += 1;
        ws += 1;
    }
    if i >= bytes.len() {
        return None;
    }
    if matches!(bytes[i], b'-' | b'*' | b'+') {
        let marker = i;
        return has_marker_tail(bytes, i + 1).map(|content| (marker, false, content));
    }
    let digit_start = i;
    let mut j = i;
    while j < bytes.len() && bytes[j].is_ascii_digit() && j - digit_start < 9 {
        j += 1;
    }
    if j > digit_start && j < bytes.len() && matches!(bytes[j], b'.' | b')') {
        return has_marker_tail(bytes, j + 1).map(|content| (digit_start, true, content));
    }
    None
}

fn has_marker_tail(bytes: &[u8], after: usize) -> Option<usize> {
    if after >= bytes.len() || !(bytes[after] == b' ' || bytes[after] == b'\t') {
        return None;
    }
    let mut k = after;
    while k < bytes.len() && (bytes[k] == b' ' || bytes[k] == b'\t') {
        k += 1;
    }
    (k < bytes.len() && bytes[k] != b' ' && bytes[k] != b'\t').then_some(k)
}

pub(super) fn scan_headings(
    masked: &str,
    line_spans: &[(usize, usize)],
    is_fenced_line: &[bool],
    is_fm_line: &[bool],
) -> Vec<Heading> {
    let mut out = Vec::new();
    for (i, &(ls, le)) in line_spans.iter().enumerate() {
        if is_fenced_line[i] || is_fm_line[i] {
            continue;
        }
        let line = &masked[ls..le];
        if let Some((level, text)) = heading_match(line) {
            let col = 1 + line[..line.len() - line.trim_start().len()].chars().count();
            out.push(Heading {
                level,
                line: i + 1,
                col,
                text,
                byte_start: ls,
                byte_end: le,
            });
        }
    }
    out
}

#[derive(PartialEq)]
enum LineKind {
    Boundary,
    Blank,
    Item(usize, bool, usize), // (local marker byte, ordered, content column)
    Other,
}

fn classify_line(
    source_line: &str,
    masked_line: &str,
    max_indent: usize,
    fenced: bool,
    frontmatter: bool,
) -> LineKind {
    if fenced || frontmatter {
        return LineKind::Boundary;
    }
    if masked_line.trim().is_empty() {
        return LineKind::Blank;
    }
    match list_item_marker(source_line, masked_line, max_indent) {
        Some((marker, ordered, content_col)) => LineKind::Item(marker, ordered, content_col),
        None => LineKind::Other,
    }
}

// a paragraph after blank clamps nesting (CommonMark)
pub(super) fn scan_list_blocks(
    source: &str,
    masked: &str,
    line_spans: &[(usize, usize)],
    is_fenced_line: &[bool],
    is_fm_line: &[bool],
) -> Vec<ListBlock> {
    let mut blocks = Vec::new();
    let mut current: Vec<ListItem> = Vec::new();
    let mut streak = 0usize; // consecutive non-blank, non-list "Other" lines
    let mut nest_limit = 3usize;
    let mut prev_blank = false;

    for (i, &(ls, le)) in line_spans.iter().enumerate() {
        let source_line = &source[ls..le];
        let masked_line = &masked[ls..le];
        let kind = classify_line(
            source_line,
            masked_line,
            nest_limit,
            is_fenced_line[i],
            is_fm_line[i],
        );
        match kind {
            LineKind::Boundary => {
                if !current.is_empty() {
                    blocks.push(ListBlock {
                        items: std::mem::take(&mut current),
                    });
                }
                streak = 0;
                nest_limit = 3;
                prev_blank = false;
            }
            LineKind::Blank => {
                streak = 0;
                prev_blank = true;
            }
            LineKind::Item(marker, ordered, content_col) => {
                current.push(ListItem {
                    line: i + 1,
                    marker_byte: ls + marker,
                    ordered,
                });
                streak = 0;
                nest_limit = content_col + 3;
                prev_blank = false;
            }
            LineKind::Other => {
                if prev_blank {
                    let indent = source_line
                        .bytes()
                        .take_while(|&b| b == b' ' || b == b'\t')
                        .count();
                    nest_limit = nest_limit.min(indent + 3);
                }
                streak += 1;
                if streak >= 2 && !current.is_empty() {
                    blocks.push(ListBlock {
                        items: std::mem::take(&mut current),
                    });
                }
                prev_blank = false;
            }
        }
    }
    if !current.is_empty() {
        blocks.push(ListBlock { items: current });
    }
    blocks
}
