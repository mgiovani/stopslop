use std::collections::HashSet;

// --- normalization ---

pub(super) fn pep503(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c == '_' || c == '.' { '-' } else { c })
        .collect()
}

// --- Python: pyproject.toml / requirements.txt ---

fn extract_pep508_name(spec: &str) -> Option<String> {
    let end = spec
        .find(|c: char| "[;<>=!@ ".contains(c))
        .unwrap_or(spec.len());
    let name = spec[..end].trim();
    (!name.is_empty()).then(|| name.to_string())
}

pub fn pep723_deps(source: &str) -> HashSet<String> {
    let mut body = String::new();
    let mut inside = false;
    for line in source.lines() {
        if !inside {
            inside = line.trim_end() == "# /// script";
        } else if line.trim_end() == "# ///" {
            break;
        } else if let Some(rest) = line.strip_prefix('#') {
            body.push_str(rest.strip_prefix(' ').unwrap_or(rest));
            body.push('\n');
        } else {
            return HashSet::new();
        }
    }
    let Ok(doc) = body.parse::<toml::Value>() else {
        return HashSet::new();
    };
    doc.get("dependencies")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|d| d.as_str().and_then(extract_pep508_name))
        .map(|n| pep503(&n))
        .collect()
}

pub(super) fn parse_pyproject(text: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(doc) = text.parse::<toml::Value>() else {
        return set;
    };
    let project = doc.get("project");
    if let Some(deps) = project
        .and_then(|p| p.get("dependencies"))
        .and_then(|v| v.as_array())
    {
        for d in deps {
            if let Some(name) = d.as_str().and_then(extract_pep508_name) {
                set.insert(pep503(&name));
            }
        }
    }
    if let Some(groups) = project
        .and_then(|p| p.get("optional-dependencies"))
        .and_then(|v| v.as_table())
    {
        for arr in groups.values().filter_map(|v| v.as_array()) {
            for d in arr {
                if let Some(name) = d.as_str().and_then(extract_pep508_name) {
                    set.insert(pep503(&name));
                }
            }
        }
    }
    set
}

pub(super) fn parse_requirements(text: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
            continue;
        }
        if let Some(idx) = line.find("#egg=") {
            if let Some(name) = extract_pep508_name(&line[idx + 5..]) {
                set.insert(pep503(&name));
            }
            continue;
        }
        if line.contains("://") {
            continue;
        }
        if let Some(name) = extract_pep508_name(line) {
            set.insert(pep503(&name));
        }
    }
    set
}

// --- Node/TS: package.json / tsconfig.json ---

pub(super) fn parse_package_json(text: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return set;
    };
    for field in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ] {
        if let Some(obj) = v.get(field).and_then(|x| x.as_object()) {
            set.extend(obj.keys().cloned());
        }
    }
    set
}

pub(super) fn parse_tsconfig(text: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return set;
    };
    if let Some(paths) = v
        .get("compilerOptions")
        .and_then(|c| c.get("paths"))
        .and_then(|p| p.as_object())
    {
        for k in paths.keys() {
            let alias = k.trim_end_matches("/*").trim_end_matches('*');
            if !alias.is_empty() {
                set.insert(alias.to_string());
            }
        }
    }
    set
}

// --- Go: go.mod ---

fn go_mod_require_path(line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with("//") {
        return None;
    }
    line.split_whitespace().next().map(|s| s.to_string())
}

// replace directives ignored until they false-positive
pub(super) fn parse_go_mod(text: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let mut in_require_block = false;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if let Some(rest) = line.strip_prefix("module ") {
            set.insert(rest.trim().to_string());
            continue;
        }
        if line.starts_with("require (") {
            in_require_block = true;
            continue;
        }
        if in_require_block {
            if line.starts_with(')') {
                in_require_block = false;
            } else if let Some(p) = go_mod_require_path(line) {
                set.insert(p);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("require ") {
            if let Some(p) = go_mod_require_path(rest) {
                set.insert(p);
            }
        }
    }
    set
}

// --- Rust: Cargo.toml ---

fn add_dep_table_keys(table: Option<&toml::Value>, out: &mut HashSet<String>) {
    if let Some(t) = table.and_then(|v| v.as_table()) {
        out.extend(t.keys().map(|k| k.replace('-', "_")));
    }
}

pub(super) fn parse_cargo_toml(text: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(doc) = text.parse::<toml::Value>() else {
        return set;
    };
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        add_dep_table_keys(doc.get(section), &mut set);
    }
    if let Some(ws) = doc.get("workspace") {
        add_dep_table_keys(ws.get("dependencies"), &mut set);
    }
    if let Some(target) = doc.get("target").and_then(|v| v.as_table()) {
        for cfg_table in target.values() {
            for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
                add_dep_table_keys(cfg_table.get(section), &mut set);
            }
        }
    }
    if let Some(name) = doc
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(|v| v.as_str())
    {
        set.insert(name.replace('-', "_"));
    }
    set
}
