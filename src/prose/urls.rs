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
    // rescanning inside a run is quadratic
    let (mut link_end, mut url_end, mut autolink_end) = (0, 0, 0);
    for (bracket, _) in masked.match_indices(']') {
        if bracket < link_end || !masked[bracket..].starts_with("](") {
            continue;
        }
        if let Some((start, end)) = run(masked, bracket + 2, &[')']) {
            spans.push((start, end));
            link_end = end;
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
        if start >= url_end {
            if let Some((_, end)) = run(masked, rest, &[')', '>', ']']) {
                spans.push((start, end));
                url_end = end;
            }
        }
        // autolinks may hold brackets
        if start >= autolink_end && masked[..start].ends_with('<') {
            if let Some((_, end)) = run(masked, rest, &['>']) {
                autolink_end = end;
                let closed = masked[end..].starts_with('>');
                spans.extend(closed.then_some((start, end)));
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_url_form_gets_its_span() {
        for (src, url) in [
            ("<http://a.test/x[1]y> z", "http://a.test/x[1]y"),
            ("<http://a.test/x]y z", "http://a.test/x"),
            ("(see https://a.test/x) z", "https://a.test/x"),
            ("[t](./rel.md) z", "./rel.md"),
            ("[r]: ./rel.md\n", "./rel.md"),
            (
                "[t](http://a.test/<http://b.test>) z",
                "http://a.test/<http://b.test>",
            ),
        ] {
            let spans = scan_url_spans(src);
            let found: Vec<_> = spans.iter().map(|&(s, e)| &src[s..e]).collect();
            assert_eq!(found, [url], "{src:?}");
        }
        assert!(scan_url_spans("ftp://a.test http:// z ]()").is_empty());
    }
}
