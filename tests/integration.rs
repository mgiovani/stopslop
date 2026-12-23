use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use stopslop::{lint_file, resolve_enabled, Lang, Settings, ALL_NATLANGS};

const LANG_DIRS: &[&str] = &[
    "typescript",
    "python",
    "go",
    "rust",
    "markdown",
    "html",
    "css",
];

fn enabled_for(path: &Path) -> HashSet<&'static str> {
    let opinionated = path.components().any(|c| c.as_os_str() == "opinionated");
    let prefix = if opinionated { "OPN" } else { "SLOP" };
    resolve_enabled(&[prefix.to_string()], &[], &[], &[], &[], false)
}

fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn parse_markers(source: &str) -> HashSet<(usize, String)> {
    let code_re = Regex::new(r"(?:SLOP|OPN)\d+").unwrap();
    let expect_line_re = Regex::new(r"expect-line:\s*(\d+)\s+((?:SLOP|OPN)\d+)").unwrap();
    let mut expected = HashSet::new();

    for (idx, line) in source.lines().enumerate() {
        let line_no = idx + 1;
        if let Some(pos) = line.find("expect:") {
            for m in code_re.find_iter(&line[pos..]) {
                expected.insert((line_no, m.as_str().to_string()));
            }
        }
    }
    for caps in expect_line_re.captures_iter(source) {
        let line_no: usize = caps[1].parse().unwrap();
        expected.insert((line_no, caps[2].to_string()));
    }
    expected
}

#[test]
fn fixtures_match_markers() {
    let root = fixtures_root();

    let mut checked = 0;
    for lang_dir in LANG_DIRS {
        let dir = root.join(lang_dir);
        let mut files = Vec::new();
        collect_files(&dir, &mut files);
        for path in files {
            let Some(lang) = Lang::from_path(&path) else {
                continue;
            };
            let settings = Settings {
                enabled: enabled_for(&path),
                deps: None,
                custom_rules: Vec::new(),
                natlangs: ALL_NATLANGS.to_vec(),
            };
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
            let display = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");

            let actual: HashSet<(usize, String)> =
                lint_file(display.clone(), &source, lang, &settings)
                    .into_iter()
                    .map(|d| (d.line, d.code.to_string()))
                    .collect();
            let expected = parse_markers(&source);

            assert_eq!(actual, expected, "mismatch for {display}");
            checked += 1;
        }
    }
    let _ = checked;
}

// image rules are covered in tests/image_fixtures/
const UNEXERCISED_LANGS: &[(&str, Lang)] = &[
    ("SLOP046", Lang::Image),
    ("SLOP047", Lang::Image),
    ("SLOP048", Lang::Image),
    ("SLOP049", Lang::Image),
];

// HTML masks differently, so needs its own witness
fn family(lang: Lang) -> Lang {
    match lang {
        Lang::Tsx => Lang::Ts,
        Lang::Html => Lang::Html,
        l if l.is_prose() => Lang::Md,
        l => l,
    }
}

#[test]
fn every_declared_lang_has_a_fixture_witness() {
    let root = fixtures_root();

    let mut witnessed: HashSet<(String, Lang)> = HashSet::new();
    for lang_dir in LANG_DIRS {
        let dir = root.join(lang_dir);
        let mut files = Vec::new();
        collect_files(&dir, &mut files);
        for path in files {
            let Some(lang) = Lang::from_path(&path) else {
                continue;
            };
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
            for (_, code) in parse_markers(&source) {
                witnessed.insert((code, family(lang)));
            }
        }
    }

    let selected = ["SLOP".to_string(), "OPN".to_string()];
    let enabled = resolve_enabled(&selected, &[], &[], &[], &[], false);

    let mut missing = Vec::new();
    for rule in stopslop::registry::RULES {
        // SLOP010 is covered by imports.rs unit tests
        if !enabled.contains(rule.code) {
            continue;
        }
        for &lang in rule.langs {
            let witnessed_here = witnessed.contains(&(rule.code.to_string(), family(lang)));
            let excepted = UNEXERCISED_LANGS.contains(&(rule.code, lang));
            if !witnessed_here && !excepted {
                missing.push(format!(
                    "{} declares {lang:?} but no fixture under tests/fixtures/ exercises it; \
                     add a slop_* fixture or list it in UNEXERCISED_LANGS",
                    rule.code
                ));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));

    for &(code, lang) in UNEXERCISED_LANGS {
        let rule = stopslop::registry::RULES
            .iter()
            .find(|r| r.code == code)
            .unwrap_or_else(|| panic!("UNEXERCISED_LANGS lists unknown rule {code}"));
        assert!(
            rule.langs.contains(&lang),
            "{code} does not declare {lang:?}; drop the UNEXERCISED_LANGS entry"
        );
        assert!(
            !witnessed.contains(&(code.to_string(), family(lang))),
            "{code} is exercised for {lang:?}; drop the UNEXERCISED_LANGS entry"
        );
    }
}
