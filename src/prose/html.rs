use super::lines::{compute_line_col, line_index};
use super::tags::{
    attribute_parts, has_tag, heading_level, tag_name, FOOTER_TAGS, INLINE_TAGS,
    NON_PARAGRAPH_TAGS, SKIP_TAGS,
};
use super::{CodeSpan, Heading};
use std::ops::Range;
use tree_sitter::Node;

#[derive(Debug, Clone)]
pub struct HtmlTag {
    pub name: Range<usize>,
    pub start: usize,
    pub end: usize,
    pub open_end: usize,
}

// what the style layer reads, hidden subtrees included
#[derive(Debug, Default)]
pub struct StyleSpans {
    pub tags: Vec<HtmlTag>,
    pub texts: Vec<(usize, usize)>,
    pub stylesheets: Vec<(usize, usize)>,
    // valueless, or in a hidden subtree
    pub extra_attrs: Vec<(usize, usize)>,
}

#[derive(Default)]
pub(super) struct HtmlScan {
    pub(super) style: StyleSpans,
    pub(super) headings: Vec<(usize, usize, usize)>, // (level, element start, element end)
    pub(super) url_spans: Vec<(usize, usize)>,
    pub(super) blocks: Vec<(usize, usize, bool)>, // (start, end, may be a paragraph), pre-order
    pub(super) attrs: Vec<(usize, usize)>,        // whole `name="value"` spans
    pub(super) code_spans: Vec<CodeSpan>,
    pub(super) entities: Vec<(usize, char)>,
    pub(super) bold_spans: Vec<usize>,
    pub(super) footers: Vec<(usize, usize)>,
    pub(super) hidden_directives: Vec<(usize, usize)>,
}

impl HtmlTag {
    // the start tag fills in the rest
    fn of(element: Node) -> Self {
        let start = element.start_byte();
        HtmlTag {
            name: start..start,
            start,
            end: element.end_byte(),
            open_end: start,
        }
    }
}

impl HtmlScan {
    fn close_open_tag(&mut self, open: Node) {
        let Some(tag) = self
            .style
            .tags
            .last_mut()
            .filter(|t| t.start == open.start_byte())
        else {
            return;
        };
        tag.open_end = open.end_byte();
        if let Some(name) = open.named_child(0).filter(|n| n.kind() == "tag_name") {
            tag.name = name.byte_range();
        }
    }
}

// no ndash: SLOP018 needs its digit neighbors
pub(crate) fn decode_entity(entity: &str) -> Option<char> {
    let body = entity.strip_prefix('&')?.trim_end_matches(';');
    if let Some(num) = body.strip_prefix('#') {
        let (digits, radix) = match num.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16),
            None => (num, 10),
        };
        return u32::from_str_radix(digits, radix)
            .ok()
            .and_then(char::from_u32)
            .filter(|c| {
                matches!(
                    c,
                    '\u{B7}' | '\u{2022}' | '\u{2192}' | '\u{2014}' | '\u{2018}'..='\u{201D}'
                )
            });
    }
    Some(match body {
        "mdash" => '\u{2014}',
        "middot" => '\u{B7}',
        "bull" => '\u{2022}',
        "rarr" => '\u{2192}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201C}',
        "rdquo" => '\u{201D}',
        _ => return None,
    })
}

pub(super) fn code_words(element: Node, src: &str) -> usize {
    let mut cursor = element.walk();
    let kids: Vec<Node> = element.children(&mut cursor).collect();
    match (kids.first(), kids.last()) {
        (Some(open), Some(close)) if kids.len() >= 2 && close.kind() == "end_tag" => src
            [open.end_byte()..close.start_byte()]
            .split_whitespace()
            .count(),
        _ => 0,
    }
}

pub(super) fn html_paragraphs(
    blocks: &[(usize, usize, bool)],
    masked: &str,
) -> Vec<(usize, usize)> {
    // tree-sitter-html leaves an unclosed <p> open
    blocks
        .iter()
        .enumerate()
        .filter(|&(_, &(_, _, is_para))| is_para)
        .filter_map(|(i, &(start, end, _))| match blocks.get(i + 1) {
            Some(&(child, _, _)) if child < end => {
                (!masked[start..child].trim().is_empty()).then_some((start, child))
            }
            _ => Some((start, end)),
        })
        .collect()
}

// text under ERROR is re-lexed markup; skip
pub(super) fn restore_html(root: Node, prepared: &str, masked: &mut [u8], scan: &mut HtmlScan) {
    let src = prepared.as_bytes();
    let mut cursor = root.walk();
    let mut hidden_until = 0;
    crate::context::walk_tree(&mut cursor, &mut |node| match node.kind() {
        "start_tag" | "self_closing_tag" => {
            scan.close_open_tag(node);
            true
        }
        "raw_text" if node.parent().is_some_and(|p| p.kind() == "style_element") => {
            scan.style
                .stylesheets
                .push((node.start_byte(), node.end_byte()));
            false
        }
        "attribute" if node.start_byte() < hidden_until => {
            if attribute_parts(node, prepared)
                .is_some_and(|(name, _)| has_tag(&["class", "style"], name))
            {
                scan.style
                    .extra_attrs
                    .push((node.start_byte(), node.end_byte()));
            }
            false
        }
        "comment" if node.start_byte() < hidden_until => {
            let body = crate::suppress::comment_body(&prepared[node.byte_range()]);
            if body.starts_with("ai-slop-ignore") {
                scan.hidden_directives
                    .push((node.start_byte(), node.end_byte()));
            }
            true
        }
        "element" | "script_element" | "style_element" if node.start_byte() < hidden_until => {
            scan.style.tags.push(HtmlTag::of(node));
            true
        }
        _ if node.start_byte() < hidden_until => true,
        "element" | "script_element" | "style_element" => {
            scan.style.tags.push(HtmlTag::of(node));
            let tag = tag_name(node, prepared);
            if let Some(level) = heading_level(tag) {
                scan.headings
                    .push((level, node.start_byte(), node.end_byte()));
            }
            if !has_tag(INLINE_TAGS, tag) {
                scan.blocks.push((
                    node.start_byte(),
                    node.end_byte(),
                    !has_tag(NON_PARAGRAPH_TAGS, tag),
                ));
            }
            if tag.eq_ignore_ascii_case("strong") || tag.eq_ignore_ascii_case("b") {
                scan.bold_spans.push(node.start_byte());
            }
            if has_tag(FOOTER_TAGS, tag) {
                scan.footers.push((node.start_byte(), node.end_byte()));
            }
            if tag.eq_ignore_ascii_case("code") {
                scan.code_spans.push(CodeSpan {
                    start: node.start_byte(),
                    end: node.end_byte(),
                    words: code_words(node, prepared),
                });
            }
            if has_tag(SKIP_TAGS, tag) {
                hidden_until = node.end_byte();
            }
            true
        }
        "entity" => {
            if let Some(ch) = decode_entity(&prepared[node.byte_range()]) {
                scan.entities.push((node.start_byte(), ch));
            }
            true
        }
        "text" => {
            if !node.parent().is_some_and(|p| p.is_error()) {
                let r = node.byte_range();
                scan.style.texts.push((r.start, r.end));
                masked[r.clone()].copy_from_slice(&src[r]);
            }
            true
        }
        "comment" => {
            let r = node.byte_range();
            masked[r.clone()].copy_from_slice(&src[r]);
            true
        }
        "attribute" => {
            if let Some((name, (s, e))) = attribute_parts(node, prepared) {
                if name.eq_ignore_ascii_case("href") || name.eq_ignore_ascii_case("src") {
                    masked[s..e].copy_from_slice(&src[s..e]);
                    scan.url_spans.push((s, e));
                }
                scan.attrs.push((node.start_byte(), node.end_byte()));
            } else {
                scan.style
                    .extra_attrs
                    .push((node.start_byte(), node.end_byte()));
            }
            true
        }
        _ => true,
    });
}

// overlaps dropped: in_heading needs sorted disjoint spans
pub(super) fn html_headings(
    raw: &[(usize, usize, usize)],
    masked: &str,
    source: &str,
    line_starts: &[usize],
    line_spans: &[(usize, usize)],
) -> Vec<Heading> {
    let mut out: Vec<Heading> = Vec::new();
    for &(level, start, end) in raw {
        let byte_start = line_spans[line_index(line_starts, start)].0;
        let last = end.saturating_sub(1).max(start);
        let byte_end = line_spans[line_index(line_starts, last)].1;
        if out.last().is_some_and(|h| byte_start <= h.byte_end) {
            continue;
        }
        let (line, col) = compute_line_col(line_starts, source, start);
        let text = masked[start..end]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        out.push(Heading {
            level,
            line,
            col,
            text,
            byte_start,
            byte_end,
        });
    }
    out
}
