use super::reach::Reach;
use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, Hir, HirKind, Look};
use std::borrow::Cow;

const MAX_LITERAL: usize = 8;
const MAX_SPELLINGS: usize = 12;

pub(super) struct Literal {
    pub(super) text: Cow<'static, str>,
    pub(super) span: Span,
}

// how far a match extends around its literal
#[derive(Clone, Copy)]
pub(super) struct Span {
    pub(super) before: Reach,
    pub(super) after: Reach,
    pub(super) sees_line_end: bool,
}

fn parse(pattern: &str) -> Hir {
    // the scan itself folds ASCII case
    let unfolded = pattern.replace("(?i)", "").replace("(?im)", "(?m)");
    // Unicode word tables are slow to build
    let unfolded = unfolded.replace(r"\w", "[0-9A-Z_a-z]");
    regex_syntax::parse(&unfolded).unwrap()
}

// around any one byte of a match
pub(super) fn span(pattern: &str) -> Span {
    let hir = parse(pattern);
    let reach = Reach::of(&hir);
    Span {
        before: reach,
        after: reach,
        sees_line_end: hir.properties().look_set().contains(Look::EndLF),
    }
}

// any match contains one, ASCII case aside
pub(super) fn required_literals(pattern: &str) -> Option<Vec<Literal>> {
    let hir = parse(pattern);
    let looks = hir.properties().look_set();
    let mut literals = required(&hir).filter(|set| is_telling(set))?;
    for literal in &mut literals {
        shorten(literal);
        let span = &mut literal.span;
        span.sees_line_end = looks.contains(Look::EndLF);
        if looks.contains(Look::End) {
            span.after = Reach::UNBOUNDED;
        }
    }
    Some(literals)
}

fn literals(texts: Vec<String>) -> Vec<Literal> {
    let span = Span {
        before: Reach::NONE,
        after: Reach::NONE,
        sees_line_end: false,
    };
    let texts = texts.into_iter();
    texts
        .map(|text| Literal {
            text: text.into(),
            span,
        })
        .collect()
}

fn required(hir: &Hir) -> Option<Vec<Literal>> {
    if let Some(texts) = spellings(hir) {
        return (!texts.iter().any(String::is_empty)).then(|| literals(texts));
    }
    match hir.kind() {
        HirKind::Capture(c) => required(&c.sub),
        HirKind::Repetition(r) if r.min > 0 => {
            let mut set = required(&r.sub)?;
            let reach = Reach::of(hir);
            for Literal { span, .. } in &mut set {
                (span.before, span.after) = (reach, reach);
            }
            Some(set)
        }
        HirKind::Alternation(subs) => {
            let sets: Option<Vec<_>> = subs.iter().map(required).collect();
            Some(sets?.into_iter().flatten().collect())
        }
        HirKind::Concat(subs) => required_in_sequence(subs),
        _ => None,
    }
}

fn required_in_sequence(subs: &[Hir]) -> Option<Vec<Literal>> {
    let reaches: Vec<Reach> = subs.iter().map(Reach::of).collect();
    let mut sets = Vec::new();
    let mut next = 0;
    while next < subs.len() {
        let start = next;
        let mut run = vec![String::new()];
        while let Some(longer) = subs
            .get(next)
            .and_then(|sub| append(&run, &spellings(sub)?))
        {
            run = longer;
            next += 1;
        }
        let set = if next > start {
            Some(literals(run))
        } else {
            next += 1;
            required(&subs[start])
        };
        let Some(mut set) = set else { continue };
        for Literal { span, .. } in &mut set {
            let before = reaches[..start].iter().rev();
            span.before = before.fold(span.before, |sum, r| sum.then(*r));
            span.after = reaches[next..]
                .iter()
                .fold(span.after, |sum, r| sum.then(*r));
        }
        sets.push(set);
    }
    sets.into_iter()
        .filter(|set| set.iter().all(|l| !l.text.is_empty()))
        .max_by_key(|set| (is_telling(set), rarity(set), std::cmp::Reverse(set.len())))
}

fn append(run: &[String], tails: &[String]) -> Option<Vec<String>> {
    (run.len() * tails.len() <= MAX_SPELLINGS).then(|| {
        let longer = run
            .iter()
            .flat_map(|r| tails.iter().map(move |t| r.clone() + t));
        longer.collect()
    })
}

// every text a small node matches, ASCII lowercased
fn spellings(hir: &Hir) -> Option<Vec<String>> {
    let nothing = vec![String::new()];
    match hir.kind() {
        HirKind::Look(_) => Some(nothing),
        HirKind::Literal(l) => {
            let text = std::str::from_utf8(&l.0).ok()?;
            if text.is_ascii() {
                return Some(vec![text.to_ascii_lowercase()]);
            }
            let mut chars = text.chars().map(|c| foldings(&[c]));
            chars.try_fold(nothing, |run, c| append(&run, &c))
        }
        HirKind::Class(Class::Unicode(class)) => {
            let chars = class.iter().flat_map(|r| r.start()..=r.end());
            let chars: Vec<char> = chars.take(MAX_SPELLINGS).collect();
            (chars.len() < MAX_SPELLINGS).then(|| foldings(&chars))
        }
        HirKind::Repetition(r) if r.max == Some(r.min) => {
            let once = spellings(&r.sub)?;
            (0..r.min).try_fold(nothing, |run, _| append(&run, &once))
        }
        _ => None,
    }
}

fn foldings(chars: &[char]) -> Vec<String> {
    let ranges = chars.iter().map(|&c| ClassUnicodeRange::new(c, c));
    let mut class = ClassUnicode::new(ranges.filter(|r| !r.start().is_ascii()));
    class.case_fold_simple();
    let folded = class.iter().flat_map(|r| r.start()..=r.end());
    let ascii = chars.iter().filter(|c| c.is_ascii());
    let mut all: Vec<char> = ascii.map(char::to_ascii_lowercase).chain(folded).collect();
    all.sort_unstable();
    all.dedup();
    all.into_iter().map(String::from).collect()
}

fn longest_word(text: &str) -> usize {
    let words = text.split(|c: char| !c.is_alphanumeric());
    words.map(str::len).max().unwrap_or(0)
}

fn symbols(text: &str) -> usize {
    let is_symbol = |c: &char| !c.is_alphanumeric() && !" \n,.-'".contains(*c);
    text.chars().filter(is_symbol).count()
}

// two symbols tell as much as a word
fn weight(text: &str) -> usize {
    longest_word(text).max(symbols(text) * 2)
}

fn rarity(set: &[Literal]) -> (usize, usize) {
    let least = |len: fn(&str) -> usize| set.iter().map(|l| len(&l.text)).min().unwrap_or(0);
    (least(weight), least(str::len))
}

const COMMON_WORDS: [&str; 6] = ["and", "the", "for", "not", "are", "but"];

fn is_telling(set: &[Literal]) -> bool {
    set.iter().all(|Literal { text, .. }| {
        text.len() >= 5
            || (longest_word(text) >= 3 && !COMMON_WORDS.contains(&text.trim()))
            || (text.len() >= 3 && text.contains(['j', 'q', 'x', 'z']))
            || symbols(text) > 0
    })
}

fn shorten(Literal { text, span }: &mut Literal) {
    let fits = |start: usize| start..text.floor_char_boundary(start + MAX_LITERAL);
    let last = text.ceil_char_boundary(text.len().saturating_sub(MAX_LITERAL));
    let kept = (0..=last)
        .filter(|&i| text.is_char_boundary(i))
        .map(fits)
        .max_by_key(|kept| longest_word(&text[kept.clone()]))
        .unwrap_or(0..text.len());
    span.before = Reach::of_text(&text[..kept.start]).then(span.before);
    span.after = Reach::of_text(&text[kept.end..]).then(span.after);
    *text = Cow::Owned(text[kept].to_string());
}
