import subprocess

from .common import APPLICABLE, PROVENANCE_NOTE, UNSCOREABLE_NOTE, VERIFIED
from .metrics import LOW_SUPPORT, MIN_GENERATOR_FILES, dist
from .tables import detail_table, generator_table, lang_summary_matrix


def has_human(ds):
    return any(c["label"] == "human" for c in ds.get("cells", ()))


def is_verified(ds):
    return has_human(ds) and ds.get("human_provenance") in VERIFIED


def split_by_provenance(names, registry):
    verified = [n for n in names if is_verified(registry[n])]
    return verified, [n for n in names if n not in set(verified)]


def dataset_meta_bullets(name, ds, by_lang, revision, args):
    total_files = sum(c["files"] for by_label in by_lang.values() for c in by_label.values())
    lines = [f"### {name}", ""]
    if ds.get("url"):
        lines.append(f"- Source: {ds['url']}")
    if ds.get("paper"):
        lines.append(f"- Paper: {ds['paper']}")
    lines.append(f"- License: {ds.get('license') or 'not stated on the dataset card'}")
    lines.append(f"- Natural language: {ds.get('natlang') or 'n/a (code)'}")
    if ds.get("generator_years"):
        lines.append(f"- Generators: {ds['generator_years']}")
    if has_human(ds):
        lines.append(f"- Human split: {ds.get('human_provenance') or 'unverified'} "
                     f"({ds.get('human_note') or 'provenance not recorded'})")
    lines.append(f"- Revision: {revision}")
    lines.append(f"- Files fetched: {total_files}")
    for lang, by_label in sorted(by_lang.items()):
        lines.append(f"  - {lang}:")
        for label, cell in sorted(by_label.items()):
            lines.append(f"    - {label}: {cell['files']} ({cell['empty']} blank dropped).")
        for label, cell in sorted(by_label.items()):
            if label == "human":
                continue
            generators = {m.get("generator", "unknown") for m in cell["index"].values()}
            if len(generators) > 1:
                counts = {}
                for m in cell["index"].values():
                    g = m.get("generator", "unknown")
                    counts[g] = counts.get(g, 0) + 1
                lines.append(f"    - {label} generators: {dist(counts)}.")
    proxies = {c["proxy"] for c in ds.get("cells", []) if c.get("proxy")}
    for p in sorted(proxies):
        lines.append(f"- {p}")
    for c in ds.get("caveats", []):
        lines.append(f"- {c}")
    if ds.get("na_rules"):
        lines.append(f"- `n/a` rules on this dataset: {', '.join(sorted(ds['na_rules']))}")
    return lines


def _report_header(datasets_built, revisions, args, not_fetched):
    version = subprocess.run([args.bin, "--version"], capture_output=True, text=True).stdout.strip()
    lines = [
        "## Per-rule hit rate across the corpus registry",
        "",
        f"- Binary: {version}, run as `stopslop <dir> --format json --stats --no-config --select ALL`",
        f"- `--limit`: {args.limit or 'all (0)'}" + (" (a deterministic spread sample, never a reported number, when non-zero and below a dataset's full size)" if args.limit else ""),
    ]
    for name in sorted(datasets_built):
        lines.append(f"- {name} revision: {revisions.get(name, 'n/a')}")
    if not_fetched:
        lines.append(
            "- **Not fetched** (retries exhausted under `--skip-failures`; absent from every "
            f"table below, rerun to fill them from cache): {', '.join(sorted(not_fetched))}"
        )
    return lines


def _how_to_read():
    return [
        "",
        "### How to read this",
        "",
        "- `human hits` is the share of human files where the rule fired. Under \"the rule "
        "firing predicts AI-authored\" that share **is** the false-positive rate.",
        "- `precision @1:1` assumes one ai file per human file, a property of this table's "
        "construction, not of any repository; it re-expresses the two hit rates and carries "
        "no information they do not. `precision @prior` instead uses the raw counts actually "
        "fetched, so it reflects this run's `--limit` and each cell's real population. `n/a` "
        "means neither side fired.",
        "- `lift` is the ai hit rate divided by the human hit rate: `inf` means the rule is "
        "clean on human files here and not on ai ones; `n/a` means neither side fired.",
        "- Findings per KLoC/1k words only mean something read against the hit rate: a high "
        "hit rate next to a modest density is a rule weakly present everywhere, and a low hit "
        "rate next to a high density is a rule that fires hard in a few files.",
        f"- A `*` marks a precision built from fewer than {LOW_SUPPORT} hits in total. Read "
        "those off the counts, not the ratio.",
        "- The `any rule` row is the OR of every applicable rule for that lang, so its "
        "precision tracks the noisiest member rather than the best one; `any Tier A rule` is "
        "the same OR restricted to rules CI actually fails on.",
        "- A hit rate is evidence that the tells appear in that corpus. It is not a claim "
        "that any file is AI-written, and this crate ships no such claim.",
        f"- {UNSCOREABLE_NOTE}",
        "- Hugging Face cells are sampled through `/filter` when the datasets-server index "
        "answers and through a spread `/rows` scan when it does not. Both are deterministic, "
        "and a `scan_*` marker in the page cache pins a scanned cell to the scan on later "
        "runs, so reruns reproduce this file byte for byte; a cold cache under the other "
        "path draws a different sample of the same population.",
        "",
    ]


def _provenance_table(datasets_built, registry):
    lines = [
        "### Which human splits count as human",
        "",
        "A split is read as human only when its text is dated 2019 or earlier "
        "(`pinned-2019`) or was written by identified people under controlled conditions "
        "(`verified-authors`). Every other split is `unverified` and reported below a divider.",
        "",
        "| dataset | human split | source and years | generators |",
        "|---|---|---|---|",
    ]
    for name in sorted(datasets_built):
        ds = registry[name]
        prov = ds.get("human_provenance") or ("ai only" if not has_human(ds) else "unverified")
        lines.append(f"| {name} | {prov} | {ds.get('human_note') or 'n/a'} | {ds.get('generator_years') or 'n/a'} |")
    lines.append("")
    return lines


def _lang_summaries(names, heading, datasets_built, registry, args):
    out = [heading, ""]
    for lang in ("python", "go", "rust", "typescript", "tsx", "html", "css", "prose"):
        if args.langs and lang not in args.langs:
            continue
        matrix = lang_summary_matrix(lang, datasets_built, registry, only=set(names))
        if matrix:
            out += [matrix, ""]
            if lang == "rust":
                out += [
                    "Plain ai Rust in this table, when present, comes only from the "
                    "synthesized `synth-rust` cell; no real-world dataset registered here "
                    "ships plain machine-generated Rust (see the droid caveats below).",
                    "",
                ]
    return out if len(out) > 2 else []


def _per_dataset_detail(verified, unverified, datasets_built, registry, revisions, args):
    lines = ["## Per-dataset detail", ""]
    for name in verified + unverified:
        if unverified and name == unverified[0]:
            lines += ["---", "", PROVENANCE_NOTE, ""]
        ds = registry[name]
        by_lang = datasets_built[name]
        lines += dataset_meta_bullets(name, ds, by_lang, revisions.get(name, "n/a"), args)
        lines.append("")
        for lang, by_label in sorted(by_lang.items()):
            lines.append(f"#### {name} / {lang}")
            lines.append("")
            lines.append(detail_table(by_label, lang, ds.get("na_rules", ())))
            lines.append("")
            ai_cell = by_label.get("ai")
            if ai_cell:
                gt = generator_table(ai_cell, APPLICABLE[lang], ds.get("na_rules", ()))
                if gt:
                    lines.append(f"Per-generator (ai, >= {MIN_GENERATOR_FILES} files, rule >= {LOW_SUPPORT} hits):")
                    lines.append("")
                    lines.append(gt)
                    lines.append("")
        lines.append("")
    return lines


def build_report(datasets_built, revisions, registry, args, not_fetched):
    lines = _report_header(datasets_built, revisions, args, not_fetched)
    lines += _how_to_read()
    verified, unverified = split_by_provenance(sorted(datasets_built), registry)
    lines += _provenance_table(datasets_built, registry)
    lines += _lang_summaries(verified, "## Summary, by lang: verified human splits", datasets_built, registry, args)
    if unverified:
        lines += ["---", "", PROVENANCE_NOTE, ""]
        lines += _lang_summaries(unverified, "## Summary, by lang: unverified human splits", datasets_built, registry, args)
    lines += _per_dataset_detail(verified, unverified, datasets_built, registry, revisions, args)
    return "\n".join(lines).rstrip() + "\n"
