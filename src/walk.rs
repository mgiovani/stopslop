use crate::{diagnostic::Diagnostic, engine, engine::Settings, lang::Lang};
use ignore::{overrides::Override, overrides::OverrideBuilder, WalkBuilder, WalkState};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Debug, Default, Clone, Copy, serde::Serialize)]
pub struct Stats {
    pub files: u64,
    pub skipped: u64,
    /// Files whose lint panicked and was skipped. Non-zero makes the run exit non-zero however
    /// clean the findings look, so a crashed rule can never read as a passing lint.
    pub panicked: u64,
    pub lines: u64,
    pub wall_secs: f64,
    pub lines_per_sec: u64,
}

impl Stats {
    pub fn with_wall(mut self, wall: std::time::Duration) -> Self {
        self.wall_secs = wall.as_secs_f64();
        self.lines_per_sec = if self.wall_secs > 0.0 {
            (self.lines as f64 / self.wall_secs) as u64
        } else {
            0
        };
        self
    }
}

/// Per-file body shared by `lint_paths` (parallel walk) and `lint_files` (fixed list).
#[derive(Default)]
struct Accumulator {
    diags: Mutex<Vec<Diagnostic>>,
    // Atomics, not the diags Mutex: the walk is parallel and one relaxed add per file is cheaper
    // than taking the diag lock that already runs per file.
    files: AtomicU64,
    skipped: AtomicU64,
    panicked: AtomicU64,
    lines: AtomicU64,
}

/// A file this size is generated, vendored, or a data blob that got a source extension, not
/// something anyone reads a review comment about. The 20 MB stress input lints in ~1.7 s, so
/// this leaves ordinary large documents alone and only catches the pathological ones (issue
/// #21, H2). A documented constant rather than a flag: nobody has asked to tune it.
const MAX_FILE_BYTES: u64 = 64 << 20;

fn over_size_limit(bytes: usize) -> bool {
    bytes as u64 > MAX_FILE_BYTES
}

/// Runs one file's lint so a panicking rule costs that file instead of the run. Without this a
/// panic unwinds out of the walker's closure, aborts every other worker, and poisons the
/// diagnostics `Mutex`, so a whole scan is lost to one bad rule on one bad input.
///
/// The caller reports the file and counts it in `Stats::panicked`, which makes the run exit
/// non-zero: a crashed rule must never read as a clean lint (issue #21, H1).
fn isolated<T>(lint: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(lint)).ok()
}

impl Accumulator {
    fn lint(
        &self,
        path: &Path,
        cwd: &Path,
        settings: &Settings,
        read: impl FnOnce(&Path) -> std::io::Result<Vec<u8>>,
    ) {
        let lang = match Lang::from_path(path) {
            Some(l) => l,
            None => {
                self.skipped.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };
        let bytes = match read(path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("stopslop: skipping {}: {e}", path.display());
                self.skipped.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };
        if over_size_limit(bytes.len()) {
            eprintln!(
                "stopslop: skipping {}: {} MB is over the {} MB limit",
                path.display(),
                bytes.len() as u64 / (1 << 20),
                MAX_FILE_BYTES / (1 << 20)
            );
            self.skipped.fetch_add(1, Ordering::Relaxed);
            return;
        }
        if lang.is_image() {
            self.lint_image(path, cwd, &bytes, settings);
            return;
        }
        let source = match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => {
                eprintln!("stopslop: skipping {}: not valid UTF-8", path.display());
                self.skipped.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };
        self.files.fetch_add(1, Ordering::Relaxed);
        self.lines
            .fetch_add(source.lines().count() as u64, Ordering::Relaxed);
        let display = display_path(path, cwd);
        match isolated(move || engine::lint_file(display, &source, lang, settings)) {
            Some(mut found) => self.diags.lock().unwrap().append(&mut found),
            None => {
                eprintln!(
                    "stopslop: a rule panicked on {}; skipping the file",
                    path.display()
                );
                self.panicked.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// `None` from `engine::lint_image` is "these bytes are no container format we know", which
    /// is a skip, not a clean file. Images have no lines, so `self.lines` is left alone rather
    /// than faked.
    fn lint_image(&self, path: &Path, cwd: &Path, bytes: &[u8], settings: &Settings) {
        let display = display_path(path, cwd);
        match isolated(|| engine::lint_image(display, bytes, settings)) {
            Some(Some(mut found)) => {
                self.files.fetch_add(1, Ordering::Relaxed);
                self.diags.lock().unwrap().append(&mut found);
            }
            Some(None) => {
                eprintln!(
                    "stopslop: skipping {}: not a PNG, JPEG, or WebP",
                    path.display()
                );
                self.skipped.fetch_add(1, Ordering::Relaxed);
            }
            None => {
                eprintln!(
                    "stopslop: a rule panicked on {}; skipping the file",
                    path.display()
                );
                self.panicked.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn finish(self) -> (Vec<Diagnostic>, Stats) {
        let mut diags = self.diags.into_inner().unwrap();
        diags.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let stats = Stats {
            files: self.files.into_inner(),
            skipped: self.skipped.into_inner(),
            panicked: self.panicked.into_inner(),
            lines: self.lines.into_inner(),
            ..Default::default()
        };
        (diags, stats)
    }
}

/// `[glob]` -> negated-glob override matching config `exclude` entries, shared by both entry
/// points so config excludes apply the same way to a walked root or a git-selected file list.
fn exclude_override(cwd: &Path, exclude: &[String]) -> anyhow::Result<Option<Override>> {
    if exclude.is_empty() {
        return Ok(None);
    }
    let mut ov = OverrideBuilder::new(cwd);
    for glob in exclude {
        // Gitignore syntax anchors on a leading `/`; a bare `a.md` would match at any depth.
        let anchored = glob.strip_prefix('.').filter(|g| g.starts_with('/'));
        ov.add(&format!("!{}", anchored.unwrap_or(glob)))?;
    }
    Ok(Some(ov.build()?))
}

fn excluded(ov: &Override, path: &Path, directory: bool) -> bool {
    // An absolute path is outside the project, where a parent's name says nothing about it.
    let depth = if path.is_absolute() { 1 } else { usize::MAX };
    path.ancestors()
        .take(depth)
        .enumerate()
        .any(|(i, p)| ov.matched(p, directory || i > 0).is_ignore())
}

pub fn lint_paths(
    roots: &[PathBuf],
    exclude: &[String],
    settings: &Settings,
    threads: usize,
) -> anyhow::Result<(Vec<Diagnostic>, Stats)> {
    lint_paths_from(roots, exclude, settings, threads, &std::env::current_dir()?)
}

pub(crate) fn lint_paths_from(
    roots: &[PathBuf],
    exclude: &[String],
    settings: &Settings,
    threads: usize,
    base: &Path,
) -> anyhow::Result<(Vec<Diagnostic>, Stats)> {
    let cwd = std::env::current_dir()?;
    for root in roots {
        if !root.exists() {
            anyhow::bail!("path not found: {}", root.display());
        }
    }
    let overrides = exclude_override(Path::new("."), exclude)?;
    // Dedup roots (canonicalized) so passing the same path twice doesn't double-report.
    let mut seen = std::collections::HashSet::new();
    let roots: Vec<&PathBuf> = roots
        .iter()
        .filter(|r| {
            !overrides
                .as_ref()
                .is_some_and(|ov| excluded(ov, &crate::paths::glob_path(&cwd, base, r), r.is_dir()))
        })
        .filter(|r| seen.insert(r.canonicalize().unwrap_or_else(|_| (*r).clone())))
        .collect();
    let Some((first, rest)) = roots.split_first() else {
        // Every root was excluded, or a library caller passed none.
        return Ok((Vec::new(), Stats::default()));
    };
    let mut builder = WalkBuilder::new(first);
    for root in rest {
        builder.add(root);
    }
    builder.hidden(false).git_ignore(true).parents(true);
    builder.threads(threads);
    if let Some(ov) = overrides {
        let cwd = cwd.clone();
        let base = base.to_path_buf();
        builder.filter_entry(move |entry| {
            let path = crate::paths::glob_path(&cwd, &base, entry.path());
            !ov.matched(&path, entry.file_type().is_some_and(|t| t.is_dir()))
                .is_ignore()
        });
    }

    let acc = Accumulator::default();
    builder.build_parallel().run(|| {
        Box::new(|entry| {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => return WalkState::Continue,
            };
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                return WalkState::Continue;
            }
            acc.lint(entry.path(), &cwd, settings, |p| std::fs::read(p));
            WalkState::Continue
        })
    });

    Ok(acc.finish())
}

/// Sequential entry point over a fixed file list (from `git::changed_files`), rather than a
/// walked directory tree. A diff-sized file list is small; `lint_paths` above is the parallel
/// shape to copy if a pre-commit ever needs to lint thousands of files at once.
pub fn lint_files(
    files: &[PathBuf],
    exclude: &[String],
    settings: &Settings,
    read: impl Fn(&Path) -> std::io::Result<Vec<u8>>,
) -> anyhow::Result<(Vec<Diagnostic>, Stats)> {
    lint_files_from(files, exclude, settings, read, &std::env::current_dir()?)
}

pub(crate) fn lint_files_from(
    files: &[PathBuf],
    exclude: &[String],
    settings: &Settings,
    read: impl Fn(&Path) -> std::io::Result<Vec<u8>>,
    base: &Path,
) -> anyhow::Result<(Vec<Diagnostic>, Stats)> {
    let cwd = std::env::current_dir()?;
    let ov = exclude_override(Path::new("."), exclude)?;
    let acc = Accumulator::default();
    for path in files {
        // Config `exclude` globs keep applying to git-selected files, same as a walked root.
        if ov
            .as_ref()
            .is_some_and(|ov| excluded(ov, &crate::paths::glob_path(&cwd, base, path), false))
        {
            continue;
        }
        acc.lint(path, &cwd, settings, &read);
    }
    Ok(acc.finish())
}

fn display_path(path: &std::path::Path, cwd: &std::path::Path) -> String {
    let rel = path.strip_prefix(cwd).unwrap_or(path);
    rel.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::resolve_enabled;

    /// Passing the same root twice must not duplicate findings.
    #[test]
    fn duplicate_root_does_not_duplicate_findings() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go");
        let settings = Settings {
            enabled: resolve_enabled(&[], &[], &[], &[], &[], false),
            deps: None,
            custom_rules: Vec::new(),
            natlangs: crate::lang::ALL_NATLANGS.to_vec(),
        };
        let once = lint_paths(std::slice::from_ref(&dir), &[], &settings, 0)
            .unwrap()
            .0;
        let twice = lint_paths(&[dir.clone(), dir], &[], &settings, 0)
            .unwrap()
            .0;
        assert!(!once.is_empty(), "fixture dir should produce findings");
        assert_eq!(
            once.len(),
            twice.len(),
            "duplicate root must not duplicate findings"
        );
    }

    /// Recursively collects `.go` files under `dir`, mirroring what the `ignore` walk should see
    /// (the fixture dir isn't gitignored) so the test has an independent expected count.
    fn go_files(dir: &std::path::Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.extend(go_files(&path));
            } else if path.extension().is_some_and(|e| e == "go") {
                out.push(path);
            }
        }
        out
    }

    /// A panicking rule must cost its file and nothing else. The default hook still prints the
    /// panic, which is the point -- the run reports it and keeps going.
    #[test]
    fn isolated_turns_a_panic_into_none_and_passes_a_value_through() {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let caught = isolated(|| -> i32 { panic!("a rule blew up") });
        std::panic::set_hook(hook);
        assert_eq!(caught, None);
        assert_eq!(isolated(|| 7), Some(7));
    }

    /// The limit is a ceiling, not a target: a file exactly at it still gets linted.
    #[test]
    fn size_limit_is_exclusive_at_the_boundary() {
        assert!(!over_size_limit(MAX_FILE_BYTES as usize));
        assert!(over_size_limit(MAX_FILE_BYTES as usize + 1));
    }

    #[test]
    fn with_wall_computes_rate_and_reports_zero_for_zero_duration() {
        let stats = Stats {
            lines: 100,
            ..Default::default()
        };
        assert_eq!(
            stats
                .with_wall(std::time::Duration::from_millis(500))
                .lines_per_sec,
            200
        );
        assert_eq!(stats.with_wall(std::time::Duration::ZERO).lines_per_sec, 0);
    }

    #[test]
    fn stats_count_linted_and_skipped_files() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go");
        let settings = Settings {
            enabled: resolve_enabled(&[], &[], &[], &[], &[], false),
            deps: None,
            custom_rules: Vec::new(),
            natlangs: crate::lang::ALL_NATLANGS.to_vec(),
        };
        let (_, stats) = lint_paths(std::slice::from_ref(&dir), &[], &settings, 0).unwrap();

        let expected = go_files(&dir);
        let expected_lines: u64 = expected
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap().lines().count() as u64)
            .sum();

        assert_eq!(stats.files, expected.len() as u64);
        assert!(stats.skipped >= 1, "the fixture dir's .gitkeep has no Lang");
        assert_eq!(stats.lines, expected_lines);
        assert!(stats.lines > 0);
    }

    fn go_settings() -> Settings {
        Settings {
            enabled: resolve_enabled(&[], &[], &[], &[], &[], false),
            deps: None,
            custom_rules: Vec::new(),
            natlangs: crate::lang::ALL_NATLANGS.to_vec(),
        }
    }

    #[test]
    fn lint_paths_with_no_roots_returns_empty_result_instead_of_panicking() {
        let settings = go_settings();
        let (diags, stats) = lint_paths(&[], &[], &settings, 0).unwrap();
        assert!(diags.is_empty());
        assert_eq!(stats.files, 0);
    }

    /// `-j 1` and `-j 4` must find the same diagnostics on the same tree; only wall time should
    /// differ. Both sides go through `Accumulator::finish`'s sort, so a plain equality check is
    /// enough -- the explicit re-sort here just makes that guarantee visible at the call site.
    #[test]
    fn threads_1_and_4_produce_identical_diagnostics() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go");
        let settings = go_settings();
        let (mut one, _) = lint_paths(std::slice::from_ref(&dir), &[], &settings, 1).unwrap();
        let (mut four, _) = lint_paths(std::slice::from_ref(&dir), &[], &settings, 4).unwrap();
        one.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        four.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        assert!(!one.is_empty(), "fixture dir should produce findings");
        assert_eq!(format!("{one:?}"), format!("{four:?}"));
    }

    #[test]
    fn lint_files_matches_lint_paths() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go");
        let settings = go_settings();
        let files = go_files(&dir);

        let (from_files, _) = lint_files(&files, &[], &settings, |p| std::fs::read(p)).unwrap();
        let (from_paths, _) = lint_paths(std::slice::from_ref(&dir), &[], &settings, 0).unwrap();

        assert!(
            !from_paths.is_empty(),
            "fixture dir should produce findings"
        );
        // Diagnostic has no PartialEq; comparing Debug output is equivalent and avoids adding one
        // just for this test.
        assert_eq!(format!("{from_files:?}"), format!("{from_paths:?}"));
    }

    #[test]
    fn lint_files_applies_exclude() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go");
        let settings = go_settings();
        let files = go_files(&dir);

        let (diags, stats) = lint_files(&files, &["**/*.go".to_string()], &settings, |p| {
            std::fs::read(p)
        })
        .unwrap();

        assert!(diags.is_empty());
        assert_eq!(stats.files, 0);
    }

    #[test]
    fn config_excludes_apply_to_walked_explicit_and_git_selected_files() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let dir = base.join("go");
        let files = go_files(&dir);
        assert!(!files.is_empty());
        let settings = go_settings();
        let globs = ["./go/**".to_owned()];
        for root in [&dir, &files[0]] {
            let (_, stats) =
                lint_paths_from(std::slice::from_ref(root), &globs, &settings, 1, &base).unwrap();
            assert_eq!(stats.files, 0);
        }
        let (_, stats) = lint_files_from(
            &files,
            &globs,
            &settings,
            |_| panic!("excluded file was read"),
            &base,
        )
        .unwrap();
        assert_eq!(stats.files, 0);
    }

    #[test]
    fn excludes_ignore_directories_above_the_project_and_anchor_dot_slash() {
        let hit = |glob: &str, path: &str| {
            let ov = exclude_override(Path::new("."), &[glob.to_owned()]).unwrap();
            excluded(&ov.unwrap(), Path::new(path), false)
        };
        assert!(!hit("build", "/ci/build/app/a.md"));
        assert!(hit("build", "app/build/a.md"));
        assert!(hit("./a.md", "a.md"));
        assert!(!hit("./a.md", "docs/a.md"));
        assert!(hit("../ext/**", "../ext/a.md"));
    }

    #[test]
    fn lint_files_read_error_is_skipped_not_failed() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go");
        let settings = go_settings();
        let files = go_files(&dir);

        let (diags, stats) = lint_files(&files, &[], &settings, |_| {
            Err(std::io::Error::other("boom"))
        })
        .unwrap();

        assert!(diags.is_empty());
        assert_eq!(stats.skipped, files.len() as u64);
    }

    /// Table-free CRC-32 (poly 0xEDB88320), bit by bit -- same algorithm `src/image.rs`'s own
    /// unit tests use, so this builds a byte-valid PNG the real walk can read off disk.
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &b in bytes {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        crc ^ 0xFFFF_FFFF
    }

    fn png_with_a1111_parameters() -> Vec<u8> {
        const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        let mut keyword_and_value = b"parameters".to_vec();
        keyword_and_value.push(0);
        keyword_and_value
            .extend_from_slice(b"a photo of a cat, steps: 20, sampler: Euler a, cfg scale: 7");
        let mut out = PNG_SIGNATURE.to_vec();
        for (chunk_type, data) in [("tEXt", keyword_and_value.as_slice()), ("IEND", &[])] {
            let type_bytes = chunk_type.as_bytes();
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(type_bytes);
            out.extend_from_slice(data);
            let mut crc_input = type_bytes.to_vec();
            crc_input.extend_from_slice(data);
            out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
        }
        out
    }

    fn image_settings() -> Settings {
        Settings {
            enabled: resolve_enabled(&["SLOP046".to_string()], &[], &[], &[], &[], false),
            deps: None,
            custom_rules: Vec::new(),
            natlangs: crate::lang::ALL_NATLANGS.to_vec(),
        }
    }

    /// F: a real, parseable image with metadata must produce the expected finding and count as a
    /// linted file, through the actual walk (`tests/image_fixtures.rs` calls `lint_image`
    /// directly and never exercises this path).
    #[test]
    fn walk_lints_a_real_png_on_disk_and_finds_slop046() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a1111.png"), png_with_a1111_parameters()).unwrap();

        let (diags, stats) =
            lint_paths(&[dir.path().to_path_buf()], &[], &image_settings(), 0).unwrap();

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SLOP046");
        assert_eq!(stats.files, 1);
        assert_eq!(stats.skipped, 0);
    }

    /// F: a `.png` whose bytes match no image magic must count as skipped, not as a silently
    /// clean linted file, matching how a non-UTF-8 text file is already counted.
    #[test]
    fn walk_skips_a_png_named_file_with_non_image_bytes_without_panicking() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("not-really-a-png.png"), b"just some text").unwrap();

        let (diags, stats) =
            lint_paths(&[dir.path().to_path_buf()], &[], &image_settings(), 0).unwrap();

        assert!(diags.is_empty());
        assert_eq!(stats.files, 0);
        assert_eq!(stats.skipped, 1);
    }
}
