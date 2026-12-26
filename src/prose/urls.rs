use regex::Regex;
use std::sync::LazyLock;

static AUTOLINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<(https?://[^>\s]+)>").unwrap());
static LINK_TARGET_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\]\(([^)\s]+)").unwrap());
static REF_DEF_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*\[[^\]]+\]:\s*(\S+)").unwrap());
static BARE_URL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://[^\s)>\]]+").unwrap());

// merged so url_span_at can binary search
pub(super) fn scan_url_spans(masked: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let defines_links = masked.contains("]:");
    let link_regexes = [&AUTOLINK_RE, &LINK_TARGET_RE].into_iter();
    for re in link_regexes.chain(defines_links.then_some(&REF_DEF_RE)) {
        for caps in re.captures_iter(masked) {
            let m = caps.get(1).unwrap();
            spans.push((m.start(), m.end()));
        }
    }
    for m in BARE_URL_RE.find_iter(masked) {
        spans.push((m.start(), m.end()));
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
