use super::CodeSpan;
use regex::Regex;
use std::sync::LazyLock;

pub(super) fn detect_frontmatter(
    source: &str,
    line_spans: &[(usize, usize)],
) -> Option<(usize, usize)> {
    let &(s0, e0) = line_spans.first()?;
    if source[s0..e0].trim_end() != "---" {
        return None;
    }
    for &(s, e) in &line_spans[1..] {
        let line = source[s..e].trim_end();
        if line == "---" || line == "..." {
            return Some((0, e));
        }
    }
    None
}

fn fence_marker(line: &str) -> Option<(u8, usize)> {
    let trimmed = line.trim_start();
    let ch = *trimmed.as_bytes().first()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let run = trimmed.bytes().take_while(|&b| b == ch).count();
    (run >= 3).then_some((ch, run))
}

fn is_fence_close(line: &str, ch: u8, min_len: usize) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    let run = trimmed.bytes().take_while(|&b| b == ch).count();
    run == trimmed.len() && run >= min_len
}

pub(super) fn blank_fences(
    source: &str,
    line_spans: &[(usize, usize)],
    masked_bytes: &mut [u8],
) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < line_spans.len() {
        let (ls, le) = line_spans[i];
        if let Some((ch, len)) = fence_marker(&source[ls..le]) {
            let mut j = i + 1;
            let mut close_end = None;
            while j < line_spans.len() {
                let (js, je) = line_spans[j];
                if is_fence_close(&source[js..je], ch, len) {
                    close_end = Some(je);
                    break;
                }
                j += 1;
            }
            let end = close_end.unwrap_or(source.len());
            ranges.push((ls, end));
            i = if close_end.is_some() {
                j + 1
            } else {
                line_spans.len()
            };
        } else {
            i += 1;
        }
    }
    for &(s, e) in &ranges {
        for b in &mut masked_bytes[s..e] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    }
    ranges
}

fn is_indented_code_candidate(line: &str) -> bool {
    if line.starts_with('\t') {
        return true;
    }
    let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
    leading_spaces >= 4 && leading_spaces < line.len()
}

// shortcut: deep list continuations get blanked too
pub(super) fn blank_indented_code(
    source: &str,
    line_spans: &[(usize, usize)],
    is_fenced_line: &[bool],
    is_fm_line: &[bool],
    masked_bytes: &mut [u8],
) -> Vec<bool> {
    let mut is_indented = vec![false; line_spans.len()];
    let mut prev_blank_or_boundary = true; // start of document counts as a boundary
    let mut i = 0;
    while i < line_spans.len() {
        if is_fenced_line[i] || is_fm_line[i] {
            prev_blank_or_boundary = true;
            i += 1;
            continue;
        }
        let (ls, le) = line_spans[i];
        let line = &source[ls..le];
        if line.trim().is_empty() {
            prev_blank_or_boundary = true;
            i += 1;
            continue;
        }
        if prev_blank_or_boundary && is_indented_code_candidate(line) {
            let start = i;
            let mut last_code_line = i;
            let mut j = i;
            while j < line_spans.len() && !is_fenced_line[j] && !is_fm_line[j] {
                let (js, je) = line_spans[j];
                let jline = &source[js..je];
                if jline.trim().is_empty() {
                    j += 1;
                    continue;
                }
                if !is_indented_code_candidate(jline) {
                    break;
                }
                last_code_line = j;
                j += 1;
            }
            for line in is_indented.iter_mut().take(last_code_line + 1).skip(start) {
                *line = true;
            }
            i = last_code_line + 1;
            prev_blank_or_boundary = false;
            continue;
        }
        prev_blank_or_boundary = false;
        i += 1;
    }

    for (idx, &(ls, le)) in line_spans.iter().enumerate() {
        if is_indented[idx] {
            for b in &mut masked_bytes[ls..le] {
                if *b != b'\n' {
                    *b = b' ';
                }
            }
        }
    }
    is_indented
}

// a double-backtick span may hold single backticks
static INLINE_CODE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"``([^\n]+?)``|`([^`\n]+)`").unwrap());

// shortcut: multi-line inline spans are not supported
pub(super) fn blank_inline_code(
    line_spans: &[(usize, usize)],
    masked_bytes: &mut [u8],
) -> Vec<CodeSpan> {
    let mut spans = Vec::new();
    for &(ls, le) in line_spans {
        if !masked_bytes[ls..le].contains(&b'`') {
            continue;
        }
        // count tokens before blanking erases them
        let ranges: Vec<CodeSpan> = {
            let line_str = std::str::from_utf8(&masked_bytes[ls..le]).unwrap();
            INLINE_CODE_RE
                .find_iter(line_str)
                .map(|m| CodeSpan {
                    start: ls + m.start(),
                    end: ls + m.end(),
                    words: m
                        .as_str()
                        .trim_matches('`')
                        .split_whitespace()
                        .count()
                        .max(1),
                })
                .collect()
        };
        for span in ranges {
            for b in &mut masked_bytes[span.start..span.end] {
                if *b != b'\n' {
                    *b = b' ';
                }
            }
            spans.push(span);
        }
    }
    spans
}
