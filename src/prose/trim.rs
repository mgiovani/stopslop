use regex::Regex;
use regex_syntax::ast::{parse::Parser, Alternation, Ast, GroupKind, RepetitionKind};
use regex_syntax::hir::{
    Capture, Class, ClassUnicode, ClassUnicodeRange, Hir, HirKind, Repetition,
};

pub(super) fn compiled(pattern: &str, ascii: bool) -> Regex {
    if !ascii {
        return Regex::new(pattern).unwrap();
    }
    let hir = regex_syntax::parse(pattern).unwrap();
    Regex::new(&narrow(&hir).to_string()).unwrap()
}

const NEVER: &str = "[a&&b]";

// exact in texts lacking the absent literals
pub(super) fn without_absent(pattern: &str, absent: &[&str]) -> String {
    if absent.is_empty() {
        return pattern.to_string();
    }
    let ast = Parser::new().parse(pattern).unwrap();
    let mut out = String::new();
    copy(&ast, pattern, absent, &mut out);
    out
}

// other letters fold beyond the literal's one spelling
fn needs_any(ast: &Ast, absent: &[&str]) -> bool {
    match ast {
        Ast::Alternation(alternation) => alternation.asts.iter().all(|a| needs_any(a, absent)),
        Ast::Group(group) => needs_any(&group.ast, absent),
        Ast::Repetition(repetition) => {
            matches!(repetition.op.kind, RepetitionKind::OneOrMore)
                && needs_any(&repetition.ast, absent)
        }
        Ast::Concat(concat) => {
            let letter = |ast: &Ast| match ast {
                Ast::Literal(l) if l.c.is_ascii() => Some(l.c.to_ascii_lowercase()),
                _ => None,
            };
            let runs = concat
                .asts
                .chunk_by(|a, b| letter(a).is_some() && letter(b).is_some());
            runs.into_iter().any(|run| match letter(&run[0]) {
                Some(_) => {
                    let run: String = run.iter().filter_map(letter).collect();
                    absent.iter().any(|literal| run.contains(literal))
                }
                None => needs_any(&run[0], absent),
            })
        }
        _ => false,
    }
}

fn text<'p>(ast: &Ast, pattern: &'p str) -> &'p str {
    let span = ast.span();
    &pattern[span.start.offset..span.end.offset]
}

fn copy(ast: &Ast, pattern: &str, absent: &[&str], out: &mut String) {
    let children: &[Ast] = match ast {
        Ast::Alternation(alternation) => return copy_present(alternation, pattern, absent, out),
        Ast::Concat(concat) => &concat.asts,
        Ast::Group(group) => std::slice::from_ref(&*group.ast),
        Ast::Repetition(repetition) => std::slice::from_ref(&*repetition.ast),
        _ => &[],
    };
    let mut at = ast.span().start.offset;
    for child in children {
        out.push_str(&pattern[at..child.span().start.offset]);
        copy(child, pattern, absent, out);
        at = child.span().end.offset;
    }
    out.push_str(&pattern[at..ast.span().end.offset]);
}

fn copy_present(alternation: &Alternation, pattern: &str, absent: &[&str], out: &mut String) {
    let (first, later) = alternation.asts.split_first().unwrap();
    // flags reach the later branches too
    let sets_flags = |branch| parts(branch).iter().any(|p| matches!(p, Ast::Flags(_)));
    let keeps = |branch| !needs_any(branch, absent);
    let keeps_first = sets_flags_midway(first) || keeps(first);
    if !keeps_first {
        let opening = opening_flags(first).iter();
        opening.for_each(|f| out.push_str(text(f, pattern)));
    }
    let later = later.iter().map(|b| (b, sets_flags(b) || keeps(b)));
    let branches: Vec<String> = std::iter::once((first, keeps_first))
        .chain(later)
        .filter_map(|(branch, kept)| {
            let mut copied = String::new();
            match (kept, groups_in(branch)) {
                (true, _) => copy(branch, pattern, absent, &mut copied),
                (false, 0) => return None,
                (false, groups) => copied = NEVER.to_string() + &"()".repeat(groups),
            }
            Some(copied)
        })
        .collect();
    if branches.is_empty() {
        out.push_str(NEVER);
    }
    out.push_str(&branches.join("|"));
}

fn parts(branch: &Ast) -> &[Ast] {
    match branch {
        Ast::Concat(concat) => &concat.asts,
        _ => std::slice::from_ref(branch),
    }
}

fn opening_flags(branch: &Ast) -> &[Ast] {
    let parts = parts(branch);
    let is_flag = |part: &Ast| matches!(part, Ast::Flags(_));
    &parts[..parts.iter().take_while(|p| is_flag(p)).count()]
}

fn sets_flags_midway(branch: &Ast) -> bool {
    let rest = &parts(branch)[opening_flags(branch).len()..];
    rest.iter().any(|part| matches!(part, Ast::Flags(_)))
}

// group numbers must survive
fn groups_in(ast: &Ast) -> usize {
    match ast {
        Ast::Alternation(a) => a.asts.iter().map(groups_in).sum(),
        Ast::Concat(c) => c.asts.iter().map(groups_in).sum(),
        Ast::Repetition(r) => groups_in(&r.ast),
        Ast::Group(g) => {
            usize::from(!matches!(g.kind, GroupKind::NonCapturing(_))) + groups_in(&g.ast)
        }
        _ => 0,
    }
}

// finds the same matches in ASCII text
fn narrow(hir: &Hir) -> Hir {
    let all = |subs: &[Hir]| subs.iter().map(narrow).collect();
    match hir.kind() {
        HirKind::Class(Class::Unicode(class)) => {
            let mut class = class.clone();
            class.intersect(&ClassUnicode::new([ClassUnicodeRange::new('\0', '\x7F')]));
            Hir::class(Class::Unicode(class))
        }
        HirKind::Repetition(r) => Hir::repetition(Repetition {
            sub: Box::new(narrow(&r.sub)),
            ..r.clone()
        }),
        HirKind::Capture(c) => Hir::capture(Capture {
            sub: Box::new(narrow(&c.sub)),
            ..c.clone()
        }),
        HirKind::Concat(subs) => Hir::concat(all(subs)),
        HirKind::Alternation(subs) => Hir::alternation(all(subs)),
        _ => hir.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_branches_go_and_group_numbers_stay() {
        let literals = ["first", "second", "third", "fir"];
        let trim = |pattern: &str, kept: &str| {
            let absent: Vec<&str> = literals.into_iter().filter(|l| !kept.contains(l)).collect();
            without_absent(pattern, &absent)
        };
        assert_eq!(trim("(?i)first|second|third", "second"), "(?i)second");
        assert_eq!(trim("(?i)first|second", "first second"), "(?i)first|second");
        assert_eq!(trim("first(?i)|second", "second"), "first(?i)|second");
        assert_eq!(trim("(?i)first|second", "neither"), "(?i)[a&&b]");
        assert_eq!(trim("(?:first|second) x?", "first"), "(?:first) x?");
        assert_eq!(trim("(?:|second)x", "neither"), "(?:)x");
        assert_eq!(trim("(third||second)", "neither"), "()");
        let flags_later = "first|(?i)second|third";
        assert_eq!(trim(flags_later, "third"), "(?i)second|third");
        assert_eq!(trim("(fir(st))|(second)", "second"), "[a&&b]()()|(second)");
        assert_eq!(trim(r"first|\w+", "neither"), r"\w+");
    }
}
