use regex_syntax::hir::{Class, Hir, HirKind, Look};
use std::sync::LazyLock;

const MAX_LITERAL: usize = 8;

pub(super) struct Literal {
    pub(super) text: String,
    pub(super) reach: Reach,
}

// how far matches extend around their literal
#[derive(Clone, Copy)]
pub(super) struct Reach {
    // most whitespace runs one match can touch
    pub(super) gaps: Option<usize>,
    pub(super) one_line: bool,
    pub(super) sees_line_end: bool,
}

impl Reach {
    fn of(hir: &Hir) -> Reach {
        Reach {
            gaps: max_gaps(hir),
            one_line: !matches_newline(hir),
            sees_line_end: hir.properties().look_set().contains(Look::EndLF),
        }
    }

    fn and(self, other: Reach) -> Reach {
        Reach {
            gaps: self.gaps.zip(other.gaps).map(|(a, b)| a + b),
            one_line: self.one_line && other.one_line,
            sees_line_end: self.sees_line_end || other.sees_line_end,
        }
    }
}

fn parse(pattern: &str) -> Hir {
    // the scan itself folds ASCII case
    let unfolded = pattern.replace("(?i)", "").replace("(?im)", "(?m)");
    regex_syntax::parse(&unfolded).unwrap()
}

pub(super) fn reach(pattern: &str) -> Reach {
    Reach::of(&parse(pattern))
}

// any match contains one, ASCII case aside
pub(super) fn required_literals(pattern: &str) -> Option<Vec<Literal>> {
    let hir = parse(pattern);
    let mut literals = required(&hir).filter(|set| is_telling(set))?;
    for literal in &mut literals {
        literal.text = shorten(&literal.text);
        if hir.properties().look_set().contains(Look::End) {
            literal.reach.gaps = None;
            literal.reach.one_line = false;
        }
    }
    Some(literals)
}

fn required(hir: &Hir) -> Option<Vec<Literal>> {
    let whole = |text: String| Literal {
        text,
        reach: Reach::of(hir),
    };
    match hir.kind() {
        HirKind::Capture(c) => required(&c.sub),
        // the scan cannot fold non-ASCII letters
        HirKind::Literal(l) => std::str::from_utf8(&l.0)
            .ok()?
            .split(|c: char| !c.is_ascii())
            .filter(|part| !part.is_empty())
            .map(|part| vec![whole(part.to_ascii_lowercase())])
            .max_by_key(|set| rarity(set)),
        HirKind::Repetition(r) if r.min > 0 => {
            let texts = required(&r.sub)?.into_iter().map(|l| l.text);
            Some(texts.map(whole).collect())
        }
        HirKind::Alternation(subs) => {
            let sets: Option<Vec<_>> = subs.iter().map(required).collect();
            Some(sets?.into_iter().flatten().collect())
        }
        HirKind::Concat(subs) => required_in_sequence(subs, whole),
        _ => fixed_text(hir)
            .filter(|t| !t.is_empty())
            .map(|t| vec![whole(t)]),
    }
}

fn required_in_sequence(subs: &[Hir], whole: impl Fn(String) -> Literal) -> Option<Vec<Literal>> {
    let reaches: Vec<Reach> = subs.iter().map(Reach::of).collect();
    let mut sets = Vec::new();
    let mut run = String::new();
    for (i, sub) in subs.iter().enumerate() {
        if let Some(text) = fixed_text(sub) {
            run.push_str(&text);
            continue;
        }
        sets.push(vec![whole(std::mem::take(&mut run))]);
        let Some(mut inner) = required(sub) else {
            continue;
        };
        for &other in reaches[..i].iter().chain(&reaches[i + 1..]) {
            inner.iter_mut().for_each(|l| l.reach = l.reach.and(other));
        }
        sets.push(inner);
    }
    sets.push(vec![whole(run)]);
    sets.into_iter()
        .filter(|set| set.iter().all(|l| !l.text.is_empty()))
        .max_by_key(|set| (is_telling(set), rarity(set), std::cmp::Reverse(set.len())))
}

fn fixed_text(hir: &Hir) -> Option<String> {
    match hir.kind() {
        HirKind::Look(_) => Some(String::new()),
        HirKind::Literal(l) if l.0.is_ascii() => {
            Some(std::str::from_utf8(&l.0).ok()?.to_ascii_lowercase())
        }
        HirKind::Class(Class::Unicode(class)) => {
            let mut chars = class.iter().flat_map(|r| r.start()..=r.end());
            let first = chars.next().filter(char::is_ascii)?.to_ascii_lowercase();
            chars
                .all(|c| c.to_ascii_lowercase() == first)
                .then(|| first.to_string())
        }
        _ => None,
    }
}

fn longest_word(text: &str) -> usize {
    let words = text.split(|c: char| !c.is_alphanumeric());
    words.map(str::len).max().unwrap_or(0)
}

fn rarity(set: &[Literal]) -> (usize, usize) {
    let least = |len: fn(&str) -> usize| set.iter().map(|l| len(&l.text)).min().unwrap_or(0);
    (least(longest_word), least(str::len))
}

fn is_telling(set: &[Literal]) -> bool {
    set.iter().all(|Literal { text, .. }| {
        longest_word(text) >= 4
            || (text.len() >= 4 && longest_word(text) >= 3)
            || text.len() >= 8
            || text.contains(|c: char| !c.is_alphanumeric() && !" \n,.-'".contains(c))
    })
}

fn shorten(text: &str) -> String {
    let spare = text.len().saturating_sub(MAX_LITERAL);
    let start = (0..=spare).max_by_key(|&i| longest_word(&text[i..i + text.len() - spare]));
    let start = start.unwrap_or(0);
    text[start..start + text.len() - spare].to_string()
}

fn max_gaps(hir: &Hir) -> Option<usize> {
    match hir.kind() {
        HirKind::Empty | HirKind::Look(_) => Some(0),
        HirKind::Literal(l) => {
            let text = std::str::from_utf8(&l.0).ok()?;
            Some(text.chars().filter(|c| c.is_whitespace()).count())
        }
        HirKind::Class(class) => Some(usize::from(WHITESPACE.iter().any(|&c| holds(class, c)))),
        HirKind::Repetition(r) => match (max_gaps(&r.sub)?, r.max) {
            (0, _) => Some(0),
            (_, None) if is_whitespace_class(&r.sub) => Some(1),
            (n, max) => Some(n * usize::try_from(max?).ok()?),
        },
        HirKind::Capture(c) => max_gaps(&c.sub),
        HirKind::Concat(subs) => subs.iter().map(max_gaps).sum(),
        HirKind::Alternation(subs) => {
            let gaps: Option<Vec<_>> = subs.iter().map(max_gaps).collect();
            gaps?.into_iter().max()
        }
    }
}

fn matches_newline(hir: &Hir) -> bool {
    match hir.kind() {
        HirKind::Empty | HirKind::Look(_) => false,
        HirKind::Literal(l) => l.0.contains(&b'\n'),
        HirKind::Class(class) => holds(class, '\n'),
        HirKind::Repetition(r) => matches_newline(&r.sub),
        HirKind::Capture(c) => matches_newline(&c.sub),
        HirKind::Concat(subs) | HirKind::Alternation(subs) => subs.iter().any(matches_newline),
    }
}

fn holds(class: &Class, wanted: char) -> bool {
    let Class::Unicode(class) = class else {
        return true;
    };
    let ranges = class.ranges();
    let next = ranges.partition_point(|r| r.start() <= wanted);
    next > 0 && wanted <= ranges[next - 1].end()
}

fn is_whitespace_class(hir: &Hir) -> bool {
    match hir.kind() {
        HirKind::Class(Class::Unicode(class)) => class
            .iter()
            .flat_map(|r| r.start()..=r.end())
            .all(char::is_whitespace),
        HirKind::Literal(l) => l.0.iter().all(u8::is_ascii_whitespace),
        _ => false,
    }
}

static WHITESPACE: LazyLock<Vec<char>> =
    LazyLock::new(|| ('\0'..='\u{3000}').filter(|c| c.is_whitespace()).collect());
