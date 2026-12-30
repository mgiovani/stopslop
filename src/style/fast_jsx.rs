use super::classes::{class_tokens, unquote};
use super::jsx::{jsx_text, style_decl};
use super::markup::{Attr, Element, Markup, Text};
use super::Decl;
use crate::context::{is_doc_comment, TextNode};
use crate::lang::Lang;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{walk, Visit};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
use std::ops::Range;
use std::thread;

// the parser recurses: `[` costs 1.4 KB
const STACK_PER_BYTE: usize = 4 << 10;
const BASE_STACK: usize = 1 << 20;
// keeps the reserved stack under 2 GB
const MAX_BYTES: usize = 512 << 10;

#[derive(Default)]
pub(super) struct JsxFile<'a> {
    pub markup: Markup<'a>,
    pub decls: Vec<Decl<'a>>,
    pub comments: Vec<TextNode<'a>>,
}

// None hands the file to tree-sitter
pub(super) fn read<'a>(
    source: &'a str,
    parsed: &str,
    line_starts: &[usize],
) -> Option<JsxFile<'a>> {
    if parsed.len() > MAX_BYTES {
        return None;
    }
    let stack = BASE_STACK + parsed.len() * STACK_PER_BYTE;
    thread::scope(|scope| {
        let builder = thread::Builder::new().stack_size(stack);
        let reader = builder.spawn_scoped(scope, || read_here(source, parsed, line_starts));
        reader.ok()?.join().ok()?
    })
}

fn read_here<'a>(source: &'a str, parsed: &str, line_starts: &[usize]) -> Option<JsxFile<'a>> {
    let allocator = Allocator::default();
    let result = Parser::new(&allocator, parsed, SourceType::tsx()).parse();
    if result.panicked || !result.errors.is_empty() {
        return None;
    }
    let mut reader = Reader {
        source,
        elements: Vec::new(),
        texts: Vec::new(),
        decls: Vec::new(),
        strings: Vec::new(),
        class_depth: 0,
    };
    reader.visit_program(&result.program);
    let comments = result.program.comments.iter();
    Some(JsxFile {
        comments: comments
            .map(|c| comment_node(source, line_starts, bytes(c.span)))
            .collect(),
        markup: Markup::link(reader.elements, reader.texts),
        decls: reader.decls,
    })
}

fn bytes(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

fn comment_node<'a>(source: &'a str, line_starts: &[usize], span: Range<usize>) -> TextNode<'a> {
    let line = line_starts.partition_point(|&start| start <= span.start);
    let text = &source[span.clone()];
    TextNode {
        text,
        start_byte: span.start,
        end_byte: span.end,
        line,
        col: span.start - line_starts[line - 1] + 1,
        is_doc: is_doc_comment(Lang::Tsx, text),
    }
}

struct Reader<'s> {
    source: &'s str,
    elements: Vec<Element<'s>>,
    texts: Vec<Text<'s>>,
    decls: Vec<Decl<'s>>,
    // literals inside the class attribute being read
    strings: Vec<Range<usize>>,
    class_depth: usize,
}

impl<'s> Reader<'s> {
    fn slice(&self, span: Span) -> &'s str {
        &self.source[bytes(span)]
    }

    fn open(&mut self, span: Span, open_tag: Span, tag: &'s str) -> usize {
        self.elements.push(Element {
            tag,
            start: span.start as usize,
            end: span.end as usize,
            open_end: open_tag.end as usize,
            ..Element::default()
        });
        self.elements.len() - 1
    }

    fn read_attribute(&mut self, element: usize, attr: &JSXAttribute) {
        let name = self.slice(attr.name.span());
        match name {
            "className" | "class" => self.read_classes(element, attr),
            "style" => {
                self.read_style(attr);
                walk::walk_jsx_attribute(self, attr);
            }
            _ => walk::walk_jsx_attribute(self, attr),
        }
        let value = match &attr.value {
            None => "",
            Some(JSXAttributeValue::StringLiteral(s)) => unquote(self.slice(s.span)),
            // `href={"#"}` is `href="#"`
            Some(JSXAttributeValue::ExpressionContainer(c)) => match &c.expression {
                JSXExpression::StringLiteral(s) => unquote(self.slice(s.span)),
                _ => self.slice(c.span),
            },
            Some(other) => self.slice(other.span()),
        };
        self.elements[element].attrs.push(Attr {
            name,
            value,
            start: attr.span.start as usize,
        });
    }

    fn read_classes(&mut self, element: usize, attr: &JSXAttribute) {
        let first = self.strings.len();
        self.class_depth += 1;
        walk::walk_jsx_attribute(self, attr);
        self.class_depth -= 1;
        self.strings[first..].sort_unstable_by_key(|s| s.start);
        let source = self.source;
        let literals = self.strings[first..].iter().cloned();
        let tokens =
            literals.flat_map(|s| class_tokens(unquote(&source[s.clone()]), s.start + 1, s.start));
        self.elements[element].classes.extend(tokens);
        if self.class_depth == 0 {
            self.strings.clear();
        }
    }

    fn read_style(&mut self, attr: &JSXAttribute) {
        let Some(JSXAttributeValue::ExpressionContainer(container)) = &attr.value else {
            return;
        };
        let JSXExpression::ObjectExpression(object) = &container.expression else {
            return;
        };
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(pair) = property else {
                continue;
            };
            let value = bytes(pair.value.span());
            let value = match &pair.value {
                Expression::NumericLiteral(_) => value,
                Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => {
                    value.start + 1..value.end - 1
                }
                _ => continue,
            };
            let starts = (pair.span.start as usize, object.span.start as usize);
            let key = self.slice(pair.key.span());
            self.decls
                .extend(style_decl(self.source, key, value, starts));
        }
    }

    fn read_children(&mut self, children: &[JSXChild]) {
        for child in children {
            match child {
                JSXChild::Element(_) | JSXChild::Fragment(_) => {
                    let index = self.elements.len();
                    self.visit_jsx_child(child);
                    self.elements[index].is_inline = true;
                    continue;
                }
                JSXChild::Text(text) => self.read_text(bytes(text.span)),
                JSXChild::Spread(spread) => self.push_text(spread.span, true),
                JSXChild::ExpressionContainer(container) => match &container.expression {
                    JSXExpression::EmptyExpression(_) => {}
                    JSXExpression::StringLiteral(s) => {
                        let text = unquote(self.slice(s.span)).trim();
                        let start = container.span.start as usize;
                        self.texts.extend(jsx_text(text, start, false));
                    }
                    _ => self.push_text(container.span, true),
                },
            }
            self.visit_jsx_child(child);
        }
    }

    fn push_text(&mut self, span: Span, is_dynamic: bool) {
        let text = jsx_text(self.slice(span), span.start as usize, is_dynamic);
        self.texts.extend(text);
    }

    // tree-sitter splits text at each `&nbsp;`
    fn read_text(&mut self, span: Range<usize>) {
        let raw = &self.source[span.clone()];
        let mut from = 0;
        for (at, _) in raw.match_indices('&') {
            let Some(end) = entity_end(raw, at) else {
                continue;
            };
            for piece in [from..at, at..end] {
                let start = span.start + piece.start;
                self.texts.extend(jsx_text(&raw[piece], start, false));
            }
            from = end;
        }
        let rest = jsx_text(&raw[from..], span.start + from, false);
        self.texts.extend(rest);
    }
}

fn entity_end(raw: &str, at: usize) -> Option<usize> {
    let name = &raw[at + 1..];
    let len = name.find(|c: char| !c.is_ascii_alphanumeric() && c != '#')?;
    (len > 0 && name[len..].starts_with(';')).then_some(at + 1 + len + 1)
}

impl<'a> Visit<'a> for Reader<'_> {
    fn visit_jsx_element(&mut self, it: &JSXElement<'a>) {
        let open_tag = &it.opening_element;
        let tag = self.slice(open_tag.name.span());
        let element = self.open(it.span, open_tag.span, tag);
        for item in &open_tag.attributes {
            match item {
                JSXAttributeItem::Attribute(attr) => self.read_attribute(element, attr),
                JSXAttributeItem::SpreadAttribute(spread) => {
                    self.elements[element].has_spread = true;
                    walk::walk_jsx_spread_attribute(self, spread);
                }
            }
        }
        self.read_children(&it.children);
    }

    fn visit_jsx_fragment(&mut self, it: &JSXFragment<'a>) {
        self.open(it.span, it.opening_fragment.span, "");
        self.read_children(&it.children);
    }

    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        if self.class_depth > 0 {
            self.strings.push(bytes(it.span));
        }
    }

    fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
        if self.class_depth > 0 {
            self.strings.push(bytes(it.span));
        }
        walk::walk_template_literal(self, it);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::extract;
    use crate::lang::ts_language;
    use crate::style::StyleDoc;

    fn both_readers(src: &str) -> Option<[String; 2]> {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&ts_language(Lang::Tsx)).unwrap();
        let tree = parser.parse(src, None).unwrap();
        let (comments, strings, index) = extract(&tree, src, Lang::Tsx);
        let slow = StyleDoc::from_jsx(&index, src, &strings);
        let (fast, fast_comments) = StyleDoc::read_jsx(src, src)?;
        let show = |doc: &StyleDoc, comments: &[TextNode]| {
            format!("{:#?}\n{:#?}\n{comments:#?}", doc.markup, doc.decls)
        };
        Some([show(&fast, &fast_comments), show(&slow, &comments)])
    }

    #[test]
    fn both_readers_agree_on_every_jsx_shape() {
        let shapes = [
            r##"<a href={/* c */ "#"} disabled xlink:href="#i" {...rest}>Go</a>"##,
            r#"<motion.h2 className={cn("p-4", on ? "a b" : `c ${"d"} e`)} />"#,
            r#"<p className={pick(<b className="inner" />, "outer")}>x</p>"#,
            r#"<><Trans<"a"> icon={<Star class="w-4" />} /> &nbsp;a &amp; b{" x "}</>"#,
            r#"<p style={{ color: "Red", 'fontSize': 12, margin: `1px`, top: `${y}px`, width, ...s }}>é {n} {/* c */} {/* c */ n}</p>"#,
            r#"<ul style={css}>{items.map((i) => <li key={i}>{i}</li>)}{...more}</ul>"#,
        ];
        for shape in shapes {
            let src = format!("/** Doc. */\nconst é = 1; // note\r\nexport const x = {shape};\n");
            let [fast, slow] = both_readers(&src).expect(shape);
            assert_eq!(fast, slow, "{shape}");
        }
    }

    #[test]
    fn both_readers_agree_on_every_fixture() {
        let mut dirs = vec![std::path::PathBuf::from("tests/fixtures")];
        let mut compared = 0;
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if Lang::from_path(&path) == Some(Lang::Tsx) {
                    let src = std::fs::read_to_string(&path).unwrap();
                    let Some([fast, slow]) = both_readers(&src) else {
                        continue;
                    };
                    assert_eq!(fast, slow, "{}", path.display());
                    compared += 1;
                }
            }
        }
        assert!(compared > 20, "compared {compared} files");
    }

    #[test]
    fn a_bare_ampersand_stays_in_its_text() {
        let src = "x = <p>R&D &amp; ops</p>;";
        let (doc, _) = StyleDoc::read_jsx(src, src).unwrap();
        let texts: Vec<&str> = doc.markup.texts.iter().map(|t| t.text).collect();
        assert_eq!(texts, ["R&D", "&amp;", "ops"]);
    }

    #[test]
    fn a_file_with_a_syntax_error_goes_to_tree_sitter() {
        for src in [
            "<div><p></div>",
            "<<<<<<< HEAD\nx;",
            "Here is the code:\nx;",
        ] {
            assert!(StyleDoc::read_jsx(src, src).is_none(), "{src}");
        }
        let long = format!("x = 1;{}", " ".repeat(MAX_BYTES));
        assert!(StyleDoc::read_jsx(&long, &long).is_none());
    }

    #[test]
    fn deep_nesting_does_not_overflow_the_stack() {
        for (open, close) in [
            ("[", "]"),
            ("(", ")"),
            ("!", ""),
            ("<a>", "</a>"),
            ("{a:", "}"),
        ] {
            let middle = if open == "<a>" { "" } else { "1" };
            let src = format!("x = {}{middle}{};", open.repeat(8_000), close.repeat(8_000));
            assert!(StyleDoc::read_jsx(&src, &src).is_some(), "{open}");
        }
    }
}
