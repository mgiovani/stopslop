use regex_syntax::hir::{Class, Hir, HirKind};
use std::sync::LazyLock;

// how far text extends, away from a literal
#[derive(Clone, Copy)]
pub(super) struct Reach {
    // whitespace runs it can touch
    pub(super) gaps: Option<usize>,
    // and then up to the line's edge
    pub(super) rest_of_line: bool,
    crosses_lines: bool,
}

impl Reach {
    pub(super) const NONE: Reach = Reach {
        gaps: Some(0),
        rest_of_line: false,
        crosses_lines: false,
    };
    pub(super) const UNBOUNDED: Reach = Reach {
        gaps: None,
        rest_of_line: false,
        crosses_lines: true,
    };
    const LINE: Reach = Reach {
        rest_of_line: true,
        ..Reach::NONE
    };

    pub(super) fn of_text(text: &str) -> Reach {
        Reach {
            gaps: Some(text.chars().filter(|c| c.is_whitespace()).count()),
            rest_of_line: false,
            crosses_lines: text.contains('\n'),
        }
    }

    // holds in both directions
    pub(super) fn of(hir: &Hir) -> Reach {
        match hir.kind() {
            HirKind::Empty | HirKind::Look(_) => Reach::NONE,
            HirKind::Literal(l) => {
                std::str::from_utf8(&l.0).map_or(Reach::UNBOUNDED, Reach::of_text)
            }
            HirKind::Class(class) => Reach {
                gaps: Some(usize::from(WHITESPACE.iter().any(|&c| holds(class, c)))),
                rest_of_line: false,
                crosses_lines: holds(class, '\n'),
            },
            HirKind::Repetition(r) => Reach::repeated(&r.sub, r.max),
            HirKind::Capture(c) => Reach::of(&c.sub),
            HirKind::Concat(subs) => {
                let all: Vec<Reach> = subs.iter().map(Reach::of).collect();
                let forward = all.iter().fold(Reach::NONE, |sum, r| sum.then(*r));
                let backward = all.iter().rev().fold(Reach::NONE, |sum, r| sum.then(*r));
                forward.or(backward)
            }
            HirKind::Alternation(subs) => {
                let all = subs.iter().map(Reach::of);
                all.fold(Reach::NONE, Reach::or)
            }
        }
    }

    fn repeated(sub: &Hir, max: Option<u32>) -> Reach {
        let once = Reach::of(sub);
        let gaps = match (once.gaps, max) {
            (Some(0), _) if !once.rest_of_line => Some(0),
            (Some(_), _) if is_whitespace_only(sub) => Some(1),
            // a character parts two runs
            (Some(1), Some(n)) if matches!(sub.kind(), HirKind::Class(_)) => {
                Some(n.div_ceil(2) as usize)
            }
            (Some(gaps), Some(n)) if !once.rest_of_line => Some(gaps * n as usize),
            _ => None,
        };
        match gaps {
            Some(_) => Reach { gaps, ..once },
            None if !once.crosses_lines => Reach::LINE,
            None => Reach::UNBOUNDED,
        }
    }

    pub(super) fn then(self, next: Reach) -> Reach {
        let (Some(near), Some(far)) = (self.gaps, next.gaps) else {
            return Reach::UNBOUNDED;
        };
        match (self.rest_of_line, next.crosses_lines) {
            (true, true) => Reach::UNBOUNDED,
            (true, false) => self,
            (false, _) => Reach {
                gaps: Some(near + far),
                rest_of_line: next.rest_of_line,
                crosses_lines: self.crosses_lines || next.crosses_lines,
            },
        }
    }

    // the table's spelling, read back by read
    #[cfg(test)]
    pub(super) fn written(self) -> String {
        let gaps = self.gaps.map_or("*".to_string(), |gaps| gaps.to_string());
        gaps + if self.rest_of_line { "+" } else { "" }
    }

    pub(super) fn read(written: &str) -> Reach {
        let gaps = written.strip_suffix('+');
        Reach {
            gaps: gaps.unwrap_or(written).parse().ok(),
            rest_of_line: gaps.is_some(),
            // only composing reaches asks this
            crosses_lines: true,
        }
    }

    fn or(self, other: Reach) -> Reach {
        Reach {
            gaps: self.gaps.zip(other.gaps).map(|(a, b)| a.max(b)),
            rest_of_line: self.rest_of_line || other.rest_of_line,
            crosses_lines: self.crosses_lines || other.crosses_lines,
        }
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

fn is_whitespace_only(hir: &Hir) -> bool {
    match hir.kind() {
        HirKind::Class(Class::Unicode(class)) => {
            let mut chars = class.iter().flat_map(|r| r.start()..=r.end());
            chars.all(char::is_whitespace)
        }
        HirKind::Literal(l) => l.0.iter().all(u8::is_ascii_whitespace),
        _ => false,
    }
}

static WHITESPACE: LazyLock<Vec<char>> =
    LazyLock::new(|| ('\0'..='\u{3000}').filter(|c| c.is_whitespace()).collect());
