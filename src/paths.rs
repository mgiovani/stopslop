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
        || name.rsplit_once('.').is_some_and(|(stem, ext)| {
            matches!(ext, "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs")
                && (stem.ends_with(".test") || stem.ends_with(".spec"))
        })
        || name.ends_with(".pyi")
        || name.ends_with(".pb.go")
        || name.ends_with("_pb2.py")
        || name.ends_with(".min.js")
}

#[cfg(test)]
mod tests {
    use super::is_test_path;

    #[test]
    fn recognizes_javascript_test_and_spec_files() {
        for ext in ["js", "jsx", "mjs", "cjs"] {
            assert!(is_test_path(&format!("src/form.test.{ext}")));
            assert!(is_test_path(&format!("src/form.spec.{ext}")));
            assert!(!is_test_path(&format!("src/form.{ext}")));
        }
    }
}
