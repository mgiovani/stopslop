# Changelog

Notable changes per release. The README describes current behavior only;
migration notes live here.

## Unreleased

- CSS, SCSS and `<style>` bodies are read by a single-pass scanner instead of a
  grammar, which cuts the design rules' CPU time by about four times on pages
  with inline CSS. SCSS mixins and interpolation no longer hide a neighboring
  declaration, and a trailing `//` comment now carries a suppression directive.
- Four layout rules in the `design` group, all Tier B and on by default: nested
  cards (SLOP073), a row of identical cards (SLOP074), a skipped heading level
  (SLOP075, JSX only) and an icon tile above a heading (SLOP076). Five more are
  Tier C and opt-in: pill above the page title (SLOP077), numbered section labels
  (SLOP078), text repeated inside one card (SLOP079), a clipped popover (SLOP080)
  and boxed text without padding (SLOP081).
- Eleven effect rules in the `design` group, Tier B and on by default:
  - Frosted glass (SLOP082), `transition-all` (SLOP083) and hover zoom (SLOP084).
  - Endless animation (SLOP086) and a hairline border with a wide shadow (SLOP087).
  - A side accent bar (SLOP088) and three or more gradients in a file (SLOP089).
  - Scroll-in fades (SLOP090), the sparkles icon (SLOP091) and emoji in the
    interface (SLOP092), all JSX only.
  - A pulsing status dot (SLOP093).
- Ten more effect rules are Tier C and opt-in: color blobs (SLOP085) and SLOP094
  to SLOP102.
- Low contrast text (SLOP103) and hard-coded hex utilities (SLOP105) in the
  `design` group, Tier B and on by default. Contrast is computed from Tailwind's
  default palette. Gray text on a colored fill (SLOP104) is Tier C and opt-in.
- Three usability rules in the `design` group, Tier B and on by default: an icon
  button without a name (SLOP118), a link to nowhere (SLOP121) and an arbitrary
  huge z-index (SLOP122).
- Eighteen more `design` rules are Tier C and opt-in. SLOP106 to SLOP114 read type:
  size, case, spacing and measure. SLOP115 to SLOP117, SLOP119, SLOP120 and SLOP123
  to SLOP126 read hover, images, focus and the viewport.
- "Theater" as a put-down (SLOP127) joins the `rhetoric` group, Tier C and opt-in.
- JSX files take about a third of the CPU time when only `design` rules run
  (`--select=design`). A file with a syntax error is still read as before.
- Output is buffered: a JSON report no longer costs one system call per line.
- Faster runs, with the same findings. One small source, Markdown or HTML file
  takes about a tenth of the CPU time, and a large Markdown or reStructuredText
  folder about a third. Peak memory is lower too.
- tree-sitter 0.27 recovers differently from malformed HTML. The design
  rules can report a color they used to miss there; expect a few new findings.
- The gradient and violet rules (SLOP052, SLOP053, SLOP054 and SLOP056) read
  uppercase CSS and ignore commented-out values. Expect new findings in
  uppercase CSS; others are unaffected.
- SLOP037 no longer crashes on a TypeScript file whose query-string split sits
  just under 400 bytes before a multi-byte character. The file was skipped and
  the run exited 2.
- SLOP068 flags template phrasing in Go comments: `X initializes a new ...`,
  `Helper function ...` and `represents the structure of`. Tier B, on by default.
- SLOP050 also flags a comment opening with `Simulate(s)`, `Simulated` or `Simulating`, "can be
  added here" and "here you would ...", in every code language. SLOP042 no longer
  reports a comment SLOP050 reads. Baselined findings are unaffected; expect new
  ones.
- Three typography rules in the `design` group, all Tier B and on by default:
  default generated font (SLOP070, CSS, SCSS and HTML), spaced uppercase label
  (SLOP071) and tiny arbitrary text (SLOP072), the last two for HTML and JSX.
- Five colour rules in the `design` group, all Tier B and on by default:
  palette sprawl (SLOP063, HTML and JSX), cream page background (SLOP064),
  chromatic glow (SLOP065), radial halo (SLOP066) and stripe or grid-line
  background (SLOP067), the last four for CSS, SCSS and HTML.
- SLOP029 flags an English recap opener followed by a comma (`In conclusion,`,
  `Overall,`) on a closing paragraph of any length, where it used to stop at 20
  words. Portuguese keeps the cap. Baselined findings are unaffected; expect new
  ones on long conclusions.
- SLOP061 flags a first comment that holds only a file name, such as
  `// utils.ts`, in JavaScript, TypeScript and Go. Tier B, on by default.
- SLOP062 flags `// Import necessary libraries` and close variants in
  JavaScript and TypeScript. Tier B, on by default. SLOP042 no longer reports
  those lines.
- SLOP060 flags a prose sentence left in source outside any comment or string,
  such as `Here is the fixed code:` above a pasted function. Tier B, on by
  default. It reads only lines that fail to parse.
- SLOP003 also flags a bare language tag (`python`, `typescript`, `go`) on the
  first non-blank line, and SLOP011 a line that opens with `Here is the
  updated code:` or a close variant. Both are Tier A, so CI can fail on lines
  it passed before.
- New `opinionated` group with its own `OPN` prefix: docstring or doc comment
  (OPN001), comment over 8 words (OPN002) and file over 300 lines (OPN003).
  These are house policy, not AI tells. All three are Tier A and off until you
  select `opinionated`, `OPN` or a code; `select = ["ALL"]` skips them.
- English prose checks for high connective density (SLOP058) and few
  explicit subordinate clause markers (SLOP059). Both are opt-in Tier B rules.
- SLOP041 now requires both uniform sentence lengths and repeated word
  trigrams. Low vocabulary diversity no longer contributes to a warning.
  Baselined SLOP041 findings whose message named the type-token ratio come
  back; rerun `--write-baseline`.
- SLOP016 has a Brazilian Portuguese vocabulary panel, scored separately from
  the English one. It is on by default; `language = "en"` turns it off.
- SLOP016's English panel adds `comprehending`, `endeavors`, `expediting`,
  `formidable`, `intricately`, `surpass` and `unraveling`, and drops
  `emblematic`, `performant`, `salient` and `ubiquitous`.
- SLOP027 no longer counts `basically`, `clearly`, `essentially` or
  `obviously`, which human prose uses at least as often as generated prose.
- JavaScript (`.js`, `.mjs`, `.cjs`) and JSX (`.jsx`) files are now linted with
  the TSX rules, design checks included. A CI run that covered `.` can fail on
  Tier A findings in files it used to skip; `exclude` or a baseline holds them
  back. Minified bundles (`.min.js`, `.min.mjs`, `.min.cjs`) are skipped.
- SLOP057 now checks prose (Markdown, MDX, text, reST) and string literals in
  every supported code language for decorative separators.
- `exclude` and `[per-file-ignores]` globs resolve from the directory of the
  project's `stopslop.toml`, so a run from a subdirectory gives the same result
  as a run from the root.
- `exclude` now applies to files named on the command line, including the file
  lists a pre-commit hook passes. Use `--no-config` to lint an excluded file.
- Building from source needs Rust 1.91 or later.
- Minified HTML and CSS on one long line no longer take quadratic time to
  resolve finding columns.
- Design rules now read `class`, `style` and `<style>` inside `<svg>`,
  `<template>` and the other HTML elements the prose rules skip. A malformed
  `<style>` body no longer hides the stylesheets after it.

## 0.7.1

### Fixed

- **The locked `rustls` moves to 0.23.46**, past the TLS 1.3 handshake
  advisory fixed in 0.23.45. It is reached only through the update notice, and
  only `cargo install --locked` used the old pin.

## 0.7.0

### Added

- **SLOP057 flags a decorative separator glyph between two tokens in UI text.**
  Tier B, on by default, format group. A `·`, `•` or `→` with a space on each
  side (`Home · Docs`), in JSX text, string literals, HTML text and attribute
  values, entities and `\u` escapes included, fires once the file holds two.
  It is on because the verified human tsx corpus has 0 hits in 1,000 files
  while Lovable, Replit, Same.new and bolt.new files carry it. Comments,
  `<script>` and `<style>` are skipped. HTML text now decodes `&middot;`,
  `&bull;` and `&rarr;` into the entity side table.
- **A `design` group reads the styling of generated UI.** SLOP052 flags gradient
  text (`background-clip: text` or `bg-clip-text` over a gradient), SLOP053 a
  purple-blue gradient, SLOP054 a hand-copied Tailwind violet hex, SLOP055 a
  violet Tailwind accent utility such as `bg-violet-600`, SLOP056 the shadcn
  violet theme preset (`--primary: 262.1 83.3% 57.8%`). Four of them are Tier B
  and on by default: SLOP052, SLOP053, SLOP055 and SLOP056. Scored on 1,455
  files from Lovable, bolt.new, Same.new and Replit Agent repos, the first
  three fire on 1.8%, 4.5% and 11.2% of them (SLOP055 on its 1,358 tsx and html
  files) and SLOP056 on 5.4% of 129 css and html files. The verified human
  rates are 0.08%, 0.08%, 0.6% and 0%. SLOP055 flags the look, not the author.
  SLOP056 only reads a block that also defines two shadcn tokens, so a lone
  `--primary` stays quiet. SLOP054 (0.2%) stays Tier C and off by default.
  The rules read Tailwind v3 and v4 spellings: `bg-linear-*`, `bg-radial`,
  `bg-conic`, the `!` marker before or after a utility, the v4 `tw:` prefix and
  `oklch()`/`oklab()` colors. A v3 `tw-` config prefix is not read.
  The same entry adds `Lang::Css` with the `tree-sitter-css` dependency (a regex cannot track
  nested blocks, strings and comments in CSS), `StyleDoc` and `color.rs`.
  `.css` and `.scss` files now enter the walk; `*.min.css` bundles are skipped.
  The corpus benchmark gains html, css and tsx cells.
- **SLOP050 flags a comment that narrates a stand-in, SLOP051 one that announces
  demo code.** Tier B, on by default, artifact group (#60). SLOP050 catches
  "logic would go here", "in a real-world scenario", "simulate the response";
  SLOP051 catches `Example usage:`, `Example 1:` and "Create sample data" openers.
- **SLOP049 flags a spectral ridge in PNG and JPEG images.** Tier C, off by
  default: a Hann-windowed FFT of the 256x256 centre crop, azimuthally averaged,
  with a ridge threshold of 0.4 log10. On 190 labelled images the real, GAN and
  diffusion splits did not separate, so it stays opt-in. Adds the `png` and
  `zune-jpeg` dependencies (inflate and JPEG IDCT are not in std).
- **`--help-config` prints an annotated `stopslop.toml`** covering every key,
  `[per-file-ignores]`, both custom rule kinds, suppression comments and exit
  codes. `--help` gains a footer pointing at it, and `--format` and
  `--check-imports` now carry help text.
- **`--stats` reports per-rule finding counts.** After the throughput block,
  one row per rule with findings: count, code, tier, name and distinct files,
  busiest first. JSON and SARIF `stats` gain `findings` and `rules`. Counts
  match what was printed, after baseline and suppression.
- **`[[custom-rule]]` gains `kind = "file"`** with one predicate per entry:
  `max-lines`, `forbid` or `require`. House rules such as "no source file over
  300 lines" or "`__init__.py` must be empty" no longer need a Rust module.
  Existing entries are unchanged.

### Changed

- **The README is a short pitch; reference material moved to `docs/`.** Usage,
  configuration, the rule table, suppression, prose linting, benchmarks and
  non-goals each have a page, indexed from `docs/README.md`. SARIF `helpUri`
  now points every rule at `docs/rules.md`, and `bench/score_corpus.py`
  renames `--readme` to `--rules-doc` (default `docs/rules.md`).

### Fixed

- **SLOP018 keeps ASCII `--` unflagged, now pinned by a fixture and a test**
  (issue [#68](https://github.com/mgiovani/stopslop/issues/68)). Split by
  form, the spaced `--` is 8x commoner in human files; only `—` and `–` count.
- **A stray Markdown fence in a code file no longer hides every syntax-tree
  rule.** The parser now sees the file with fence lines blanked, so rules such
  as the type-escape rule fire on the pasted code inside; the stray-fence rule
  still reports the fences.
- **The unresolved-package-import rule (SLOP010) no longer flags modules
  beside the importing file, PEP 723 inline dependencies, or `tomllib`,
  `zoneinfo` and `graphlib`.** Manifests matching a config `exclude` glob are
  ignored, so fixture manifests stop making the rest of the repo look
  undeclared. The message now lists every place the rule looked.
- **`--list-rules` gains an ACTIVE column** showing each rule's state under
  the current config and flags; DEFAULT keeps the built-in state.

## 0.6.0

### Added

- **`bench/score_corpus.py` scores every rule against a multi-dataset,
  multi-language corpus registry** covering several code and prose languages,
  replacing the earlier AIGCodeSet/Python-only pass. `bench/generate_corpus.py`
  (`uv run`, PEP 723, Anthropic SDK, `claude-opus-5-5` default) synthesizes
  the AI split for the five cells no public dataset covers. Datasets are
  never committed and CI runs neither script. README's "Measured on labelled
  corpora" has the dataset list and every flag.
- **The corpus benchmark becomes four `just` commands** (`corpus-fetch`,
  `corpus-score`, `corpus-analyze`, `corpus-html`, chained by `just corpus`),
  splitting fetch from scoring so nothing past the fetch step touches the
  network. A human split counts toward the pooled rate only when it is dated
  2019 or earlier or was written by identified people under controlled
  conditions; everything else still gets reported, just never pooled.
  README's "Measured on labelled corpora" has the rest.
- **`bench/analyze_corpus.py`, `bench/candidates.toml` and
  `bench/report_template.html`** find and record a rule candidate before it
  becomes a rule, with no model call involved: `candidates.toml` holds each
  proposed tell's measurement, tried or shipped either way, and
  `bench/render_report.py` renders it to an uncommitted
  `target/corpus/report.html`. Details in README's "Measured on labelled
  corpora".
- **SLOP045** (`format`, Tier C, off): flags a source file whose formatting
  barely varies, the code twin of SLOP041. Two signals, both required: the
  coefficient of variation of content line lengths (under 0.30) and of the
  lengths of runs of consecutive non-blank lines (under 0.25). Files with any
  trailing whitespace, files under three indent depths, generated files, test
  paths and Go are exempt. Measured on 5085 eligible human files across
  crates.io Rust, CPython site-packages, node_modules TypeScript and this
  repo: 1 finding, 0.02%. Those thresholds are fitted to the human side only
  and stay provisional until issue #39 scores them, which is what Tier C says.
- **Tier C.** A third severity meaning "advisory, and the threshold has not
  been validated against a labelled corpus yet". Tier C rules are always off
  by default (enforced by `registry::tier_c_rules_are_default_off`) and never
  affect the exit code unless you set `fail-on-tier = "C"`. `[[custom-rule]] tier = "C"` is
  accepted too, though a custom rule stays on by default whatever its tier. `fail-on-tier` now orders the tiers A > B > C,
  so `"B"` still admits A and B and `"C"` admits every finding.
- **Image linting.** `Lang::Image` covers PNG, JPEG, and WebP, resolved from
  a file's magic bytes rather than its extension (a `.png` whose bytes are
  really a JPEG lints as a JPEG). `image::ImageDoc::parse` walks each
  container's chunk/segment structure (PNG `tEXt`/`zTXt`/`iTXt`/`caBX`/
  `eXIf`, JPEG APP1/APP11/APP13, WebP `EXIF`/`XMP `) into a bounded
  `Vec<MetaField>` (key, value, byte offset, a `compressed` flag for zTXt and
  compressed iTXt), with every bound guarded against a hostile length rather
  than trusting it. `engine::lint_image` is the byte-oriented dispatch entry
  point image rules run through; `walk.rs` reads every file as bytes now and
  routes images there directly instead of through the text-oriented
  `lint_file`/`ProseDoc` path, since an image has no text stream and no
  lines to count.
- **SLOP046** (`provenance`, Tier A, on): flags a metadata field keyed
  exactly `parameters` (A1111), `workflow` (ComfyUI), `sd-metadata`,
  `invokeai_metadata`, or `invokeai_workflow` (InvokeAI), which ships the
  image's full generation prompt or workflow graph. Exact key equality only,
  never a substring match, so an ICC profile chunk keyed `Raw profile type
  icc` or an `author` field never trips it. Fires on the keyword alone even
  when the value is zlib-compressed, since the keyword is plaintext ahead of
  the null separator either way. Bare `prompt` is not a key: any app can
  name its own text that way, and ComfyUI, which writes it, also writes
  `workflow`.
- **SLOP047** (`provenance`, Tier A, on): flags a metadata value naming the
  IPTC digital-source-type vocabulary term `trainedAlgorithmicMedia` (fully
  AI-generated) or `compositeWithTrainedAlgorithmicMedia` (an AI-assisted
  edit of a real photograph), case-insensitively, in an XMP packet or a
  legacy IPTC block, and equally inside a C2PA manifest's CBOR assertion.
  One rule covers both terms and every container, since a real file can
  repeat the same value across more than one of them at once. A C2PA
  manifest's mere presence is never the signal: camera bodies like the
  Leica M11-P and Sony Alpha sign every frame they take, so only this
  vocabulary value distinguishes an AI-authored manifest from a
  camera-authored one. Skips any field SLOP046 already owns, since InvokeAI
  has been adding Content-Credentials fields to its own metadata export and
  a real `invokeai_metadata` field can carry the vocabulary term inside its
  own JSON value.
- **SLOP048** (`provenance`, Tier B, on): flags a metadata value naming a
  known image generator (`Midjourney`, `Stable Diffusion`, `ComfyUI`, `Adobe
  Firefly`, and others from a fixed panel). Matches require a word-boundary
  guard, not a bare substring: plain `.contains()` matched `DALLE` inside
  "medalled" and `Recraft` inside "we recraft your brand image", both real
  false positives on ordinary English. Bare `DALLE` and `Recraft` are
  removed from the panel entirely rather than merely guarded, since
  `DALL-E`/`DALL·E` already cover the real spelling and a boundary guard
  cannot save a whole-word match like "recraft" used as an ordinary verb.
  Skips any field SLOP046 or SLOP047 already owns: a real ComfyUI file's own
  `prompt`/`workflow` JSON contains the literal string "ComfyUI", and a
  C2PA/EXIF field can declare `digitalSourceType` and name its signing
  generator (e.g. Adobe Firefly) in the same value at the same offset.
  Either would otherwise double-report one fact as two findings. Deliberately
  excludes bare `Adobe`, `Photoshop`, `Canon`, `Nikon`, `Sony` (every
  camera-original or Photoshop-touched JPEG carries these in EXIF) and bare
  `Firefly`, `Imagen`, `Flux`, `Grok`, `Aurora`, `Gemini` (ordinary words;
  `Imagen` is Portuguese for "image").
- **pt-BR witnesses for code-language rules.** `tests/natlang_witness.rs`
  now requires a `slop_*_pt_br` fixture per language family for the code
  rules whose comment panels carry Portuguese (SLOP001, 002, 004, 009, 042);
  eleven fixture pairs fill the gaps it found. SLOP043 gains its missing
  `clean_comment_length` twins, and `cli::run` gains its first tests.
- **SLOP042** (`verbosity`, Tier B, on, path-gated): flags a plain source
  comment of 2 to 12 words whose content words all already appear in the
  single statement it annotates, or only name that statement's construct
  (`// increment the counter` over `counter += 1`). More than half the words
  must literally occur in the code, inflection aside (`parsed` meets
  `parse_header`). Never flagged: doc comments, pragmas, questions, comments
  containing code symbols or an identifier the statement lacks, and comments
  carrying a *why*, a constraint, or a warning word. Also exempt are the plain
  comments that serve as docs where a language has no doc syntax (Go file
  scope and struct fields, Python module and class attributes). Consecutive
  comment lines count as one block, and the anchor is exactly one statement.
  Usefulness check only: it makes no claim about who wrote the comment.
- **SLOP043** (`verbosity`, Tier B, on, path-gated): flags a plain comment
  block of more than 40 words. Steidl, Hummel and Jürgens (ICPC 2013) found
  developers keep 30-plus-word inline comments because they carry global
  information; that is what a doc comment, a README section or a commit
  message is for, so past three full lines a plain comment is either
  narrating the code or misfiling a design note. Doc comments, godoc, license
  headers, generated files and commented-out code are exempt. On human code
  (cargo registry, CPython, Go stdlib) 6 to 10 percent of plain comment
  blocks exceed the cap; this repository's own rate was 21 percent before the
  rule went in, which is the kind of drift it exists to catch.
- Outdated installs print `stopslop: X is installed, Y is available` to
  stderr once per day, text format only, and only when stderr is a terminal
  and `CI` is unset. `STOPSLOP_NO_UPDATE_CHECK=1` (or `NO_UPDATE_NOTIFIER`)
  disables it. Network and cache errors are swallowed and never affect the
  exit code.
- `--stats` reports files scanned, files skipped, lines scanned, wall time and
  lines/s. Text and markdown modes print it to stderr, leaving stdout
  untouched; `--format json` wraps the array as `{findings, stats}` only when
  the flag is given, and `--format sarif` puts it in
  `runs[0].properties.stats`. Library: `lint_paths` now returns
  `(Vec<Diagnostic>, Stats)`.
- `fail-on-tier` (config key and `--fail-on-tier` flag) sets the lowest tier
  that exits 1. Previously nothing could put a Tier B rule on the exit-1 path.
- `--staged`, `--changed`, and `--since REF` (mutually exclusive) lint a
  git-selected file list instead of walking the tree: staged index content,
  staged-plus-unstaged changes against `HEAD`, or everything since the merge
  base with `REF`. Positional paths act as git pathspecs.
- **Natural-language axis.** `NatLang` (`En`, `PtBr`) is a new axis,
  orthogonal to `Lang`: which phrase-panel lexicons a rule is validated on,
  separate from which file syntax it lints. Every `RuleDef` now declares
  `natlangs`, an optional `language` key in `stopslop.toml` (string or array,
  default every supported language) restricts a run to specific tags, and
  `--list-rules` gained a `NATLANG` column. A new `tests/natlang_witness.rs`
  harness requires a `tests/fixtures/markdown/pt-br/` fixture before a rule
  can declare `PtBr`. See
  [#30](https://github.com/mgiovani/stopslop/issues/30).
- **Brazilian-Portuguese panels, phase 1.** Seven prose rules now carry a
  `pt-BR` lexicon next to the English one and list `en, pt-BR` in the README
  and `--list-rules`. Every rule runs both panels by default; `language`
  restricts to one. Each panel is a closed set that stayed silent on a
  corpus of human-written pt-BR text (Wikipedia, public-domain fiction with
  travessão dialogue, translated Python docs) before shipping:
  - SLOP011: self-ID and cutoff disclaimers (`como um modelo de linguagem`,
    `minha data de corte`), apologetic refusals, reasoning-chain leaks
    (`vamos pensar passo a passo`), `Claro!`-style line openers, `espero que
    ajude` closers, and a paragraph-initial `para responder à sua pergunta`.
  - SLOP015: hedge phrases (`vale ressaltar`, `de certa forma`, `em tese`)
    and adjacent stacks (`pode potencialmente`). The density tally now merges
    both languages into one count and anchors on the earliest hedge in
    either.
  - SLOP017: `X, Y, e Z` two-comma tricolons with a Portuguese clause
    rejector, the one-comma `X, Y e Z` triad of short lowercase items when
    punctuation rather than a word leads it, `não só X, mas também Y` /
    `não é X, mas sim Y` parallelism, and closed gerund tails
    (`, destacando ...`).
  - SLOP022: throat-clearing, signposting, rhetorical-setup, and
    conversational openers (`A real é que`, `Sem mais delongas`, `Você já
    parou para pensar`, `Hoje em dia,`).
  - SLOP023: `não é sobre X, é sobre Y`, cross-sentence `Não é X. É Y.`,
    `O problema não é X. O problema é Y.`, `não se trata de X, mas sim de Y`,
    and `Sem X. Sem Y.` / `Não X. Não Y.` fragment runs.
  - SLOP026: `A parte que ninguém vê:` / `O pulo do gato:` reveals, with
    post-nominal adjectives (`A parte mais importante:`).
  - SLOP029: final-block recap openers (`Resumindo`, `Em conclusão`, `No fim
    das contas`), kickers (`muda tudo`, `simples assim`), `não ... É ...`
    contrast closers, and vague positive endings (`o céu é o limite`, `só o
    tempo dirá`).
  Portuguese panels use the ASCII word boundary like every other panel: one
  Unicode boundary anywhere in a regex sends the whole regex to the slow
  engine on any non-ASCII input, which made the default lint 2.3x slower on
  an 8 MB English file during review. Next to an accented letter the panels
  require the literal space that follows instead.
- **Brazilian-Portuguese panels, phase 1, code comments.** The five
  code-comment rules gain a `pt-BR` lexicon and list `en, pt-BR` in the
  README:
  - SLOP001: `// ... resto do código sem alteração`, `// ... mantém o
    restante`.
  - SLOP002: `// Claro! Aqui está a versão atualizada`, `// Passo 1:` code
    comments, and the shared reasoning-chain fragment (`vamos pensar passo a
    passo`) that SLOP011 also uses.
  - SLOP004: `// Gerado por ChatGPT`, `// Escrito com a ajuda do Copilot`.
  - SLOP009: `SUA_CHAVE_API`, `João da Silva`, `Fulano`, the textbook
    `123.456.789-XX`-shaped CPF, and (HTML) `alt="imagem"`.
  - SLOP013: `[seu nome]`, `INSERIR_URL_FONTE_30`,
    `data de acesso = a definir`, `<!-- Adicionar citação -->`.
  Same closed-set-on-a-corpus discipline and ASCII word boundary as phase 1.

- **Brazilian-Portuguese panels, phase 2.** Seven more prose rules gain a
  `pt-BR` lexicon and list `en, pt-BR` in the README. Each panel is measured
  the same way as phase 1: a closed set that stays under 2 hits on a
  318-document, 1.3-million-word human corpus (featured and random
  Wikipedia articles, public-domain fiction, translated Python docs)
  before shipping, with dropped entries and their hit counts recorded in
  the panel's doc comment.
  - SLOP024: importance puffery only (`marca um momento decisivo`,
    `prepara o terreno para`); the fake-strong-verb and faux-scale-range
    sub-patterns stay English-only.
  - SLOP025: weasel attribution (`especialistas afirmam`,
    `de acordo com especialistas`); the impersonal `-se que` construction
    (`acredita-se que`) is standard encyclopedic Portuguese and was dropped,
    exactly as issue #30 predicted.
  - SLOP027: filler phrases (`o fato é que`, `vale lembrar que`) and
    adverbs (`sinceramente`).
  - SLOP028: weak-verb phrases (`tem a capacidade de`, `em tempo hábil`)
    and the verb/adjective-then-adverb vague quantifier
    (`reduz significativamente`).
  - SLOP031: promo phrases (`o melhor da categoria`, `deslumbrante`,
    `garanta já`).
  - SLOP035: filler headings (`Desafios e Perspectivas`) and body phrases
    (`apesar destes desafios`); the ABNT-mandated `Considerações finais` /
    `Perspectivas futuras` conclusion headings are excluded on purpose.
  - SLOP036: diff-anchor phrases (`isso substitui o antigo`,
    `na versão anterior`) and their own exempt-heading list
    (`histórico de mudanças`, `guia de migração`).
  - SLOP016 (vocabulary) stays `en`-only: candidate pt-BR words discriminate
    human from generated text, but even the full candidate list fires the
    rule's own density gate on 0 of 94 generated documents.
- **SLOP030 neutral fixes.** `robotic_rhythm` now skips a
  determiner/preposition opener (`the`, `a`, `o`, `em`, ...) before counting
  repeats, since three sentences opening on the same article is unremarkable
  in either language; pronouns still count. `dramatic_fragmentation`'s
  short-sentence run no longer counts, or resets on, a lone initial (`A.`,
  an abbreviation split) or a travessão dialogue turn (`— Sim.`). Measured
  with `--select SLOP030` (distinct-file counts): `ptbr-human` 226 -> 163 of
  323 files, `en-human` 98 -> 79 of 100, `ptbr-generated2` 20 -> 15 of 94,
  `ptbr-generated` 5 -> 0 of 60.
- **Phase 3 of issue #30, closing it.** SLOP021 gains a Portuguese
  title-case stopword list and a Portuguese reference-heading set (so a
  short "Referências" section stops tripping the thin-section check).
  SLOP034 gains five Portuguese concept sets mirroring the English ones
  (`verificar`/`validar`/`conferir`/`checar`, `excluir`/`remover`,
  `executar`/`rodar`, `configuração`/`ajustes`, `rápido`/`veloz`). Five
  more from the catalog were measured and dropped because they fire on
  8% to 33% of human Portuguese pages (`mostrar`/`exibir`,
  `iniciar`/`começar`, `criar`/`gerar`, `alterar`/`mudar`,
  `usar`/`utilizar`), ordinary narrative and technical writing rather
  than rotation. SLOP042's tokenizer now
  splits on Unicode alphanumerics instead of ASCII-only ones, so `não`,
  `após`, and `além` stop being shredded into single letters (English input
  tokenizes identically either way). Its why-marker, stopword, code-verb,
  and code-noun lists gain Portuguese entries; no stemmer is added for
  Portuguese verb inflection, the word lists enumerate the forms seen
  instead. An HTML document's root `<html lang="...">` now narrows
  that one file's natural-language set when the configured set allows it,
  so a `<html lang="pt-BR">` page skips its English-only rules while
  `ALL_NATLANGS` and bilingual rules run unaffected; a declared language
  the config excludes leaves the run-wide set unchanged. SLOP033's
  overlong-sentence cap becomes 57 words once a run resolves to Portuguese
  only (config or the `<html lang>` hint): 2.67% of English sentences
  exceed 50 words, and 57 is where Portuguese crosses that same
  percentile. SLOP014, SLOP016, and SLOP032 are the rules issue #30 leaves
  English-only.

- `-j N` / `--threads N` picks the walk's worker count (`0`, the default,
  chooses automatically); `-j 1` makes per-rule timings add up for perf work.
- `bench/gen_inputs.py` and `bench/run.sh` generate the stress inputs from
  issue #21 and print a base-vs-new hyperfine table; `tests/stress.rs` bounds
  the wall clock on them and runs in CI as `cargo test --release -- --ignored`.
- **SLOP044** (`artifact`, Tier B, on, HTML only): flags `<title>Document</title>`,
  the editor `!` expansion a generated page ships with, and an empty `<title>`.
  Any other title is the author's call.
- HTML attribute values reach `ctx.strings` as `name="value"` entries, so
  **SLOP009** now runs on HTML: its existing panel (`example.com`, `YOUR_X`,
  `John Doe`, secret shapes) plus a placeholder-image host
  (`via.placeholder.com`, `placehold.co`, `placekitten.com`, `dummyimage.com`)
  or an `alt` whose whole value is a generic word (`alt="image"`). `alt=""` is
  correct for a decorative image and `picsum.photos` serves real photos; neither
  matches. **SLOP013** also flags a `<!-- your content here -->` comment.
- **HTML prose linting** (`.html`, `.htm`, new `Lang::Html`). A tree-sitter-html
  parse restores only what a reader sees into the masked stream: visible
  text plus HTML comments and `href`/`src` attribute values; `<script>`,
  `<style>`, `<pre>`, `<code>`, `<textarea>`, `<template>`, `<svg>`,
  `<math>`, and `<noscript>` subtrees are skipped, and Django/Jinja
  `{{ … }}`/`{% … %}`/`{# … #}` are blanked before the parse. `<h1>`-`<h6>`
  map to headings, and the suppression comments work unchanged. Each leaf
  block element (`<p>`, `<div>`, `<blockquote>`, `<td>`) is one paragraph, so
  SLOP029, SLOP030, SLOP034, and SLOP041 run on HTML as they do on Markdown.
  List items, table cells, headings, and form controls are never paragraphs.
  A paragraph inside `<footer>`, `<aside>`, or `<nav>` is never the ending
  SLOP029 reads.
  `<strong>`/`<b>` count toward SLOP019, inline `<code>` counts as words the
  way a backtick span does, SLOP021 checks heading case, and `&mdash;`,
  `&#8212;`, and the curly-quote entities feed SLOP018 and SLOP020 as if
  typed. `&ndash;` stays undecoded: a numeric range is its common use, and
  the range exemption needs the raw neighbours. Every prose rule now runs on
  HTML. New dependency: `tree-sitter-html`, because neither std
  nor regex can express "blank everything that is not a text node" (a `>`
  inside an attribute value or a `</script>` inside a JS string defeats a
  regex strip). See
  [#29](https://github.com/mgiovani/stopslop/issues/29).

### Changed

- **Eleven rules tightened against the labelled corpus** (issue
  [#61](https://github.com/mgiovani/stopslop/issues/61)). Rates below are
  files flagged, verified human vs plain AI, before -> after:
  - SLOP041 fires only when flat burstiness is one of the tripped signals;
    type-token ratio plus trigram repetition alone was the human-side
    carrier. 15.21%/18.65% -> 3.85%/15.24%, lift 1.23 -> 3.95.
  - SLOP018 no longer flags a spaced ASCII `--`; only `—` and `–` count.
    12.99%/11.36% -> 6.53%/10.86%, lift 0.87 -> 1.66.
  - SLOP006 counts a pass- or log-only handler as a swallow only when it is
    bare or catches `Exception`/`BaseException`; `except KeyError: pass` is a
    recovery. 15.82%/4.63% -> 2.80%/2.80%, lift 0.29 -> 1.00.
  - Paragraph blocks drop reST explicit-markup (`.. note::`) and doctest
    (`>>>`) lines, and SLOP030 no longer counts repeated `I`/`If` openers as
    robotic rhythm. SLOP030 25.10%/13.07% -> 18.07%/11.92%.
  - SLOP034 pools synonyms inside a 200-word window within a section, not the
    whole section, so heading-less reST files stop reading as one long
    section. 5.70%/0.95% -> 2.51%/0.46%.
  - SLOP033 ends a sentence at a terminator followed by a closing quote or
    bracket (`"stop."`). 17.93%/13.85% -> 15.41%/12.18%.
  - SLOP008 treats a Python docstring followed by `pass`/`...` as a
    documented no-op hook; SLOP039 skips a method forwarding `self`/`cls`.
  - SLOP036 exempts files under a `whatsnew/`, `changelog/` or
    `release-notes/` directory (cpython-doc projected 11.85% -> 8.52%).
  - SLOP020 (smart quotes) and SLOP043 (long comments) are now off by
    default, tier unchanged: both fire on human text about as often as on AI
    text. Re-enable with `--extend-select SLOP020,SLOP043`.

- **SLOP001 now runs on HTML.** `<!--` joins the comment-opener alternation, so
  an elision comment (`<!-- ... rest of page unchanged -->`) is caught the
  same way as `//`/`#`/`*`; it defers to SLOP013 on a comment the two rules
  would otherwise both flag. `ProseDoc.ignore_comments` (a public field of
  the library) is renamed to `comments` and now holds every visible HTML
  comment rather than only `ai-slop-ignore` ones, since SLOP001 needs to read
  the rest of them too.
- **Rule modules grouped by directory.** `src/rules/` now has one subdirectory
  per group (`artifact/`, `structure/`, `stdlib/`, `rhetoric/`, `verbosity/`,
  `sourcing/`, `format/`, `provenance/`), so a rule's library path is
  `stopslop::rules::<group>::<module>`. Rule codes, group names, `--list-rules`
  output, and the `stopslop::imports_data` re-export are unchanged. See
  [#7](https://github.com/mgiovani/stopslop/issues/7).
- **Paragraph blocks are built once per document.** Five default-on rules
  asked `fragmentation::paragraph_blocks` for the same list on every Markdown
  file: SLOP030, SLOP034, SLOP041, and SLOP011 twice, once per natlang panel.
  Each call walked every line and allocated a `String` per paragraph. The block model moved to `ProseDoc` behind a `OnceCell`, next to
  the `line_col` memo and for the same reason. The 20 MB stress file goes from
  1.90 s to 1.73 s and the 8 MB prose files from 0.85 s to 0.80 s.
- **SARIF output streams its results.** `emit_sarif` built one
  `serde_json::Value` per finding and held them all until the document was
  written. The format CI uploads therefore cost 2.8x the memory of
  `--format json` on the same run. Peak RSS on the 20 MB stress file drops
  from 400 MB to 135 MB, and wall from 2.14 s to 1.88 s. The emitted document
  is unchanged as JSON; key order within each object now follows the struct
  rather than being sorted.
- **SLOP037 binary-searches comment and string spans.** The rule asked
  `in_comment_or_string` once per regex match and that scanned every span per
  call. On generated `.ts` files the old path took 13 ms at 500 matches and
  632 ms at 16,000, climbing towards the 4x per doubling of a clean quadratic.
  The new path holds at 1.95x, which is the file itself doubling. The spans are merged first because they nest: a template
  literal contains the strings inside its `${}`.
- **`--check-imports` reads directory entry types.** Manifest discovery
  allocated a `PathBuf` and issued a `stat(2)` for every entry in the tree;
  `readdir` had already returned both. The flag's cost on a 307 MB corpus goes
  from 1.47 s to 1.32 s. A symlinked directory is no longer descended, which
  matches the lint walk itself; a symlinked manifest file still counts.
- **SLOP034** binary-searches its prose scope. The per-match check against
  every paragraph block was O(matches x blocks) and half the wall time on the
  20 MB stress file; `partition_point` over the sorted blocks takes the rule
  from 1.90 s to 0.20 s there.
- **SLOP041** stops copying the whole document. Trigrams are borrowed tuples
  and the word vector stops at 30,000 words (above the largest document in
  the measured corpora), a sampling decision like the TTR window. The set of
  firing documents is unchanged on 323 Portuguese and 100 English documents,
  and peak RSS on the stress file drops from 488 MB to 154 MB for the default
  run.
- **`-j` is clamped** to four threads per available core, with a warning. The
  raw value used to reach the walker unchecked, and `-j 100000` spawned twelve
  thousand threads.
- Config discovery walks from the current directory up to the filesystem root
  for `stopslop.toml` and takes the nearest one, so a run from a nested cwd no
  longer silently lints with defaults. When no project file exists it falls
  back to `$XDG_CONFIG_HOME/stopslop/stopslop.toml` (`~/.config/...` when the
  variable is unset or empty, macOS included). The user-level file is a
  fallback, never merged with a project config. `--config` and `--no-config`
  behave as before.
- Regex word boundaries are ASCII-scoped (`(?-u:\b)`), which keeps the regex
  crate on its lazy DFA for documents with em dashes, curly quotes or accents:
  an 8 MB prose file went from 11.3 s to 0.83 s, the cargo-registry corpus
  from 3.0 s to 1.35 s. A unit test fails on the next unscoped boundary.
- `ProseDoc` answers heading, URL and fence lookups by binary search and
  keeps one line index for every rule, so SLOP033 is linear in headings: a
  20 MB file with 78k headings went from 35 s to 3.3 s.
- Enabled prose rules compile their regexes in parallel with the file walk;
  a run over a three-line file went from 28 ms to 13 ms.
- **AST rules no longer re-walk the tree.** Every source file used to get one
  full tree traversal per rule call site (up to 11 for a TypeScript file with
  all rules on); `extract` now indexes every named node by kind in its single
  pass and rules query that index. Diagnostics are unchanged. Library:
  `LintContext.tree` is now `index` and `context::extract` returns the index
  as a third element.
- **SLOP026** now also matches a colon reveal that opens a line after leading
  whitespace, since a blanked HTML tag always leaves some; an indented
  Markdown continuation line that starts the shape is caught the same way.
- HTML-specific rule behavior: **SLOP033** closes a sentence at every HTML
  block element, so a `<select>` of sixty `<option>`s doesn't read as one
  60-word sentence; **SLOP011** treats a `Step N:` that opens a heading or
  list item as structure rather than residue, and finds a block-opening
  `You're asking about …`; **SLOP018** keeps its attribution-dash exemption
  for `<p>— Author</p>`.

### Fixed

- **A bullet nested four or more spaces deep is now a real list item.**
  The list scan capped leading whitespace at three columns. A third- or
  fourth-level bullet read as continuation text: it neither ended the
  sentence before it nor joined a list block, and the sentence-length rule
  measured a nested list as one long sentence. A bullet now nests up to its
  parent's content column + 3, CommonMark's relative-indent rule. The
  step-heading exemption in the residue rule accepts the same depth.
  Fixes issue #62.
- **The mid-prose dash rule no longer flags a spaced numeric range.** An en
  dash with one space on each side between two digits, like `3 – 5` in a table
  cell, is now exempt, the same as the tight `3–5`. Lopsided spacing
  (`2024 –5`) and the em dash are still flagged.
- **An image file that isn't a PNG, JPEG, or WebP now says so when skipped.**
  The message used to read "parse failed", which looked like a stopslop crash
  when the file was actually a placeholder, such as a 1-byte `.png`.
- **The Markdown report's Tier B heading no longer claims Tier B never fails
  the build.** It now says Tier B gates only under `fail-on-tier = "B"` or
  `"C"`, matching the Tier C heading.
- **A panicking rule no longer ends the run.** Each file's lint runs inside
  `catch_unwind`. The panic used to unwind out of the parallel walker and
  poison the diagnostics lock, losing every finding from every file. The file
  is now reported and skipped and the walk continues. The run exits 2, so a
  crashed rule cannot read as a clean lint.
- **Files over 64 MB are skipped with a message** rather than linted.
- **The update check carries an explicit 2 s timeout.** It runs after output,
  on the way out, so a half-open network held the process open long after the
  lint had finished.
- **Deterministic messages.** SLOP015, 027, 028, 030, 031, and 032 tallied
  phrases in a `HashMap` and named whichever qualifying entry came out first,
  so the message changed between identical runs and a `--baseline`
  fingerprint written by one run failed the next. Each now names the phrase
  whose first occurrence comes earliest in the document.
- **Abbreviations end no sentence.** `split_sentences` (SLOP030, SLOP033,
  SLOP041) no longer treats the period after `Inc.`, `vs.`, `Dr.`, `e.g.`,
  `Sr.`, `séc.` and the rest of a small English and Portuguese list as a
  sentence boundary; `Acme Inc. vs. Beta Corp.` tripped SLOP030's short-run
  check before. Files with a SLOP030 finding: 163 -> 157 of 323 human
  Portuguese documents, 79 -> 77 of 100 English ones.
- **`lint_paths` on an empty slice** returns an empty result instead of
  panicking through the public API.
- **A `select` that matches no rule is an error** (exit 2) instead of a
  silent exit-0 run with every rule off.
- **SLOP023**'s English negative-listing shape matched the Portuguese
  contraction `no` ("in the"), so `No começo, tudo funcionava. No fim, nada
  funcionava.` was flagged. A `no` fragment is now capped at 25 characters
  and may not contain a comma, which is the shape of a real `No magic. No
  config.` run. The same panel and the binary-contrast panel also no longer
  pair two sentences across a blank line, so unrelated paragraphs that each
  open with a negation stay separate, and both accept CRLF line endings
  between the two sentences.
- **SLOP009** matched `YOUR_` case-insensitively anywhere in a string, so a
  real image path such as `Leave_Your_Dog_at_Home.png` in an HTML `src` was a
  Tier A finding. The placeholder shape now has to start a token.
- **SLOP022** read a FAQ accordion on a minified one-line page
  (`<button>Question?</button><div><p>Yes.</p>`) as a self-answered question.
  The answer now has to sit in the question's own block. Found on a corpus of
  generated landing pages, where it was 236 of 246 findings.
- **SLOP018** treated every line-initial dash as attribution only when the
  line above it was blank or a blockquote marker, so the second and later
  lines of a multi-line dialogue run (each opening with its own attribution
  dash, e.g. pt-BR travessão) were flagged as mid-prose punctuation. A
  line-initial dash is now also exempt when the line above it opens with a
  dash too, extending the exemption down the whole run; a dash that
  interrupts the middle of a dialogue line still fires.
- **SLOP022**'s self-answered question/answer check required an ASCII
  `[A-Za-z]` sentence-initial letter, so a self-answered pair opening on an
  accented word, common in Portuguese, never matched. The leading-letter
  class is now `[^\W\d_]` (any Unicode letter).

- **SLOP017** counted any comma series of three-or-more items, including the
  tail of a longer one, so plain enumerations tripped it (a protected-
  characteristics list, a list of agent product names). It now requires
  exactly three items and rejects lists of proper nouns. The anchor and fix
  hint follow whichever signal actually fired instead of always naming a
  participial tail.
- **SLOP034** counted across the whole file, so a catalog of differently-named
  things was flagged for words describing separate entries. Scope is now one
  section's running prose, with bullet lists and tables excluded.
- **SLOP011** matched `step 1:` anywhere, flagging numbered procedural
  headings. It is now exempt when it heads a section or list item, and still
  reported mid-sentence.
- **SLOP021** read blanked inline code as a marker position, so
  ``- `feat` → **Features** `` looked like a bullet followed by an arrow.
  Emoji and technical symbols are now counted and reported separately, and the
  emoji class covers text-default emoji that `\p{Emoji_Presentation}` misses.
- **Baselines** embedded the path exactly as passed, so one written from
  `git ls-files` re-reported every finding under `stopslop .`. Paths are now
  normalized on both write and load, so existing baselines keep matching.
- **Column lookup** rescanned from the line start for every diagnostic, so a
  single-line file with hundreds of thousands of findings degraded
  quadratically (a 1.8 MB one-line file with 200k em dashes took 18s). Columns
  now resume from the previous answer on the same line, which brings that file
  to under 3s. Output is unchanged.

## 0.5.0

### Changed

- **SLOP014, SLOP018, SLOP022, SLOP023, SLOP024, SLOP025, and SLOP029 moved
  from Tier A to Tier B.** They stay on by default, so you still see them, but
  a run that used to exit 1 on a stray em dash now exits 0 and prints a
  warning.

  To get the old blocking behavior back, either set `fail-on-tier = "B"`
  (added in 0.6.0, above) to gate on every finding, or keep using
  `--format json` / `--format sarif`, whose output still carries each
  finding's code, and fail a CI step that greps for one of these seven.

- Every rule is enabled by default except SLOP010, which stays behind
  `--check-imports`.
- Three-state severity, `[[custom-rule]]` entries, and SLOP041.

## 0.2.0

- Rule groups, baseline gating, fix hints, and rules SLOP031-040.
