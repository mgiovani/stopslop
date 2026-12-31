use super::{is_component, report, resting_px};
use crate::context::LintContext;
use crate::diagnostic::{Diagnostic, Tier};
use crate::lang::{Lang, ALL_NATLANGS};
use crate::registry::RuleDef;
use crate::style::{has_template_syntax, Element, Markup};
pub static RULE: RuleDef = RuleDef {
    code: "SLOP118",
    name: "Icon button without a name",
    tier: Tier::B,
    langs: &[Lang::Html, Lang::Tsx],
    natlangs: ALL_NATLANGS,
    default_on: true,
    path_gated: false,
    check,
};

const NAMES: [&str; 5] = [
    "aria-hidden",
    "aria-label",
    "aria-labelledby",
    "children",
    "title",
];
// Alpine, Vue and Angular fill the text in
const TEXT_BINDINGS: [&str; 6] = [
    "x-text",
    "x-html",
    "v-text",
    "v-html",
    "innerText",
    "innerHTML",
];
const FIX: &str = "add an aria-label that says what the button does";

fn has_any(element: &Element, names: &[&str]) -> bool {
    names.iter().any(|name| element.attr(name).is_some())
}

fn is_icon(element: &Element) -> bool {
    // `size="sm"` is a variant, `size={16}` an icon
    let is_measured = element.attr("size").is_some_and(|a| {
        let size = a.value.trim_start_matches('{');
        size.starts_with(|c: char| c.is_ascii_digit())
    });
    let is_sized = resting_px(element, &["size", "w", "h"]).is_some();
    element.is(&["svg", "i"]) || is_sized || is_measured
}

fn names_the_button(element: &Element) -> bool {
    let has_alt = element.attr("alt").is_some_and(|a| !a.value.is_empty());
    // `<Image {...logo} />` may bring its alt
    let may_have_alt = has_alt || is_component(element) && element.has_spread;
    may_have_alt || element.is(&["title", "img"]) || has_any(element, &TEXT_BINDINGS)
}

fn holds_only_an_icon(markup: &Markup, index: usize) -> bool {
    let size = markup.elements[index].attr("size");
    let is_icon_button = size.is_some_and(|a| a.value.starts_with("icon"));
    let mut children = markup.children(index);
    let icon = children.next().filter(|e| is_icon_button || is_icon(e));
    let labels = ["aria-label", "aria-labelledby", "title"];
    icon.is_some_and(|e| !has_any(e, &labels))
        && children.next().is_none()
        && markup.texts_within(index).is_empty()
        && !markup.descendants(index).iter().any(names_the_button)
}

fn has_label(markup: &Markup, index: usize) -> bool {
    let id = markup.elements[index].attr("id").map(|a| a.value);
    let names_it = |label: &Element| {
        let target = label.attr("for").or_else(|| label.attr("htmlFor"));
        label.is(&["label"]) && target.is_some_and(|a| Some(a.value) == id)
    };
    markup.ancestors(index).any(|e| e.is(&["label"])) || markup.elements.iter().any(names_it)
}

fn check(rule: &'static RuleDef, ctx: &LintContext, out: &mut Vec<Diagnostic>) {
    let Some(style) = ctx.style else { return };
    for (i, button) in style.markup.elements.iter().enumerate() {
        let is_named =
            button.has_spread || has_any(button, &NAMES) || has_any(button, &TEXT_BINDINGS);
        if !button.is(&["button"]) || is_named || !holds_only_an_icon(&style.markup, i) {
            continue;
        }
        // the prose parser blanks template text
        let is_templated =
            ctx.lang == Lang::Html && has_template_syntax(&ctx.source[button.start..button.end]);
        if !is_templated && !has_label(&style.markup, i) {
            let message = "a screen reader announces this icon button as just a button";
            report(rule, ctx, style, button.start, message, FIX, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::assert_counts;

    #[test]
    fn flags_a_button_that_holds_one_silent_icon() {
        let tsx = [
            (
                "const a = <button><X className=\"h-4 w-4\" /></button>;\n",
                1,
            ),
            ("const a = <Button><X size={16} /></Button>;\n", 1),
            (
                "const a = <button aria-label=\"Close\"><X size={16} /></button>;\n",
                0,
            ),
            ("const a = <button><X size={16} /> Close</button>;\n", 0),
            ("const a = <button><X size={16} />{label}</button>;\n", 0),
            ("const a = <button><Label /></button>;\n", 0),
            (
                "const a = <button {...props}><X size={16} /></button>;\n",
                0,
            ),
            ("const a = <button />;\n", 0),
        ];
        assert_counts(&RULE, Lang::Tsx, &tsx);
        let html = [
            ("<button><svg></svg></button>", 1),
            ("<button><svg><title>Close</title></svg></button>", 0),
            ("<button><svg></svg> {{ t(\"save\") }}</button>", 0),
            ("<button><svg></svg> {% trans \"Menu\" %}</button>", 0),
            ("<label>Dark<button><svg></svg></button></label>", 0),
            (
                "<label for=\"m\">Dark</label><button id=\"m\"><svg></svg></button>",
                0,
            ),
            (
                "<label for=\"n\">Dark</label><button id=\"m\"><svg></svg></button>",
                1,
            ),
            ("<label>Dark</label><button><svg></svg></button>", 1),
        ];
        assert_counts(&RULE, Lang::Html, &html);
    }

    #[test]
    fn limits_and_lookalikes_hold() {
        assert_counts(
            &RULE,
            Lang::Tsx,
            &[
                ("const a = <Button size=\"icon\"><Trash2 /></Button>;", 1),
                ("const a = <Button size=\"icon-sm\"><Trash2 /></Button>;", 1),
                ("const a = <Button size=\"sm\"><Trash2 /></Button>;", 0),
                ("const a = <button aria-labelledby=\"h\"><X size={16} /></button>;", 0),
                ("const a = <button title=\"Close\"><X size={16} /></button>;", 0),
                ("const a = <button aria-hidden=\"true\"><X size={16} /></button>;", 0),
                ("const a = <Button children={label}><X size={16} /></Button>;", 0),
                ("const a = <button><X size={16} aria-label=\"Close\" /></button>;", 0),
                ("const a = <button><X size={16} title=\"Close\" /></button>;", 0),
                ("const a = <button><X size={16} /><Y size={16} /></button>;", 0),
                ("const a = <button><X className=\"size-4\" /></button>;", 1),
                ("const a = <button><X className=\"hover:size-4\" /></button>;", 0),
                ("const a = <button><Price size=\"sm\" /></button>;", 0),
                ("const a = <button><Image {...logo} className=\"h-6 w-6\" /></button>;", 0),
                ("const a = <button style={{ top: 1 }}><X size={16} /></button>;", 1),
                ("const a = <button>{/* close */ t(\"close\")}<X size={16} /></button>;", 0),
                ("const a = <button><Image src=\"/a.png\" alt=\"Home\" className=\"h-6 w-6\" /></button>;", 0),
                ("const a = <button><Avatar className=\"h-8 w-8\"><AvatarImage alt=\"Jane\" /></Avatar></button>;", 0),
                ("const a = <Button icon={<X size={16} />} label=\"Close\" />;", 0),
            ],
        );
        assert_counts(
            &RULE,
            Lang::Html,
            &[
                ("<button><i></i></button>", 1),
                ("<button><img src=\"/x.png\"></button>", 0),
                ("<button :aria-label=\"label\"><svg></svg></button>", 0),
                (
                    "<button [attr.aria-label]=\"label\"><svg></svg></button>",
                    0,
                ),
                ("<button><i x-text=\"label\"></i></button>", 0),
                ("<button v-text=\"label\"><svg></svg></button>", 0),
                ("<button><svg><title>Close</title></svg></button>", 0),
            ],
        );
    }
}
