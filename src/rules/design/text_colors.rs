use crate::color::{contrast, tailwind, Rgba};
use crate::style::{ClassToken, Element};

pub(crate) struct Pair<'e, 'a> {
    pub text: &'e ClassToken<'a>,
    pub fill: &'e ClassToken<'a>,
    pub ratio: f32,
    pub is_large: bool,
}

const LARGE: [&str; 8] = [
    "text-2xl", "text-3xl", "text-4xl", "text-5xl", "text-6xl", "text-7xl", "text-8xl", "text-9xl",
];

impl Pair<'_, '_> {
    // slack below the WCAG 4.5 and 3 minimums
    pub fn is_unreadable(&self) -> bool {
        self.ratio < if self.is_large { 2.8 } else { 4.2 }
    }
}

fn color(token: &ClassToken, prefix: &str) -> Option<Rgba> {
    tailwind(token.utility.strip_prefix(prefix)?)
}

fn only<'e, 'a>(tokens: &[&'e ClassToken<'a>], prefix: &str) -> Option<(&'e ClassToken<'a>, Rgba)> {
    let mut found = tokens.iter().filter_map(|t| Some((*t, color(t, prefix)?)));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

// a blend hides the final color
fn is_blended(token: &ClassToken) -> bool {
    [
        "bg-gradient",
        "bg-linear",
        "bg-opacity",
        "text-opacity",
        "opacity-",
        "bg-clip-text",
    ]
    .iter()
    .any(|p| token.utility.starts_with(p))
}

// one string literal, so branches never mix
pub(crate) fn text_on_fill<'e, 'a>(element: &'e Element<'a>) -> Vec<Pair<'e, 'a>> {
    let resting: Vec<_> = element.resting().collect();
    let literals = resting.chunk_by(|a, b| a.literal == b.literal);
    let pairs = literals.filter_map(|tokens| {
        if tokens.iter().any(|t| is_blended(t)) {
            return None;
        }
        let (text, front) = only(tokens, "text-")?;
        let (fill, back) = only(tokens, "bg-")?;
        Some(Pair {
            text,
            fill,
            ratio: contrast(front, back),
            is_large: tokens.iter().any(|t| LARGE.contains(&t.utility)),
        })
    });
    pairs.collect()
}
