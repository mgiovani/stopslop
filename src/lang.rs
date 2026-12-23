use std::path::Path;
use tree_sitter::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    Ts,
    Tsx,
    Python,
    Go,
    Rust,
    Md,
    Mdx,
    Txt,
    Rst,
    Html,
    Css,
    Image,
}

pub const CODE_LANGS: &[Lang] = &[Lang::Ts, Lang::Tsx, Lang::Python, Lang::Go, Lang::Rust];
pub const PROSE_LANGS: &[Lang] = &[Lang::Md, Lang::Mdx, Lang::Txt, Lang::Rst, Lang::Html];
pub const STYLE_LANGS: &[Lang] = &[Lang::Css, Lang::Html, Lang::Tsx];
pub const IMAGE_LANGS: &[Lang] = &[Lang::Image];

fn is_minified(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        [".min.css", ".min.js", ".min.mjs", ".min.cjs"]
            .iter()
            .any(|ext| n.ends_with(ext))
    })
}

impl Lang {
    pub fn from_path(p: &Path) -> Option<Lang> {
        if is_minified(p) {
            return None;
        }
        match p.extension()?.to_str()? {
            "ts" | "mts" | "cts" => Some(Lang::Ts),
            "tsx" | "jsx" | "js" | "mjs" | "cjs" => Some(Lang::Tsx),
            "py" | "pyi" => Some(Lang::Python),
            "go" => Some(Lang::Go),
            "rs" => Some(Lang::Rust),
            "md" | "markdown" => Some(Lang::Md),
            "mdx" => Some(Lang::Mdx),
            "txt" | "text" => Some(Lang::Txt),
            "rst" => Some(Lang::Rst),
            "html" | "htm" => Some(Lang::Html),
            // no SCSS grammar: $var and @include can misparse
            "css" | "scss" => Some(Lang::Css),
            "png" | "jpg" | "jpeg" | "webp" => Some(Lang::Image),
            _ => None,
        }
    }

    pub fn is_prose(self) -> bool {
        matches!(
            self,
            Lang::Md | Lang::Mdx | Lang::Txt | Lang::Rst | Lang::Html
        )
    }

    pub fn is_image(self) -> bool {
        matches!(self, Lang::Image)
    }
}

// only place that touches grammar-crate symbols
pub fn ts_language(lang: Lang) -> Language {
    match lang {
        Lang::Ts => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Lang::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
        Lang::Python => tree_sitter_python::LANGUAGE.into(),
        Lang::Go => tree_sitter_go::LANGUAGE.into(),
        Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
        Lang::Html => tree_sitter_html::LANGUAGE.into(),
        Lang::Css => tree_sitter_css::LANGUAGE.into(),
        Lang::Md | Lang::Mdx | Lang::Txt | Lang::Rst | Lang::Image => {
            unreachable!("markdown-family prose langs and images bypass tree-sitter")
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NatLang {
    En,
    PtBr,
}

pub const ALL_NATLANGS: &[NatLang] = &[NatLang::En, NatLang::PtBr];

impl NatLang {
    pub fn from_tag(tag: &str) -> Option<NatLang> {
        let primary = tag.split(['-', '_']).next()?;
        match primary.to_ascii_lowercase().as_str() {
            "en" => Some(NatLang::En),
            "pt" => Some(NatLang::PtBr),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            NatLang::En => "en",
            NatLang::PtBr => "pt-BR",
        }
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn css_and_scss_resolve_to_css_and_minified_bundles_do_not() {
        for name in ["a.css", "dir/a.scss", "a.module.css"] {
            assert_eq!(Lang::from_path(Path::new(name)), Some(Lang::Css), "{name}");
        }
        for name in [
            "a.min.css",
            "dist/app.min.css",
            "a.min.js",
            "a.min.mjs",
            "a.min.cjs",
        ] {
            assert_eq!(Lang::from_path(Path::new(name)), None, "{name}");
        }
    }

    #[test]
    fn the_css_grammar_loads_and_parses_a_rule() {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&ts_language(Lang::Css)).unwrap();
        let tree = parser.parse("a { color: red }", None).unwrap();
        assert!(!tree.root_node().has_error());
    }
}

#[cfg(test)]
mod natlang_tests {
    use super::*;

    #[test]
    fn from_tag_matches_primary_subtag_case_insensitively() {
        for tag in ["en", "EN", "en-US", "en_GB", "En-us"] {
            assert_eq!(NatLang::from_tag(tag), Some(NatLang::En), "{tag}");
        }
        for tag in ["pt", "PT", "pt-BR", "pt-PT", "pt_br"] {
            assert_eq!(NatLang::from_tag(tag), Some(NatLang::PtBr), "{tag}");
        }
    }

    #[test]
    fn from_tag_rejects_unknown_or_empty_tags() {
        assert_eq!(NatLang::from_tag("fr"), None);
        assert_eq!(NatLang::from_tag("es-MX"), None);
        assert_eq!(NatLang::from_tag(""), None);
    }

    #[test]
    fn label_matches_display_form() {
        assert_eq!(NatLang::En.label(), "en");
        assert_eq!(NatLang::PtBr.label(), "pt-BR");
    }
}
