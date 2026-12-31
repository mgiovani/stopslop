mod args;
mod rules_table;
mod update_notice;

pub use args::{Cli, Format};

use crate::baseline::Baseline;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, Tier};
use crate::imports_data::DepIndex;
use crate::{custom, engine, git, groups, output, walk};
use rules_table::render_rules;
use std::collections::HashSet;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use update_notice::update_notice;

// uncapped -j can spawn enough threads to freeze
const MAX_THREADS_PER_CORE: usize = 4;

fn effective_threads(requested: usize, available: usize) -> usize {
    if requested == 0 {
        return 0;
    }
    requested.min(available.max(1) * MAX_THREADS_PER_CORE)
}

fn capped_threads(requested: usize) -> usize {
    let available = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1);
    let threads = effective_threads(requested, available);
    if threads != requested {
        eprintln!(
            "stopslop: warning: -j {requested} exceeds {available} cores x {MAX_THREADS_PER_CORE}; \
             using {threads} threads instead"
        );
    }
    threads
}

pub fn run(cli: Cli) -> anyhow::Result<i32> {
    let started = std::time::Instant::now();
    if cli.help_config {
        print!("{}", crate::config::REFERENCE);
        return Ok(0);
    }
    let config = Config::discover(cli.config.as_deref(), cli.no_config)?;
    let cwd = std::env::current_dir()?;
    let base = config.glob_dir.as_deref().unwrap_or(&cwd);
    let custom_rules = custom::load(&config.custom_rule)?;
    let natlangs = config.natlangs()?;
    // parse before the walk so typos fail early
    let fail_on = parse_fail_on(cli.fail_on_tier.as_ref().or(config.fail_on_tier.as_ref()))?;

    let check_imports = cli.check_imports || config.check_imports;
    let select = flag_or_config(&cli.select, &config.select);
    let custom_codes: Vec<&'static str> =
        custom_rules.iter().map(custom::CustomRule::code).collect();
    let enabled = engine::resolve_enabled(
        select,
        &[&config.extend_select[..], &cli.extend_select].concat(),
        flag_or_config(&cli.ignore, &config.ignore),
        &[&config.extend_ignore[..], &cli.extend_ignore].concat(),
        &custom_codes,
        check_imports,
    );
    if cli.list_rules {
        print!("{}", render_rules(&custom_rules, &enabled));
        return Ok(0);
    }
    // an empty selection would exit 0 like clean
    if !select.is_empty() && enabled.is_empty() {
        anyhow::bail!(
            "--select matched no rule code (patterns: {})",
            select.join(", ")
        );
    }

    let default_paths = [PathBuf::from(".")];
    let paths = if cli.paths.is_empty() {
        &default_paths
    } else {
        &cli.paths[..]
    };
    let deps = check_imports.then(|| DepIndex::discover_from(paths, &config.exclude, &cwd, base));
    let settings = engine::Settings {
        enabled,
        deps,
        custom_rules,
        natlangs,
    };
    let (diags, stats) = lint(&cli, &config.exclude, &settings, paths, base)?;
    // before baseline, so ignored findings are not recorded
    let diags = apply_per_file_ignores(diags, &config.per_file_ignores, &cwd, base)?;

    if let Some(path) = &cli.write_baseline {
        let n = Baseline::write(path, &diags)?;
        eprintln!("stopslop: recorded {n} findings in {}", path.display());
        return Ok(0);
    }
    let configured_baseline = config.baseline.filter(|p| !p.as_os_str().is_empty());
    let diags = match cli.baseline.as_ref().or(configured_baseline.as_ref()) {
        Some(path) => Baseline::load(path)?.filter(diags),
        None => diags,
    };

    let panicked = stats.panicked;
    let stats = cli.stats.then(|| stats.with_wall(started.elapsed()));
    report(cli.format, &diags, &settings, stats.as_ref())?;
    if panicked > 0 {
        eprintln!("stopslop: {panicked} file(s) skipped after a rule panicked");
    }
    Ok(exit_code(&diags, fail_on, panicked))
}

fn parse_fail_on(tier: Option<&String>) -> anyhow::Result<Tier> {
    tier.map_or(Ok(Tier::A), |s| {
        Tier::parse(s).ok_or_else(|| {
            anyhow::anyhow!("invalid fail-on-tier {s:?}, expected \"A\", \"B\" or \"C\"")
        })
    })
}

fn flag_or_config<'a>(flag: &'a [String], config: &'a [String]) -> &'a [String] {
    if flag.is_empty() {
        config
    } else {
        flag
    }
}

fn lint(
    cli: &Cli,
    exclude: &[String],
    settings: &engine::Settings,
    paths: &[PathBuf],
    base: &Path,
) -> anyhow::Result<(Vec<Diagnostic>, walk::Stats)> {
    let scope = if cli.staged {
        Some(git::Scope::Staged)
    } else if cli.changed {
        Some(git::Scope::Changed)
    } else {
        cli.since.clone().map(git::Scope::Since)
    };
    let threads = capped_threads(cli.threads);
    let Some(scope) = scope else {
        return walk::lint_paths_from(paths, exclude, settings, threads, base);
    };
    let files = git::changed_files(Path::new("."), &scope, paths)?;
    let staged = matches!(scope, git::Scope::Staged);
    let index = git::StagedFiles::new(Path::new("."));
    let read = |p: &Path| {
        if staged {
            index.read(p)
        } else {
            std::fs::read(p)
        }
    };
    walk::lint_files_from(&files, exclude, settings, read, base)
}

fn report(
    format: Format,
    diags: &[Diagnostic],
    settings: &engine::Settings,
    stats: Option<&walk::Stats>,
) -> anyhow::Result<()> {
    emit_buffered(
        format,
        diags,
        &settings.enabled,
        stats,
        std::io::stdout().lock(),
    )?;
    if let (Some(s), Format::Text | Format::Markdown) = (stats, format) {
        eprint!("{}", output::render_stats(s, diags));
    }
    if matches!(format, Format::Text) {
        update_notice();
    }
    Ok(())
}

// stdout alone flushes at every newline
fn emit_buffered(
    format: Format,
    diags: &[Diagnostic],
    enabled: &HashSet<&str>,
    stats: Option<&walk::Stats>,
    out: impl Write,
) -> std::io::Result<()> {
    let mut w = BufWriter::new(out);
    output::emit(format, diags, enabled, stats, &mut w)?;
    w.flush()
}

fn exit_code(diags: &[Diagnostic], fail_on: Tier, panicked: u64) -> i32 {
    if panicked > 0 {
        2
    } else if diags.iter().any(|d| d.tier.at_least_as_severe_as(fail_on)) {
        1
    } else {
        0
    }
}

fn apply_per_file_ignores(
    diags: Vec<Diagnostic>,
    per_file_ignores: &std::collections::BTreeMap<String, Vec<String>>,
    cwd: &Path,
    base: &Path,
) -> anyhow::Result<Vec<Diagnostic>> {
    if per_file_ignores.is_empty() {
        return Ok(diags);
    }
    let mut compiled = Vec::with_capacity(per_file_ignores.len());
    for (glob_pat, codes) in per_file_ignores {
        let glob = globset::Glob::new(crate::paths::strip_dot_slash(glob_pat))
            .map_err(|e| anyhow::anyhow!("per-file-ignores {glob_pat:?}: invalid glob: {e}"))?;
        compiled.push((glob.compile_matcher(), groups::expand(codes)));
    }
    Ok(diags
        .into_iter()
        .filter(|d| {
            let path = crate::paths::glob_path(cwd, base, Path::new(&d.path));
            !compiled
                .iter()
                .any(|(g, codes)| g.is_match(&path) && codes.iter().any(|c| c == d.code))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::args::{Cli, Format};
    use super::rules_table::render_rules;
    use super::*;
    use crate::diagnostic::Tier;
    use std::collections::BTreeMap;

    struct FullDisk;

    impl Write for FullDisk {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::StorageFull.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_failed_write_is_an_error_not_a_silent_success() {
        let diags = [diag("SLOP017", "a.md")];
        let written = emit_buffered(Format::Text, &diags, &HashSet::new(), None, FullDisk);
        assert!(written.is_err());
    }

    fn diag(code: &'static str, path: &str) -> Diagnostic {
        Diagnostic {
            code,
            name: "test",
            tier: Tier::A,
            path: path.to_string(),
            line: 1,
            col: 1,
            message: "test".into(),
            fix: None,
        }
    }

    fn diag_at(tier: Tier) -> Diagnostic {
        Diagnostic {
            tier,
            ..diag("SLOP017", "a.md")
        }
    }

    #[test]
    fn fail_on_tier_a_ignores_tier_b_findings() {
        assert_eq!(exit_code(&[diag_at(Tier::B)], Tier::A, 0), 0);
        assert_eq!(exit_code(&[diag_at(Tier::A)], Tier::A, 0), 1);
    }

    #[test]
    fn fail_on_tier_b_gates_on_any_finding() {
        assert_eq!(exit_code(&[diag_at(Tier::B)], Tier::B, 0), 1);
        assert_eq!(exit_code(&[diag_at(Tier::A)], Tier::B, 0), 1);
        assert_eq!(exit_code(&[], Tier::B, 0), 0);
    }

    #[test]
    fn a_panicked_file_exits_2_whatever_the_findings_say() {
        assert_eq!(exit_code(&[], Tier::A, 1), 2);
        assert_eq!(exit_code(&[diag_at(Tier::A)], Tier::A, 1), 2);
        assert_eq!(exit_code(&[diag_at(Tier::A)], Tier::A, 0), 1);
    }

    #[test]
    fn tier_c_findings_gate_only_under_fail_on_tier_c() {
        assert_eq!(exit_code(&[diag_at(Tier::C)], Tier::A, 0), 0);
        assert_eq!(exit_code(&[diag_at(Tier::C)], Tier::B, 0), 0);
        assert_eq!(exit_code(&[diag_at(Tier::C)], Tier::C, 0), 1);
        assert_eq!(exit_code(&[diag_at(Tier::A)], Tier::C, 0), 1);
    }

    #[test]
    fn per_file_ignores_matches_glob_and_leaves_other_paths_alone() {
        let mut ignores = BTreeMap::new();
        ignores.insert("docs/**".to_string(), vec!["SLOP036".to_string()]);
        let diags = vec![diag("SLOP036", "docs/a.md"), diag("SLOP036", "src/a.md")];
        let kept = apply_per_file_ignores(diags, &ignores, Path::new("/"), Path::new("/")).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].path, "src/a.md");
    }

    #[test]
    fn per_file_ignores_value_list_accepts_group_names() {
        let mut ignores = BTreeMap::new();
        ignores.insert("docs/**".to_string(), vec!["rhetoric".to_string()]);
        let diags = vec![diag("SLOP036", "docs/a.md")];
        let kept = apply_per_file_ignores(diags, &ignores, Path::new("/"), Path::new("/")).unwrap();
        assert!(kept.is_empty());
    }

    #[test]
    fn per_file_ignores_glob_ignores_dot_slash_on_either_side() {
        for (glob, path, cwd) in [
            ("docs/**", "./docs/a.md", "/"),
            ("./docs/**", "docs/a.md", "/"),
            ("./docs/**", "./docs/a.md", "/"),
            ("docs/**", "docs/a.md", "/"),
            ("docs/**", "a.md", "/docs"),
            ("docs/**", "../docs/a.md", "/src"),
        ] {
            let mut ignores = BTreeMap::new();
            ignores.insert(glob.to_string(), vec!["SLOP036".to_string()]);
            let kept = apply_per_file_ignores(
                vec![diag("SLOP036", path)],
                &ignores,
                Path::new(cwd),
                Path::new("/"),
            )
            .unwrap();
            assert!(kept.is_empty(), "glob {glob:?} should match path {path:?}");
        }
    }

    #[test]
    fn per_file_ignores_invalid_glob_is_a_config_error() {
        let mut ignores = BTreeMap::new();
        ignores.insert("[".to_string(), vec!["SLOP036".to_string()]);
        let err =
            apply_per_file_ignores(vec![], &ignores, Path::new("/"), Path::new("/")).unwrap_err();
        assert!(err.to_string().contains("invalid glob"));
    }

    #[test]
    fn render_rules_active_column_follows_the_resolved_set() {
        let enabled = HashSet::from(["SLOP010"]);
        let table = render_rules(&[], &enabled);
        let row = |code: &str| table.lines().find(|l| l.starts_with(code)).unwrap();
        assert!(
            row("SLOP010").contains(" off      on "),
            "{}",
            row("SLOP010")
        );
        assert!(
            row("SLOP001").contains(" on       off "),
            "{}",
            row("SLOP001")
        );
    }

    #[test]
    fn effective_threads_zero_stays_auto() {
        assert_eq!(effective_threads(0, 8), 0);
        assert_eq!(effective_threads(0, 1), 0);
    }

    #[test]
    fn effective_threads_passes_through_a_request_at_or_under_the_cap() {
        assert_eq!(effective_threads(2, 8), 2);
        assert_eq!(effective_threads(32, 8), 32); // exactly at the cap (8 * 4)
    }

    #[test]
    fn effective_threads_clamps_an_absurd_request() {
        assert_eq!(effective_threads(100_000, 8), 32);
    }

    #[test]
    fn effective_threads_clamps_relative_to_a_single_core() {
        assert_eq!(effective_threads(4, 1), 4);
        assert_eq!(effective_threads(5, 1), 4);
    }

    fn default_cli(paths: Vec<PathBuf>) -> Cli {
        Cli {
            paths,
            staged: false,
            changed: false,
            since: None,
            format: Format::Text,
            select: Vec::new(),
            extend_select: Vec::new(),
            ignore: Vec::new(),
            extend_ignore: Vec::new(),
            list_rules: false,
            help_config: false,
            baseline: None,
            write_baseline: None,
            check_imports: false,
            config: None,
            no_config: true,
            fail_on_tier: None,
            stats: false,
            threads: 0,
        }
    }

    fn fixture_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("slop.md"),
            "The figures were pulled from turn0search0 directly.\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("clean.md"),
            "This release requires v2+1 of the client SDK or newer.\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn run_default_exits_1_on_a_tier_a_finding() {
        let dir = fixture_dir();
        let cli = default_cli(vec![dir.path().to_path_buf()]);
        assert_eq!(run(cli).unwrap(), 1);
    }

    #[test]
    fn run_select_of_a_rule_that_does_not_fire_exits_0() {
        let dir = fixture_dir();
        let mut cli = default_cli(vec![dir.path().to_path_buf()]);
        cli.select = vec!["SLOP004".to_string()];
        assert_eq!(run(cli).unwrap(), 0);
    }

    #[test]
    fn run_ignore_of_the_firing_rule_exits_0() {
        let dir = fixture_dir();
        let mut cli = default_cli(vec![dir.path().to_path_buf()]);
        cli.ignore = vec!["SLOP012".to_string()];
        assert_eq!(run(cli).unwrap(), 0);
    }

    #[test]
    fn run_write_baseline_then_baseline_filters_the_recorded_finding() {
        let dir = fixture_dir();
        let baseline_path = dir.path().join("baseline.json");

        let mut write_cli = default_cli(vec![dir.path().to_path_buf()]);
        write_cli.write_baseline = Some(baseline_path.clone());
        assert_eq!(run(write_cli).unwrap(), 0);

        let mut second_cli = default_cli(vec![dir.path().to_path_buf()]);
        second_cli.baseline = Some(baseline_path);
        assert_eq!(run(second_cli).unwrap(), 0);
    }

    #[test]
    fn run_format_json_exit_code_matches_text() {
        let dir = fixture_dir();
        let mut cli = default_cli(vec![dir.path().to_path_buf()]);
        cli.format = Format::Json;
        assert_eq!(run(cli).unwrap(), 1);
    }

    #[test]
    fn a_flag_replaces_the_config_list() {
        let (flag, config) = (["A".to_string()], ["B".to_string()]);
        assert_eq!(flag_or_config(&flag, &config), flag);
        assert_eq!(flag_or_config(&[], &config), config);
    }

    #[test]
    fn a_baseline_flag_wins_and_an_empty_config_baseline_is_ignored() {
        let dir = fixture_dir();
        let config_path = dir.path().join("stopslop.toml");
        let cli = |baseline: &str| {
            std::fs::write(&config_path, format!("baseline = {baseline:?}\n")).unwrap();
            let mut cli = default_cli(vec![dir.path().to_path_buf()]);
            cli.config = Some(config_path.clone());
            cli.no_config = false;
            cli
        };
        assert_eq!(run(cli("")).unwrap(), 1);
        assert!(run(cli("missing.json")).is_err());

        let recorded = dir.path().join("baseline.json");
        let mut write = cli("");
        write.write_baseline = Some(recorded.clone());
        run(write).unwrap();
        let mut flagged = cli("missing.json");
        flagged.baseline = Some(recorded);
        assert_eq!(run(flagged).unwrap(), 0);
    }

    #[test]
    fn run_no_config_bypasses_an_explicit_config_file() {
        let dir = fixture_dir();
        let config_path = dir.path().join("stopslop.toml");
        std::fs::write(&config_path, "ignore = [\"SLOP012\"]\n").unwrap();

        let mut cli = default_cli(vec![dir.path().to_path_buf()]);
        cli.config = Some(config_path);
        cli.no_config = true;
        assert_eq!(run(cli).unwrap(), 1);
    }

    #[test]
    fn run_select_matching_no_rule_code_is_an_error() {
        let dir = fixture_dir();
        let mut cli = default_cli(vec![dir.path().to_path_buf()]);
        cli.select = vec!["SLOP999".to_string()];
        assert!(run(cli).is_err());
    }

    #[test]
    fn run_help_config_exits_zero() {
        let mut cli = default_cli(Vec::new());
        cli.help_config = true;
        assert_eq!(run(cli).unwrap(), 0);
    }

    #[test]
    fn long_help_points_at_config_only_features() {
        use clap::CommandFactory;
        let help = Cli::command().render_long_help().to_string();
        assert!(
            help.contains("custom") && help.contains("--help-config"),
            "{help}"
        );
    }

    #[test]
    fn format_and_check_imports_carry_help_text() {
        use clap::CommandFactory;
        let cmd = Cli::command();
        for name in ["format", "check_imports"] {
            let arg = cmd.get_arguments().find(|a| a.get_id() == name).unwrap();
            assert!(
                arg.get_help().is_some_and(|h| !h.to_string().is_empty()),
                "{name}"
            );
        }
    }
}
