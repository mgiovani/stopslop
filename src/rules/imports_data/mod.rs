mod builtins;
mod manifests;
mod resolve;

pub use manifests::pep723_deps;
pub use resolve::{go_resolved, python_resolved, rust_resolved, ts_package_name, ts_resolved};

use manifests::{
    parse_cargo_toml, parse_go_mod, parse_package_json, parse_pyproject, parse_requirements,
    parse_tsconfig,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct DepIndex {
    pub ts: HashSet<String>, // package.json dependency names (bare + @scope/pkg)
    pub ts_path_aliases: HashSet<String>, // tsconfig.json compilerOptions.paths keys, "/*" stripped
    pub python: HashSet<String>, // PEP503-normalized declared package names
    pub go: HashSet<String>, // go.mod module path + require entries
    pub rust: HashSet<String>, // Cargo.toml dep keys + own package name, '-'->'_'
    pub python_local: HashMap<String, HashSet<String>>, // dir -> sibling `*.py` stems and packages
}

impl DepIndex {
    pub fn discover(roots: &[PathBuf], exclude: &[String]) -> DepIndex {
        Self::discover_from(roots, exclude, Path::new(""), Path::new(""))
    }

    pub(crate) fn discover_from(
        roots: &[PathBuf],
        exclude: &[String],
        cwd: &Path,
        base: &Path,
    ) -> DepIndex {
        let mut excluded = globset::GlobSetBuilder::new();
        for glob in exclude {
            if let Ok(g) = globset::Glob::new(crate::paths::strip_dot_slash(glob)) {
                excluded.add(g);
            }
        }
        let excluded = excluded
            .build()
            .unwrap_or_else(|_| globset::GlobSet::empty());
        let mut manifests = Vec::new();
        let mut idx = DepIndex::default();
        for root in roots {
            find_manifests(
                root,
                &|p| excluded.is_match(crate::paths::glob_path(cwd, base, p)),
                &mut manifests,
                &mut idx.python_local,
            );
        }
        for path in manifests {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            match path.file_name().and_then(|n| n.to_str()).unwrap_or("") {
                "pyproject.toml" => idx.python.extend(parse_pyproject(&text)),
                "requirements.txt" => idx.python.extend(parse_requirements(&text)),
                "package.json" => idx.ts.extend(parse_package_json(&text)),
                "tsconfig.json" => idx.ts_path_aliases.extend(parse_tsconfig(&text)),
                "go.mod" => idx.go.extend(parse_go_mod(&text)),
                "Cargo.toml" => idx.rust.extend(parse_cargo_toml(&text)),
                _ => {}
            }
        }
        idx
    }

    pub fn empty() -> Self {
        DepIndex::default()
    }
}

const SKIP_DIRS: &[&str] = &["node_modules", "target", ".git", "vendor"];
const MANIFEST_NAMES: &[&str] = &[
    "pyproject.toml",
    "requirements.txt",
    "package.json",
    "tsconfig.json",
    "go.mod",
    "Cargo.toml",
];

fn local_key(dir: &Path) -> String {
    crate::paths::strip_dot_slash(&dir.to_string_lossy()).to_string()
}

fn note_python_module(
    dir: &Path,
    entry: &std::fs::DirEntry,
    is_dir: bool,
    local: &mut HashMap<String, HashSet<String>>,
) {
    let path = entry.path();
    let module = if is_dir {
        path.join("__init__.py").is_file().then(|| path.file_name())
    } else if path.extension().is_some_and(|e| e == "py") {
        Some(path.file_stem())
    } else {
        None
    };
    if let Some(module) = module.flatten().and_then(|m| m.to_str()) {
        local
            .entry(local_key(dir))
            .or_default()
            .insert(module.to_string());
    }
}

fn record_siblings(dir: &Path, local: &mut HashMap<String, HashSet<String>>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if let Ok(ft) = entry.file_type() {
            note_python_module(dir, &entry, ft.is_dir(), local);
        }
    }
}

fn find_manifests(
    root: &Path,
    excluded: &impl Fn(&Path) -> bool,
    out: &mut Vec<PathBuf>,
    local: &mut HashMap<String, HashSet<String>>,
) {
    if root.is_file() {
        record_siblings(root.parent().unwrap_or(Path::new(".")), local);
        if is_manifest_name(root) && !excluded(root) {
            out.push(root.to_path_buf());
        }
        // file roots climb, else dep index is empty
        for dir in root.ancestors().skip(1) {
            for name in MANIFEST_NAMES {
                let p = dir.join(name);
                if p.is_file() && !excluded(&p) {
                    out.push(p);
                }
            }
            if dir.join(".git").exists() {
                break; // manifests above repo root belong to others
            }
        }
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    // file_type avoids stat; symlinked dirs stay unfollowed
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        note_python_module(root, &entry, file_type.is_dir(), local);
        let name = entry.file_name();
        // non-UTF-8 directories can still hold manifests
        let name = name.to_str();
        if file_type.is_dir() {
            if name.is_some_and(|n| SKIP_DIRS.contains(&n)) {
                continue;
            }
            find_manifests(&entry.path(), excluded, out, local);
        } else if name.is_some_and(|n| MANIFEST_NAMES.contains(&n)) && !excluded(&entry.path()) {
            out.push(entry.path());
        }
    }
}

fn is_manifest_name(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| MANIFEST_NAMES.contains(&n))
}

#[cfg(test)]
mod tests {
    use super::manifests::{
        parse_cargo_toml, parse_go_mod, parse_package_json, parse_pyproject, parse_requirements,
        parse_tsconfig, pep503, pep723_deps,
    };
    use super::resolve::python_resolved;
    use super::*;

    #[test]
    fn pyproject_parses_pep508_specifiers() {
        let text = r#"
[project]
name = "x"
dependencies = [
    "requests>=2.28.0",
    "click[extra]>=8.0",
    "numpy;python_version>='3.9'",
]
"#;
        let deps = parse_pyproject(text);
        assert_eq!(
            deps,
            HashSet::from(["requests".into(), "click".into(), "numpy".into()])
        );
    }

    #[test]
    fn pyproject_optional_dependencies_are_declared() {
        let text = "[project.optional-dependencies]\ndev = [\"Py_Test>=8\"]\ndocs = [\"sphinx\"]\n";
        assert_eq!(
            parse_pyproject(text),
            HashSet::from(["py-test".into(), "sphinx".into()])
        );
    }

    #[test]
    fn requirements_txt_parses_lines() {
        let text = "requests==2.28.0\nclick>=8.0,<9.0\nDjango[postgres]\n# a comment\n-r other.txt\ngit+https://github.com/user/repo.git@v1.0#egg=mylib\n";
        let deps = parse_requirements(text);
        assert_eq!(
            deps,
            HashSet::from([
                "requests".into(),
                "click".into(),
                "django".into(),
                "mylib".into()
            ])
        );
    }

    #[test]
    fn package_json_collects_all_dep_fields() {
        let text = r#"{"dependencies":{"react":"^18.0.0"},"devDependencies":{"typescript":"^5.0.0"},
            "peerDependencies":{"react-dom":">=16.0"},"optionalDependencies":{"sqlite3":"^5.1.0"}}"#;
        let deps = parse_package_json(text);
        assert_eq!(
            deps,
            HashSet::from([
                "react".into(),
                "typescript".into(),
                "react-dom".into(),
                "sqlite3".into()
            ])
        );
    }

    #[test]
    fn tsconfig_extracts_path_alias_prefixes() {
        let text =
            r#"{"compilerOptions":{"paths":{"@app/*":["src/*"],"utils/*":["src/utils/*"]}}}"#;
        let aliases = parse_tsconfig(text);
        assert_eq!(aliases, HashSet::from(["@app".into(), "utils".into()]));
    }

    #[test]
    fn go_mod_parses_module_and_require_block() {
        let text = "module github.com/user/project\n\ngo 1.21\n\nrequire (\n\tgithub.com/foo/bar v1.2.3\n\tgolang.org/x/tools v0.10.0 // indirect\n)\n";
        let deps = parse_go_mod(text);
        assert_eq!(
            deps,
            HashSet::from([
                "github.com/user/project".into(),
                "github.com/foo/bar".into(),
                "golang.org/x/tools".into()
            ])
        );
    }

    #[test]
    fn go_mod_parses_single_line_require() {
        let text = "module m\n\nrequire github.com/foo/bar v1.2.3\n";
        let deps = parse_go_mod(text);
        assert_eq!(
            deps,
            HashSet::from(["m".into(), "github.com/foo/bar".into()])
        );
    }

    #[test]
    fn cargo_toml_normalizes_hyphens_and_collects_all_sections() {
        let text = r#"
[package]
name = "my-app"

[dependencies]
serde-json = "1.0"

[dev-dependencies]
proptest = "1.0"

[target.'cfg(windows)'.dependencies]
winapi = "0.3"

[workspace.dependencies]
log = { version = "0.4" }
"#;
        let deps = parse_cargo_toml(text);
        assert_eq!(
            deps,
            HashSet::from([
                "my_app".into(),
                "serde_json".into(),
                "proptest".into(),
                "winapi".into(),
                "log".into()
            ])
        );
    }

    #[test]
    fn pep503_normalization_examples() {
        assert_eq!(pep503("Scikit-Learn"), "scikit-learn");
        assert_eq!(pep503("scikit_learn"), "scikit-learn");
        assert_eq!(pep503("scikit-learn"), "scikit-learn");
    }

    #[test]
    fn discover_walks_temp_dir_and_merges_manifests() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Cargo.toml"),
            "[package]\nname = \"app\"\n\n[dependencies]\nserde = \"1.0\"\n",
        )
        .unwrap();
        let sub = tmp.path().join("src");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(
            sub.join("pyproject.toml"),
            "[project]\ndependencies = [\"requests\"]\n",
        )
        .unwrap();

        let idx = DepIndex::discover(&[tmp.path().to_path_buf()], &[]);
        assert!(idx.rust.contains("app"));
        assert!(idx.rust.contains("serde"));
        assert!(idx.python.contains("requests"));
        assert!(idx.go.is_empty());
    }

    #[test]
    fn discover_climbs_to_the_manifest_when_the_root_is_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(".git"), "").unwrap();
        std::fs::write(
            tmp.path().join("package.json"),
            r#"{"dependencies":{"react":"^18"}}"#,
        )
        .unwrap();
        let sub = tmp.path().join("src");
        std::fs::create_dir(&sub).unwrap();
        let file = sub.join("a.ts");
        std::fs::write(&file, "import x from 'react';\n").unwrap();

        let idx = DepIndex::discover(&[file], &[]);
        assert!(idx.ts.contains("react"));
    }

    #[test]
    fn discover_descends_subdirs_skips_vendor_dirs_and_follows_symlinked_manifests() {
        let tmp = tempfile::tempdir().unwrap();
        let nested = tmp.path().join("crates/inner");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("Cargo.toml"), "[dependencies]\nserde = \"1\"\n").unwrap();

        let skipped = tmp.path().join("node_modules/pkg");
        std::fs::create_dir_all(&skipped).unwrap();
        std::fs::write(
            skipped.join("package.json"),
            r#"{"dependencies":{"left-pad":"1"}}"#,
        )
        .unwrap();

        let real = tmp.path().join("elsewhere.json");
        std::fs::write(&real, r#"{"dependencies":{"react":"18"}}"#).unwrap();
        std::os::unix::fs::symlink(&real, tmp.path().join("package.json")).unwrap();

        let idx = DepIndex::discover(&[tmp.path().to_path_buf()], &[]);
        assert!(idx.rust.contains("serde"), "must descend into crates/inner");
        assert!(
            idx.ts.contains("react"),
            "a symlinked manifest still counts"
        );
        assert!(!idx.ts.contains("left-pad"), "node_modules stays skipped");
    }

    #[test]
    fn discover_empty_dir_yields_empty_index() {
        let tmp = tempfile::tempdir().unwrap();
        let idx = DepIndex::discover(&[tmp.path().to_path_buf()], &[]);
        assert!(
            idx.python.is_empty() && idx.ts.is_empty() && idx.go.is_empty() && idx.rust.is_empty()
        );
    }

    #[test]
    fn stdlib_covers_tomllib_zoneinfo_graphlib() {
        let idx = DepIndex::default();
        for m in ["tomllib", "zoneinfo", "graphlib"] {
            assert!(python_resolved(&idx, "", m), "{m}");
        }
    }

    #[test]
    fn pep723_block_yields_normalized_dependency_names() {
        let src = "#!/usr/bin/env python\n# /// script\n# requires-python = \">=3.10\"\n# dependencies = [\"Anthropic>=1\", \"my_pkg\"]\n# ///\nimport x\n";
        assert_eq!(
            pep723_deps(src),
            HashSet::from(["anthropic".into(), "my-pkg".into()])
        );
        assert!(pep723_deps("import x\n").is_empty());
        assert!(pep723_deps("# /// script\nimport x\n").is_empty());
    }

    #[test]
    fn discover_records_sibling_python_modules_per_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let pkg = tmp.path().join("tools/helpers");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("__init__.py"), "").unwrap();
        std::fs::write(tmp.path().join("tools/util.py"), "").unwrap();
        std::fs::create_dir(tmp.path().join("tools/data")).unwrap();

        let idx = DepIndex::default();
        let found = DepIndex::discover(&[tmp.path().to_path_buf()], &[]);
        let dir = tmp.path().join("tools").to_string_lossy().into_owned();
        assert!(python_resolved(
            &DepIndex {
                python_local: found.python_local.clone(),
                ..idx.clone()
            },
            &dir,
            "util"
        ));
        assert!(python_resolved(
            &DepIndex {
                python_local: found.python_local.clone(),
                ..idx.clone()
            },
            &dir,
            "helpers"
        ));
        assert!(!python_resolved(
            &DepIndex {
                python_local: found.python_local.clone(),
                ..idx.clone()
            },
            &dir,
            "data"
        ));
        assert!(!python_resolved(&found, "elsewhere", "util"));
    }

    #[test]
    fn discover_skips_manifests_matching_an_exclude_glob() {
        let tmp = tempfile::tempdir().unwrap();
        let fixtures = tmp.path().join("fixtures");
        std::fs::create_dir(&fixtures).unwrap();
        std::fs::write(
            fixtures.join("pyproject.toml"),
            "[project]\ndependencies = [\"requests\"]\n",
        )
        .unwrap();
        std::fs::write(tmp.path().join("requirements.txt"), "click\n").unwrap();

        let glob = format!("{}/fixtures/**", tmp.path().display());
        let idx = DepIndex::discover(&[tmp.path().to_path_buf()], &[glob]);
        assert!(idx.python.contains("click"));
        assert!(!idx.python.contains("requests"));
    }
}
