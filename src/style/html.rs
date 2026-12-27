use super::classes::{class_tokens, has_template_syntax, unquote};
use super::css::{scan, Sheet, INLINE};
use super::markup::{Attr, Element, Markup, Text};
use crate::prose::ProseDoc;

pub(super) fn html_markup<'a>(
    doc: &ProseDoc<'a>,
    source: &'a str,
    sheet: &mut Sheet<'a>,
) -> Markup<'a> {
    let mut elements: Vec<Element> = doc
        .style
        .tags
        .iter()
        .map(|t| Element {
            tag: &source[t.name.clone()],
            start: t.start,
            end: t.end,
            open_end: t.open_end,
            is_inline: true,
            ..Element::default()
        })
        .collect();
    // the parser gave up on their tags
    let mut orphans = Vec::new();
    for &(start, end) in &doc.style.attrs {
        let owner = doc.style.tags.partition_point(|t| t.start <= start);
        match owner.checked_sub(1) {
            Some(i) if start < doc.style.tags[i].open_end => {
                read_attribute(source, start, end, sheet, &mut elements[i]);
            }
            _ => {
                let mut orphan = Element {
                    start,
                    end,
                    ..Element::default()
                };
                read_attribute(source, start, end, sheet, &mut orphan);
                orphans.push(orphan);
            }
        }
    }
    if !orphans.is_empty() {
        elements.append(&mut orphans);
        elements.sort_by_key(|e| e.start);
    }
    let texts = doc.style.texts.iter().map(|&(start, end)| {
        let text = source[start..end].trim_start();
        Text {
            text: text.trim_end(),
            start: end - text.len(),
            is_dynamic: false,
            owner: None,
        }
    });
    Markup::link(elements, texts.filter(|t| !t.text.is_empty()).collect())
}

fn read_attribute<'a>(
    source: &'a str,
    start: usize,
    end: usize,
    sheet: &mut Sheet<'a>,
    element: &mut Element<'a>,
) {
    let text = &source[start..end];
    let (name, raw) = text.split_once('=').unwrap_or((text, ""));
    let name = name.trim();
    let raw = raw.trim_start();
    let is_quoted = raw.starts_with(['"', '\'']);
    let value = if is_quoted { unquote(raw) } else { raw };
    let value_start = end - raw.len() + usize::from(is_quoted);
    if name.eq_ignore_ascii_case("class") {
        element
            .classes
            .extend(class_tokens(value, value_start, value_start));
    } else if name.eq_ignore_ascii_case("style") && !has_template_syntax(value) {
        scan(
            source,
            value_start..value_start + value.len(),
            INLINE,
            start,
            sheet,
        );
    }
    element.attrs.push(Attr { name, value, start });
}
