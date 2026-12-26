use regex::Regex;
use regex_syntax::hir::literal::Extractor;
use std::sync::LazyLock;

pub(super) struct Member {
    pub(super) name: &'static str,
    pub(super) pattern: &'static str,
}

pub(super) type Set = &'static [Member];

const fn member(name: &'static str, pattern: &'static str) -> Member {
    Member { name, pattern }
}

pub(super) const SETS: &[Set] = &[
    &[
        member("check", r"check(?:s|ed|ing)?"),
        member("verify", r"verif(?:y|ies|ied|ying)"),
        member("confirm", r"confirm(?:s|ed|ing)?"),
        member("validate", r"validat(?:e|es|ed|ing)"),
    ],
    &[
        member("config", r"config"),
        member("configuration", r"configurations?"),
        member("settings", r"settings"),
    ],
    &[
        member("delete", r"delet(?:e|es|ed|ing)"),
        member("remove", r"remov(?:e|es|ed|ing)"),
    ],
    &[
        member("run", r"run(?:s|ning)?|ran"),
        member("execute", r"execut(?:e|es|ed|ing)"),
        member("invoke", r"invok(?:e|es|ed|ing)"),
        member("launch", r"launch(?:es|ed|ing)?"),
    ],
    &[
        member("show", r"show(?:s|ed|ing|n)?"),
        member("display", r"display(?:s|ed|ing)?"),
    ],
    // the vocabulary rule owns "utilize" and "leverage"
    &[
        member("use", r"us(?:e|es|ed|ing)"),
        member("employ", r"employ(?:s|ed|ing)?"),
    ],
    &[
        member("fast", r"fast"),
        member("quick", r"quick(?:ly)?"),
        member("rapid", r"rapid(?:ly)?"),
        member("speedy", r"speedy"),
    ],
    &[
        member("start", r"start(?:s|ed|ing)?"),
        member("begin", r"begin(?:s|ning)?|began|begun"),
        member("commence", r"commenc(?:e|es|ed|ing)"),
        member("initiate", r"initiat(?:e|es|ed|ing)"),
    ],
    &[
        member("create", r"creat(?:e|es|ed|ing)"),
        member("generate", r"generat(?:e|es|ed|ing)"),
        member("produce", r"produc(?:e|es|ed|ing)"),
    ],
    &[
        member("change", r"chang(?:e|es|ed|ing)"),
        member("modify", r"modif(?:y|ies|ied|ying)"),
        member("alter", r"alter(?:s|ed|ing)?"),
        member("adjust", r"adjust(?:s|ed|ing)?"),
    ],
];

// agil omitted: ASCII boundary also matched fragil
pub(super) const SETS_PT_BR: &[Set] = &[
    &[
        member("verificar", r"verific(?:ar|a|am|ou|ando|ado|ada)"),
        member("validar", r"valid(?:ar|a|am|ou|ando|ado|ada)"),
        member("conferir", r"confer(?:ir|e|em|iu|indo|ido|ida)"),
        member("checar", r"chec(?:ar|a|am|ou|ando|ado|ada)"),
    ],
    &[
        member("configuração", r"configura[çc](?:[ãa]o|[õo]es)"),
        member("ajustes", r"ajustes?"),
        member("definições", r"defini[çc][õo]es"),
    ],
    &[
        member("excluir", r"exclu(?:ir|i|em|iu|indo|[íi]do|[íi]da)"),
        member("remover", r"remov(?:er|e|em|eu|endo|ido|ida)"),
        member("apagar", r"apag(?:ar|a|am|ou|ando|ado|ada)"),
        member("deletar", r"delet(?:ar|a|am|ou|ando|ado|ada)"),
    ],
    &[
        member("executar", r"execut(?:ar|a|am|ou|ando|ado|ada)"),
        // bare a/ada would match roda and rodada
        member("rodar", r"rod(?:ar|am|ou|ando|ado)"),
        member("invocar", r"invoc(?:ar|a|am|ou|ando|ado|ada)"),
        member("disparar", r"dispar(?:ar|a|am|ou|ando|ado|ada)"),
    ],
    &[
        member("rápido", r"r[áa]pid[oa]s?"),
        member("veloz", r"veloz(?:es)?"),
    ],
];

// spelled out, so a lookup replaces 46 regexes
struct Lexicon {
    by_opening: Vec<Vec<Entry>>,
}

struct Entry {
    word: String,
    set: usize,
    member: usize,
}

const OPENINGS: usize = 1 << 12;

static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    let mut by_opening: Vec<Vec<Entry>> = Vec::new();
    by_opening.resize_with(OPENINGS, Vec::new);
    for (set, members) in SETS.iter().chain(SETS_PT_BR).enumerate() {
        for (member, Member { pattern, .. }) in members.iter().enumerate() {
            for word in spellings(pattern) {
                by_opening[opening(&word)].push(Entry { word, set, member });
            }
        }
    }
    Lexicon { by_opening }
});

pub(super) fn spellings(pattern: &str) -> Vec<String> {
    let hir = regex_syntax::parse(pattern).unwrap();
    let all = Extractor::new().extract(&hir);
    assert!(all.is_exact(), "{pattern} is not a finite word list");
    let literals = all.literals().unwrap().iter();
    literals
        .map(|l| String::from_utf8(l.as_bytes().to_vec()).unwrap())
        .collect()
}

// one bucket for every letter case
fn opening(word: &str) -> usize {
    match word.as_bytes().first_chunk::<3>() {
        Some(bytes) if bytes.is_ascii() => {
            let [a, b, c] = bytes.map(|b| usize::from(b.to_ascii_lowercase()));
            (a ^ b << 3 ^ c << 5) % OPENINGS
        }
        _ => 0,
    }
}

impl Lexicon {
    fn members(&self, word: &str) -> Vec<(usize, usize, usize)> {
        let bucket = &self.by_opening[opening(word)];
        if bucket.is_empty() {
            return Vec::new();
        }
        let folded = (!word.is_ascii()).then(|| word.to_lowercase());
        let folded = folded.as_deref().unwrap_or(word);
        let found = bucket
            .iter()
            .filter(|e| e.word.eq_ignore_ascii_case(folded));
        found.map(|e| (0, e.set, e.member)).collect()
    }
}

// fold to ASCII, break ASCII word boundaries
const FOLDING_LETTERS: [char; 2] = ['\u{17F}', '\u{212A}'];

static MEMBER_REGEXES: LazyLock<Vec<(usize, usize, Regex)>> = LazyLock::new(|| {
    let sets = SETS.iter().chain(SETS_PT_BR).enumerate();
    sets.flat_map(|(s, set)| {
        set.iter()
            .enumerate()
            .map(move |(m, member)| (s, m, member))
    })
    .map(|(s, m, Member { pattern, .. })| {
        let re = Regex::new(&format!(r"(?i)(?-u:\b)(?:{pattern})(?-u:\b)")).unwrap();
        (s, m, re)
    })
    .collect()
});

// (offset in word, set, member)
pub(super) fn members_in(word: &str) -> Vec<(usize, usize, usize)> {
    if word.is_ascii() || !word.contains(FOLDING_LETTERS) {
        return LEXICON.members(word);
    }
    let mut found = Vec::new();
    for (set, member, re) in MEMBER_REGEXES.iter() {
        for m in re.find_iter(word) {
            let touches_letter = word[..m.start()].ends_with(char::is_alphabetic)
                || word[m.end()..].starts_with(char::is_alphabetic);
            if !touches_letter {
                found.push((m.start(), *set, *member));
            }
        }
    }
    found.sort_unstable();
    found
}
