use std::{fs, path::Path};

use stopslop::{lint_file, resolve_enabled, Lang, Settings, ALL_NATLANGS};

#[test]
fn javascript_extensions_match_typescript_fixtures() {
    let settings = Settings {
        enabled: resolve_enabled(&["SLOP".to_owned()], &[], &[], &[], &[], false),
        deps: None,
        custom_rules: Vec::new(),
        natlangs: ALL_NATLANGS.to_vec(),
    };
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript");
    let mut checked = [0, 0];
    for entry in fs::read_dir(fixtures).unwrap() {
        let path = entry.unwrap().path();
        let (index, extensions): (_, &[&str]) = match path.extension().and_then(|e| e.to_str()) {
            Some("ts") => (0, &["js", "mjs", "cjs"]),
            Some("tsx") => (1, &["jsx", "js"]),
            _ => continue,
        };
        let source = fs::read_to_string(&path).unwrap();
        let findings = |p: &Path| {
            let lang = Lang::from_path(p).unwrap_or_else(|| panic!("unsupported {}", p.display()));
            lint_file(p.display().to_string(), &source, lang, &settings)
                .into_iter()
                .map(|d| (d.line, d.code.to_string()))
                .collect::<Vec<_>>()
        };
        let expected = findings(&path);
        for extension in extensions {
            let twin = path.with_extension(extension);
            assert_eq!(findings(&twin), expected, "{}", twin.display());
        }
        checked[index] += 1;
    }
    assert!(checked.into_iter().all(|count| count > 0));
}
