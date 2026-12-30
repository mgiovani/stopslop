# stopslop

Deterministic linter for AI slop in code and prose.

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- .              # dogfood this repo; Tier A findings exit 1
just check                  # the four lines above, in CI's order
cargo run -- . --list-rules # code, group, tier, default state
cargo install --path .      # rebuild the binary before dogfooding a new rule
just corpus                 # fetch, score, analyse and render the labelled-corpus benchmark
just --list                 # every recipe; each one is a single command you can also run by hand
```

## Architecture

- `main.rs` calls `cli::run` and returns its exit code. Keep every decision out of it.
- Rule modules import `comments`, `context`, `diagnostic`, `registry`, `lang`, `prose`, `prose_words`, `style`, `color`, `suppress`, and sibling rules for shared helpers. Never `cli`, `engine`, `output`, `walk`, or `git`.
- A rule that wants a new fact gets a `LintContext` field computed once per file, never a new argument threaded through `engine`.
- `engine` owns selection (`resolve_enabled`) and per-file dispatch (`lint_file`), `walk` owns the parallel file walk, `output` owns rendering, `cli` wires them together.
- Rules receive source text and an AST index, never a path to open. I/O stays in `walk`, `git`, `config`, `baseline`, and the one manifest scan in `imports_data::DepIndex::discover`, which `cli` runs before the walk.
- Prose langs share `ProseDoc`. The Markdown family comes from `ProseDoc::parse`, HTML from `ProseDoc::parse_html` (a tree-sitter-html masked stream); rules never dispatch on which, they read `doc` fields (`block_starts`, `block_initial`) instead.
- Style langs (`lang::STYLE_LANGS`: Css, Html, Tsx) share `StyleDoc`, built once per file by `engine` from a byte scanner (CSS), `NodeIndex` (JSX) or `ProseDoc` (HTML) and read through `ctx.style`. When every enabled rule for JSX is in `design`, `style/fast_jsx.rs` builds the same `StyleDoc` with oxc and the file is never given to tree-sitter: `ctx.index` is `None` and `ctx.strings` is empty, so a `design` rule reads only `ctx.style`. A file oxc rejects falls back to tree-sitter. Change both readers together; `both_readers_agree_on_every_fixture` compares them. Rules may import `style` and `color`; they never re-parse CSS. `ctx.style` is built only when a `design`-group rule is enabled for the file's lang (CSS always has it: one scan also yields its comments and strings), so a rule that reads it belongs in that group.
- `lib.rs` is the public surface. Tests link the library and never shell out to the binary.

## Adding a rule

1. Take the next free `SLOPNNN` (`OPNNNN` for a house policy that is no AI tell, see the `opinionated` group) and add `src/rules/<group>/<tell>.rs` with `pub static RULE: RuleDef` and `fn check`.
2. Declare the module in `src/rules/<group>/mod.rs` and the static in `registry::RULES`.
3. Put the code in exactly one `groups.rs` entry. `groups_partition_every_rule` fails otherwise.
4. Open at Tier B. Tier A is for findings with no judgment call in them, because Tier A fails CI. `opinionated` rules are Tier A and off by default.
5. Set `langs` to `lang::CODE_LANGS`, `lang::PROSE_LANGS` or, for a rule that reads `ctx.style`, `lang::STYLE_LANGS` unless the rule is narrower, and add fixtures under `tests/fixtures/<lang>/` for every language listed: one file carrying `expect:` markers and one clean file carrying none. `every_declared_lang_has_a_fixture_witness` fails when the marked file is missing. A rule declaring `Html` needs a witness under `tests/fixtures/html/`. Also declare `natlangs`: `lang::ALL_NATLANGS` when the rule has no natural-language lexicon (AST shape, punctuation, statistics), `&[NatLang::En]` otherwise. Add a `tests/fixtures/markdown/pt-br/` witness before declaring `NatLang::PtBr`; `natlang_witness` fails otherwise.
6. Grep `src/` for each phrase before adding it to a panel. If another rule owns the span, drop the phrase.
7. Keep the panel in the rule file, or in its own file beside the rule once the rule is a directory. `prose_words.rs` holds the panels the prose density rules share and takes no new entries.
8. Write the message lowercase and specific, and use `Diagnostic::at_fix` whenever a concrete replacement exists.
9. Install the binary and lint this repo. Fix every finding your rule makes here before opening the PR.
10. Run `just corpus-score` and paste the new rule's rows into the PR before opening it.

## Engineering principles

These bullets are SOLID, DDD, clean architecture, clean code, and YAGNI applied to this crate.

- One rule detects one tell. A second idea earns a second code, not a second branch inside one `check`.
- Extend the crate by adding a `RuleDef`. The `CheckFn` signature and `engine.rs` stay untouched.
- Every rule honors the same contract: read `ctx`, push into `out`, print nothing, exit nothing, open no file.
- No trait, factory, or builder for a single implementation. Function pointers in a static table cover every rule.
- Keep helpers pure: take slices, return values, leave `check` as the only place that appends diagnostics.
- Treat `RuleDef`, `Diagnostic`, and `ProseDoc` as immutable once built.
- Split a multi-language `check` into named per-language helpers, not one nested match.
- Add no dependency for what `regex`, `std`, or an already-vendored crate does. SLOP037 and SLOP038 exist to say this out loud.
- Add no knob nobody sets. A documented `const` beats a config field with one caller.
- Delete before you add, and put the proof that a branch is dead in the commit message.
- Ship the smallest correct diff.
- Every flag, subcommand and option carries clap help text, and anything reachable only through the docs or a config file gets a pointer in the `--help` footer. A new command is not done until `--help` describes it.
- Speak the domain vocabulary in code, messages, docs, and commits: Rule, RuleDef, Diagnostic, Tier, Group, Panel, LintContext, NodeIndex, ProseDoc, Baseline, suppression directive, custom rule, Lang.
- Coining a synonym for one of those names is a defect. SLOP034 flags the same habit in prose.

## Comments and docs

- Clean code explains itself, so comments are rare. Rename, extract, or restructure before writing one.
- Comment only a non-obvious why: a workaround, a subtle constraint, a deliberate tradeoff. Eight words at most, and no doc comments: this repo selects `opinionated`, so OPN001 and OPN002 fail CI.
- Keep every file at or under 300 lines, inline tests aside (OPN003). Split by responsibility, never into `utils2`.
- Never write a comment that restates the line under it. SLOP042 flags that pattern in linted code and the crate holds itself to it.
- Evidence stays out of the source. Corpus rates, measurements, issue numbers, and rejected alternatives go in the commit message, the PR body, `bench/candidates.toml`, or the bench reports.
- Delete a comment you come across that restates the code or carries evidence that belongs elsewhere.
- Mark a deliberate shortcut with a comment naming its ceiling and upgrade path.
- A rule message may name an AI tell. It never claims a whole file is AI-written, and it never needs a model or a private key to say so. The README and `docs/why.md` non-goals stay true.

## Testing

- Unit tests live in the rule file under `#[cfg(test)]` and run the rule through `crate::testing::lint(&RULE, lang, src)`. A test that needs another `LintContext` field uses `testing::with_context`; never build a `LintContext` by hand in a rule.
- `tests/integration.rs` is frozen harness code. Add fixture files, never harness branches.
- Mark expectations inline with `expect: SLOP0NN` on the offending line, or `expect-line: NN SLOP0NN` when the anchor sits elsewhere.
- Pair every positive fixture with a clean one. A rule that cannot stay quiet is unfinished.
- Test the exclusions you wrote, not the match you already saw work.
- Treat the dogfood run as the third gate after unit and fixture tests.
- `just corpus-score` is the fourth gate for any threshold, panel or tier change: run it and paste the rows for the affected rule into the PR. It is offline once `just corpus-fetch` has run, and only verified human splits (2019 or earlier, or identified authors) enter the pooled rates.
- A new tell starts as a `bench/candidates.toml` row measured by `just corpus-analyze`, not as a rule. Ship the rule once the measurement separates the splits; leave the row behind either way, so the next person reads the measurement instead of redoing it.

## Invariants

- Panel disjointness: no span may be flagged by two rules. Grep first, then drop the phrase whose owner already exists. `opinionated` rules are exempt: they judge size and presence, not wording.
- `ALL` in a select never enables `opinionated`. In `ignore`, suppressions and per-file ignores it does cover the group.
- Cross-language disjointness: a token spelled the same in two languages lives in exactly one panel, the English one when it's slop in both. A pt-BR entry whose head word is also an English word must be a multi-word phrase.
- `groups.rs` partitions `RULES` exactly. `ALL` is special-cased inside `groups::expand` and never joins the table.
- Tier and `default_on` are separate axes: A plus on blocks CI, B plus on warns, B plus off is
  opt-in, A plus off is the `opinionated` group. Tier C is the one exception: it means the threshold has not been scored against a
  labelled corpus yet, so it is always `default_on: false`, enforced by
  `registry::tier_c_rules_are_default_off`. Custom rules keep their own rule: the user wrote
  them, so they are on whatever tier they declare.
- Custom codes (`SLOP900` and up) come from user config, so they never appear in `RULES` or `GROUPS`.
- Call `paths::strip_dot_slash` on every new glob surface, because `.` and `docs` yield different display paths.
- Parse every `ai-slop-ignore` directive through `suppress::comment_body`, never with an ad-hoc prefix strip.

## Performance traps

- `next_named_sibling()` is O(index). Iterate `named_children` once instead of asking for siblings inside a loop.
- Query the shared index through `ctx.nodes(&["kind"])`. A rule never walks the tree again.
- `ProseDoc` memoizes line lookups in a `Cell` and is therefore `!Sync`. Keep it inside the per-file scope, since the walk is parallel.
- One Unicode `\b` anywhere in a regex sends the whole regex to PikeVM on any non-ASCII input, an English document with an em dash included. Write `(?-u:\b)` in every panel, Portuguese ones too; next to an accented character drop the boundary or require the literal space that follows. Measured in the issue #30 phase-1 review: a single Unicode `\b` made the default lint 2.3x slower on an 8 MB English file. See issue #21.
- Compile every regex in a module-scope `LazyLock`, never inside `check`.
- A phrase regex over prose is a `Panel`, listed in `rules/panels.rs` and searched with `find_in` or `captures_in`. One literal scan per document then decides whether it runs at all. An unlisted panel still works, but it rescans every document. Run `just panel-literals` after changing a listed pattern. A regex that only reads one sentence, comment or string goes in `TEXT_PANELS`; search it with `is_match`, `find`, `matches` or `for_text`, because the plain `Regex` methods skip the gate.

## Workflow

- Branch from `main`, one topic per branch, prefixed `feat/`, `fix/`, `perf/`, `refactor/`, `docs/`, or `ci/`.
- Write conventional commit subjects (`feat:`, `fix:`, `perf:`, `refactor:`, `docs:`, `test:`, `ci:`, `chore:`).
- Self-review the whole patch and run the three CI commands plus the dogfood run before pushing.
- Open a PR and let CI decide. Merge commits, no squash.
- Update the `docs/rules.md` rule table and `CHANGELOG.md` in the same PR that adds or retires a rule.
- Touch `Cargo.toml` dependencies only with a PR-body line saying what std or an existing crate could not do.
