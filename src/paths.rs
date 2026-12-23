use std::path::{Component, Path, PathBuf};

/// Display paths carry a `./` prefix when the scan target was spelled `.` (the default) but not
/// when it was spelled `docs`, so the same `docs/**` glob would match under one invocation and
/// silently match nothing under the other. Strip both the glob and the path before matching so a
/// glob means the same thing however the scan was invoked.
pub fn strip_dot_slash(p: &str) -> &str {
    p.strip_prefix("./").unwrap_or(p)
}

pub fn is_test_path(display_path: &str) -> bool {
    let p = display_path.replace('\\', "/");
    const DIRS: &[&str] = &[
        "tests",
        "test",
        "__tests__",
        "testdata",
        "fixtures",
        "fixture",
        "mocks",
        "mock",
        "examples",
        "example",
        "vendor",
        "node_modules",
        "generated",
    ];
    if p.split('/').any(|seg| DIRS.contains(&seg)) {
        return true;
    }
    let name = p.rsplit('/').next().unwrap_or("");
    name.starts_with("test_")
        || name == "conftest.py"
        || name.ends_with("_test.go")
        || name.ends_with("_test.py")
        || name.ends_with(".test.ts")
        || name.ends_with(".test.tsx")
        || name.ends_with(".spec.ts")
        || name.ends_with(".spec.tsx")
        || name.ends_with(".pyi")
        || name.ends_with(".pb.go")
        || name.ends_with("_pb2.py")
        || name.ends_with(".min.js")
}

/// The path a project glob is matched against: relative to `base`, or as spelled when it lies
/// outside, so a directory name above the project can never match an exclude.
pub(crate) fn glob_path(cwd: &Path, base: &Path, path: &Path) -> PathBuf {
    let mut absolute = PathBuf::new();
    for part in cwd.join(path).components() {
        if part == Component::ParentDir {
            absolute.pop();
        } else {
            absolute.push(part);
        }
    }
    if let Ok(relative) = absolute.strip_prefix(base) {
        return relative.to_path_buf();
    }
    // `base` is canonical, so a path spelled through a symlink (`/tmp` on macOS) needs resolving.
    absolute
        .parent()
        .zip(absolute.file_name())
        .and_then(|(dir, name)| Some(dir.canonicalize().ok()?.join(name)))
        .and_then(|real| Some(real.strip_prefix(base).ok()?.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from(strip_dot_slash(&path.to_string_lossy())))
}

#[cfg(test)]
mod glob_path_tests {
    use super::glob_path;
    use std::path::Path;

    #[test]
    fn outside_paths_keep_their_spelling() {
        let (cwd, base) = (Path::new("/work/app"), Path::new("/work/app"));
        for path in ["../ext/e.md", "/elsewhere/build/e.md"] {
            assert_eq!(glob_path(cwd, base, Path::new(path)), Path::new(path));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_spelling_resolves_inside_the_base() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap().join("real");
        std::fs::create_dir_all(base.join("docs")).unwrap();
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&base, &link).unwrap();
        assert_eq!(
            glob_path(&base, &base, &link.join("docs/a.md")),
            Path::new("docs/a.md")
        );
    }
}
