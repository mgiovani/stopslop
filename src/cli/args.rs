use crate::baseline;
use clap::{Parser, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "stopslop",
    version,
    about = "Like Ruff, but for AI slop.",
    after_help = "Config: stopslop.toml (nearest ancestor, else ~/.config/stopslop/); --help-config prints every key.\n\
House policy: --extend-select opinionated bans docstrings, long comments and long files; ALL skips it.\n\
Custom rules: [[custom-rule]] phrase or file rules; no AST checks.\n\
Suppress: `ai-slop-ignore[-file][: CODES|group]` in a comment.\n\
Exit codes: 0 clean, 1 findings at or above fail-on-tier (Tier A default), 2 error.\n\
Docs: https://github.com/mgiovani/stopslop/blob/main/docs/README.md"
)]
pub struct Cli {
    #[arg(help = "Paths to scan (default: current directory)")]
    pub paths: Vec<PathBuf>,
    #[arg(
        help = "Lint only files staged in the git index, reading their staged content rather than the working tree, so a partially staged file is checked as it will be committed"
    )]
    #[arg(long, group = "git_scope")]
    pub staged: bool,
    #[arg(
        help = "Lint only tracked files with staged or unstaged changes against HEAD. Untracked files are not included"
    )]
    #[arg(long, group = "git_scope")]
    pub changed: bool,
    #[arg(
        help = "Lint only files changed since the merge base with REF, e.g. `--since origin/main` on a PR"
    )]
    #[arg(long, value_name = "REF", group = "git_scope")]
    pub since: Option<String>,
    #[arg(help = "Output format: text, json, sarif or markdown")]
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
    #[arg(
        help = "Only run these rule codes/prefixes/groups (resets defaults). Comma-separated or repeated"
    )]
    #[arg(long, value_delimiter = ',')]
    pub select: Vec<String>,
    #[arg(
        help = "Adds these rule codes/prefixes/groups on top of the resolved select set (unioned with the config's `extend-select`, never replaces it)"
    )]
    #[arg(long, value_delimiter = ',')]
    pub extend_select: Vec<String>,
    #[arg(
        help = "Subtract these rule codes/prefixes/groups (replaces the config's `ignore`; use --extend-ignore to add to it instead). Comma-separated or repeated"
    )]
    #[arg(long, value_delimiter = ',')]
    pub ignore: Vec<String>,
    #[arg(
        help = "Subtracts these rule codes/prefixes/groups last, after select/extend-select (unioned with the config's `extend-ignore`)"
    )]
    #[arg(long, value_delimiter = ',')]
    pub extend_ignore: Vec<String>,
    #[arg(help = "Print every rule with its group and tier, then exit")]
    #[arg(long)]
    pub list_rules: bool,
    #[arg(help = "Print an annotated stopslop.toml covering every key, then exit")]
    #[arg(long)]
    pub help_config: bool,
    #[arg(
        help = "Subtract findings recorded in a baseline file, so only new findings are reported. Bare `--baseline` uses `.stopslop-baseline.json`; `--baseline=PATH` picks another file"
    )]
    // without require_equals, --baseline eats the scan path
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = baseline::DEFAULT_PATH)]
    pub baseline: Option<PathBuf>,
    #[arg(
        help = "Record the current findings as the baseline and exit 0. Same `=PATH` form as --baseline"
    )]
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = baseline::DEFAULT_PATH)]
    pub write_baseline: Option<PathBuf>,
    #[arg(
        help = "Enable SLOP010: read dependency manifests (pyproject.toml, requirements.txt, package.json, go.mod, Cargo.toml) and flag imports of packages they do not declare"
    )]
    #[arg(long)]
    pub check_imports: bool,
    #[arg(
        help = "Path to a config file (default: the nearest stopslop.toml walking up from the current directory, else $XDG_CONFIG_HOME/stopslop/stopslop.toml, ~/.config when unset)"
    )]
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[arg(help = "Ignore any project or user-level stopslop.toml (CLI flags only)")]
    #[arg(long)]
    pub no_config: bool,
    #[arg(
        help = "Lowest tier that exits 1: \"A\" (default) fails only on Tier A findings, \"B\" adds Tier B, \"C\" fails on any finding. Overrides the config's `fail-on-tier`"
    )]
    #[arg(long)]
    pub fail_on_tier: Option<String>,
    #[arg(
        help = "Report files/lines scanned, wall time, throughput and per-rule finding counts. Text and markdown modes print the summary to stderr (stdout is unchanged); json and sarif carry it inside the payload as a `stats` object. \"skipped\" counts files the walk reached but could not lint (unsupported extension or unreadable); paths dropped by .gitignore or `exclude` are never walked"
    )]
    #[arg(long)]
    pub stats: bool,
    #[arg(help = "Worker threads for the walk; 0 picks automatically")]
    #[arg(short = 'j', long = "threads", default_value_t = 0)]
    pub threads: usize,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    Text,
    Json,
    Sarif,
    Markdown,
}
