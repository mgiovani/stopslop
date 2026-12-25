use regex::Regex;
use std::sync::LazyLock;

static REF_DEF_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*\[[^\]]+\]:\s*(\S+)").unwrap());

// empty runs are dropped
fn run(masked: &str, start: usize, stops: &[char]) -> Option<(usize, usize)> {
    let len = masked[start..].find(|c: char| c.is_whitespace() || stops.contains(&c));
    let end = len.map_or(masked.len(), |len| start + len);
    (end > start).then_some((start, end))
}

fn scheme_start(masked: &str, colon: usize) -> Option<usize> {
    let before = &masked[..colon];
    let scheme = ["http", "https"]
        .into_iter()
        .find(|s| before.ends_with(s))?;
    Some(colon - scheme.len())
}

// merged so url_span_at can binary search
pub(super) fn scan_url_spans(masked: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for (bracket, _) in masked.match_indices(']') {
        if masked[bracket..].starts_with("](") {
            spans.extend(run(masked, bracket + 2, &[')']));
        }
    }
    for (colon, _) in masked.match_indices(':') {
        let rest = colon + "://".len();
        if !masked[colon..].starts_with("://") {
            continue;
        }
        let Some(start) = scheme_start(masked, colon) else {
            continue;
        };
        spans.extend(run(masked, rest, &[')', '>', ']']).map(|(_, end)| (start, end)));
        // autolinks may hold brackets
        if masked[..start].ends_with('<') {
            let link = run(masked, rest, &['>']);
            let closed = link.filter(|&(_, end)| masked[end..].starts_with('>'));
            spans.extend(closed.map(|(_, end)| (start, end)));
        }
    }
    if masked.contains("]:") {
        for caps in REF_DEF_RE.captures_iter(masked) {
            let m = caps.get(1).unwrap();
            spans.push((m.start(), m.end()));
        }
    }
    spans.sort_unstable_by_key(|&(s, _)| s);
    merge_overlapping(spans)
}

// input must already be sorted by start
pub(crate) fn merge_overlapping(spans: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(spans.len());
    for (s, e) in spans {
        match out.last_mut() {
            Some((_, last_e)) if s <= *last_e => *last_e = (*last_e).max(e),
            _ => out.push((s, e)),
        }
    }
    out
}
