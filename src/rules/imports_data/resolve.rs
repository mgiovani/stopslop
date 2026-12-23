use super::builtins::{NODE_BUILTINS, PY_ALIASES, PY_STDLIB, RUST_BUILTINS};
use super::manifests::pep503;
use super::DepIndex;

// --- resolution (used by imports.rs) ---

// Python puts the importer's directory on sys.path
pub fn python_resolved(idx: &DepIndex, dir: &str, raw_name: &str) -> bool {
    if PY_STDLIB.contains(raw_name) {
        return true;
    }
    if idx
        .python_local
        .get(crate::paths::strip_dot_slash(dir))
        .is_some_and(|m| m.contains(raw_name))
    {
        return true;
    }
    if let Some(&pkg) = PY_ALIASES.get(raw_name) {
        if pkg == "google-cloud" {
            return idx.python.iter().any(|d| d.starts_with("google-"));
        }
        return idx.python.contains(&pep503(pkg));
    }
    idx.python.contains(&pep503(raw_name))
}

pub fn ts_package_name(raw_path: &str) -> String {
    if let Some(rest) = raw_path.strip_prefix('@') {
        let name = rest.split('/').next().unwrap_or("");
        return format!("@{name}/{}", rest.split('/').nth(1).unwrap_or(""))
            .trim_end_matches('/')
            .to_string();
    }
    raw_path.split('/').next().unwrap_or(raw_path).to_string()
}

pub fn ts_resolved(idx: &DepIndex, raw_path: &str) -> bool {
    if raw_path.starts_with('.') {
        return true; // relative import, always valid
    }
    if idx
        .ts_path_aliases
        .iter()
        .any(|a| raw_path == a || raw_path.starts_with(&format!("{a}/")))
    {
        return true; // tsconfig path alias -> local, not a package
    }
    let stripped = raw_path.strip_prefix("node:").unwrap_or(raw_path);
    let first = stripped.split('/').next().unwrap_or(stripped);
    if NODE_BUILTINS.contains(first) {
        return true;
    }
    idx.ts.contains(&ts_package_name(raw_path))
}

pub fn go_resolved(idx: &DepIndex, path: &str) -> bool {
    let first = path.split('/').next().unwrap_or(path);
    if !first.contains('.') {
        return true; // first-segment-no-dot heuristic: stdlib
    }
    idx.go
        .iter()
        .any(|d| path == d || path.starts_with(&format!("{d}/")))
}

pub fn rust_resolved(idx: &DepIndex, name: &str) -> bool {
    RUST_BUILTINS.contains(&name) || idx.rust.contains(name)
}
