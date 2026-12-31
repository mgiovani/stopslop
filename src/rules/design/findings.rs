use crate::style::{ClassToken, Decl, Markup, StyleDoc};

pub(crate) fn declared_or_classed<'s>(
    style: &'s StyleDoc,
    is_declared: impl Fn(&Decl) -> bool + 's,
    is_classed: impl Fn(&ClassToken) -> bool + 's,
) -> impl Iterator<Item = (usize, String)> + 's {
    let declared = style.decls.iter().filter(move |d| is_declared(d));
    let classed = style.class_lists().flatten().filter(move |t| is_classed(t));
    declared
        .map(|d| (d.start, format!("{}: {}", d.property, d.value)))
        .chain(classed.map(|t| (t.start, t.text.to_string())))
}

const MIN_BODY_CHARS: usize = 60;

pub(crate) fn is_body_copy(markup: &Markup, index: usize) -> bool {
    let mut texts = markup.own_texts(index).filter(|t| !t.is_dynamic);
    markup.elements[index].is(&["p", "li"]) && texts.any(|t| t.rendered_chars() >= MIN_BODY_CHARS)
}
