use super::ClassToken;
use crate::prose::heading_level;

#[derive(Debug, Clone, Copy)]
pub struct Attr<'a> {
    pub name: &'a str,
    // unquoted; a JSX expression keeps its braces
    pub value: &'a str,
    pub start: usize,
}

#[derive(Debug, Default)]
pub struct Element<'a> {
    // empty for a fragment
    pub tag: &'a str,
    pub start: usize,
    pub end: usize,
    pub parent: Option<usize>,
    // written right before it, not inside `{}`
    pub previous: Option<usize>,
    pub open_end: usize,
    pub(super) is_inline: bool,
    pub has_spread: bool,
    pub classes: Vec<ClassToken<'a>>,
    pub attrs: Vec<Attr<'a>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Text<'a> {
    pub text: &'a str,
    pub start: usize,
    // a JSX expression, unknown until it runs
    pub is_dynamic: bool,
    pub owner: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Markup<'a> {
    // document order: a parent precedes its children
    pub elements: Vec<Element<'a>>,
    pub texts: Vec<Text<'a>>,
}

// Vue, Alpine and Angular bind attributes
fn bound_name(name: &str) -> &str {
    if let Some(inner) = name.strip_prefix('[').and_then(|n| n.strip_suffix(']')) {
        return inner.strip_prefix("attr.").unwrap_or(inner);
    }
    let prefixes = [":", "v-bind:", "x-bind:"];
    let bound = prefixes.iter().find_map(|p| name.strip_prefix(p));
    bound.unwrap_or(name)
}

impl Text<'_> {
    // source indentation renders as one space
    pub fn rendered_chars(&self) -> usize {
        let words = self.text.split_whitespace();
        words
            .map(|w| w.chars().count() + 1)
            .sum::<usize>()
            .saturating_sub(1)
    }
}

impl<'a> Element<'a> {
    pub fn attr(&self, name: &str) -> Option<&Attr<'a>> {
        self.attrs
            .iter()
            .find(|a| bound_name(a.name).eq_ignore_ascii_case(name))
    }

    pub fn is(&self, tags: &[&str]) -> bool {
        tags.iter().any(|t| t.eq_ignore_ascii_case(self.tag))
    }

    // `motion.h2` is an h2
    pub fn heading_level(&self) -> Option<usize> {
        heading_level(self.tag.rsplit('.').next()?)
    }

    // `hover:` and `md:` do not apply
    pub fn resting(&self) -> impl Iterator<Item = &ClassToken<'a>> {
        self.classes.iter().filter(|t| t.variant.is_empty())
    }

    pub fn has(&self, utility: &str) -> bool {
        self.resting().any(|t| t.utility == utility)
    }
}

impl<'a> Markup<'a> {
    // both inputs sorted by start
    pub(super) fn link(mut elements: Vec<Element<'a>>, mut texts: Vec<Text<'a>>) -> Self {
        let mut open: Vec<usize> = Vec::new();
        // one slot per open element, plus the root's
        let mut latest: Vec<Option<usize>> = vec![None];
        let mut pending = texts.iter_mut().peekable();
        for i in 0..elements.len() {
            let start = elements[i].start;
            while let Some(text) = pending.next_if(|t| t.start < start) {
                close(&mut open, &mut latest, &elements, text.start);
                text.owner = open.last().copied();
            }
            close(&mut open, &mut latest, &elements, start);
            // markup in a prop renders elsewhere
            let is_child = |p: &usize| start >= elements[*p].open_end;
            elements[i].parent = open.last().copied().filter(is_child);
            let is_inline = elements[i].is_inline;
            let slot = latest.last_mut().expect("the root's slot stays");
            let before = std::mem::replace(slot, is_inline.then_some(i));
            elements[i].previous = before.filter(|_| is_inline);
            open.push(i);
            latest.push(None);
        }
        for text in pending {
            close(&mut open, &mut latest, &elements, text.start);
            text.owner = open.last().copied();
        }
        Markup { elements, texts }
    }

    pub fn ancestors(&self, index: usize) -> impl Iterator<Item = &Element<'a>> {
        let parent = |i: &usize| self.elements[*i].parent;
        std::iter::successors(parent(&index), parent).map(|i| &self.elements[i])
    }

    pub fn descendants(&self, index: usize) -> &[Element<'a>] {
        let end = self.elements[index].end;
        let inside = &self.elements[index + 1..];
        &inside[..inside.partition_point(|e| e.start < end)]
    }

    pub fn children(&self, index: usize) -> impl Iterator<Item = &Element<'a>> {
        self.descendants(index)
            .iter()
            .filter(move |e| e.parent == Some(index))
    }

    pub fn texts_within(&self, index: usize) -> &[Text<'a>] {
        let Element { start, end, .. } = self.elements[index];
        let from = self.texts.partition_point(|t| t.start < start);
        let inside = &self.texts[from..];
        &inside[..inside.partition_point(|t| t.start < end)]
    }

    pub fn own_texts(&self, index: usize) -> impl Iterator<Item = &Text<'a>> {
        self.texts_within(index)
            .iter()
            .filter(move |t| t.owner == Some(index))
    }
}

fn close(
    open: &mut Vec<usize>,
    latest: &mut Vec<Option<usize>>,
    elements: &[Element],
    position: usize,
) {
    while open.pop_if(|i| elements[*i].end <= position).is_some() {
        latest.pop();
    }
}

#[cfg(test)]
mod tests {
    use crate::lang::Lang;
    use crate::testing::with_context;

    type Row = (String, Option<usize>, Option<usize>);

    fn rows(lang: Lang, src: &str) -> Vec<Row> {
        with_context(lang, src, |ctx| {
            let markup = &ctx.style.unwrap().markup;
            markup
                .elements
                .iter()
                .map(|e| (e.tag.to_string(), e.parent, e.previous))
                .collect()
        })
    }

    fn row(tag: &str, parent: Option<usize>, previous: Option<usize>) -> Row {
        (tag.to_string(), parent, previous)
    }

    #[test]
    fn links_parents_and_siblings_in_both_languages() {
        let html = "<div><p>a</p><img src=x><svg><g></g></svg></div><b>c</b>\n";
        assert_eq!(
            rows(Lang::Html, html),
            [
                row("div", None, None),
                row("p", Some(0), None),
                row("img", Some(0), Some(1)),
                row("svg", Some(0), Some(2)),
                row("g", Some(3), None),
                row("b", None, Some(0)),
            ]
        );
        let tsx = "const a = <><Card.Body {...p}>{x.map(() => <i />)}<b /></Card.Body></>;\n";
        assert_eq!(
            rows(Lang::Tsx, tsx),
            [
                row("", None, None),
                row("Card.Body", Some(0), None),
                row("i", Some(1), None),
                row("b", Some(1), None),
            ]
        );
    }

    #[test]
    fn only_neighbors_in_the_same_markup_are_siblings() {
        let previous = |src: &str| -> Vec<Option<usize>> {
            rows(Lang::Tsx, src).into_iter().map(|r| r.2).collect()
        };
        let two_components = "const a = <i />;\nconst b = <b />;\n";
        assert_eq!(previous(two_components), [None, None]);
        let branches = "const a = <p>{x ? <i>1</i> : <b />}<u /><s /></p>;\n";
        assert_eq!(previous(branches), [None, None, None, None, Some(3)]);
        let props = "const a = <p l={<i />} r={<b />}><u /></p>;\n";
        assert_eq!(previous(props), [None, None, None, None]);
        assert_eq!(rows(Lang::Tsx, props)[1].1, None);
    }

    #[test]
    fn text_flush_after_a_closed_child_belongs_to_the_parent() {
        with_context(Lang::Html, "<p><b>a</b>tail<i>c</i></p>\n", |ctx| {
            let markup = &ctx.style.unwrap().markup;
            let owners: Vec<_> = markup.texts.iter().map(|t| t.owner).collect();
            assert_eq!(owners, [Some(1), Some(0), Some(2)]);
            assert_eq!(markup.texts_within(1).len(), 1);
        });
    }

    #[test]
    fn a_leading_comment_does_not_hide_a_jsx_expression() {
        let src = "const a = <a href={/* c */ \"#\"}>{/* c */ n}{/* c */}</a>;\n";
        with_context(Lang::Tsx, src, |ctx| {
            let markup = &ctx.style.unwrap().markup;
            assert_eq!(markup.elements[0].attrs[0].value, "#");
            let texts: Vec<_> = markup
                .texts
                .iter()
                .map(|t| (t.text, t.is_dynamic))
                .collect();
            assert_eq!(texts, [("{/* c */ n}", true)]);
        });
    }

    #[test]
    fn jsx_reads_class_template_strings_and_entity_text() {
        let src =
            "const a = <p class={`p-4 ${on ? \"m-2\" : \"\"} bg-${hue}-500 flex`}>&copy;</p>;\n";
        with_context(Lang::Tsx, src, |ctx| {
            let markup = &ctx.style.unwrap().markup;
            let classes: Vec<_> = markup.elements[0].classes.iter().map(|t| t.text).collect();
            assert_eq!(classes, ["p-4", "flex", "m-2"]);
            for token in &markup.elements[0].classes {
                assert!(src[token.start..].starts_with(token.text), "{}", token.text);
            }
            assert_eq!(markup.texts[0].text, "&copy;");
        });
    }

    #[test]
    fn texts_know_their_innermost_element_and_whether_they_are_code() {
        let src = "const a = <p>one {two} <b>three</b>{/* note */}{\"four\"}</p>;\n";
        with_context(Lang::Tsx, src, |ctx| {
            let markup = &ctx.style.unwrap().markup;
            let texts: Vec<_> = markup
                .texts
                .iter()
                .map(|t| (t.text, t.is_dynamic, t.owner))
                .collect();
            assert_eq!(
                texts,
                [
                    ("one", false, Some(0)),
                    ("{two}", true, Some(0)),
                    ("three", false, Some(1)),
                    ("four", false, Some(0)),
                ]
            );
            assert_eq!(markup.own_texts(0).count(), 3);
            assert_eq!(markup.texts_within(1).len(), 1);
        });
    }

    #[test]
    fn template_bindings_count_as_the_attribute_they_set() {
        for name in [
            ":alt",
            "v-bind:alt",
            "x-bind:alt",
            "[alt]",
            "[attr.alt]",
            "ALT",
        ] {
            assert!(
                super::bound_name(name).eq_ignore_ascii_case("alt"),
                "{name}"
            );
        }
        for name in ["data-alt", "alt:x", "[alt", "@alt"] {
            assert!(
                !super::bound_name(name).eq_ignore_ascii_case("alt"),
                "{name}"
            );
        }
    }

    #[test]
    fn attributes_belong_to_the_tag_that_wrote_them() {
        let html = "<a href='#' disabled><b title=t>x</b></a>\n";
        with_context(Lang::Html, html, |ctx| {
            let markup = &ctx.style.unwrap().markup;
            let [a, b] = &markup.elements[..] else {
                panic!("two elements")
            };
            assert_eq!(a.attr("HREF").unwrap().value, "#");
            assert_eq!(a.attr("disabled").unwrap().value, "");
            assert_eq!(b.attr("title").unwrap().value, "t");
            assert!(b.attr("href").is_none());
        });
        let tsx = "const a = <a href=\"#\" onClick={go} hidden {...rest} />;\n";
        with_context(Lang::Tsx, tsx, |ctx| {
            let a = &ctx.style.unwrap().markup.elements[0];
            assert_eq!(a.attr("href").unwrap().value, "#");
            assert_eq!(a.attr("onClick").unwrap().value, "{go}");
            assert_eq!(a.attr("hidden").unwrap().value, "");
            assert!(a.has_spread);
        });
    }
}
