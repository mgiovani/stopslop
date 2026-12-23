# numbered names under target/ dodge test-path skips
import argparse
import json
import os
import sys
import unittest

from corpus.common import EXT
from corpus.lint import read_cell
from corpus.orchestrate import (
    cell_root, dataset_revision, fetch_dataset, manifest_path, read_manifest, score_dataset,
    write_manifest,
)
from corpus.registry import DATASETS, discover_synth_datasets
from corpus.report import build_report
from corpus.results import load_rules, results_payload


def self_check():
    here = os.path.dirname(os.path.abspath(__file__))
    suite = unittest.defaultTestLoader.discover(os.path.join(here, "tests"), top_level_dir=here)
    result = unittest.TextTestRunner(verbosity=0).run(suite)
    if not result.wasSuccessful():
        raise SystemExit(1)
    print("ok")


def parse_local(spec):
    name, sep, rest = spec.partition("=")
    parts = rest.rsplit(":", 2) if sep else []
    if not sep or not name or len(parts) != 3 or not all(parts):
        raise SystemExit(f"--local {spec!r}: expected NAME=DIR:LABEL:LANG")
    directory, label, lang = parts
    if lang not in EXT:
        raise SystemExit(f"--local {spec!r}: lang {lang!r} is not one of {sorted(EXT)}")
    return name, directory, label, lang


def main():
    ap = argparse.ArgumentParser(description="Per-rule hit rate for the registered rules across a labelled human-vs-AI corpus registry.")
    ap.add_argument("--bin", default="target/release/stopslop", help="stopslop binary to lint each cell with")
    ap.add_argument("--dir", default="target/corpus",
                     help="corpus root: cache/<dataset>/ plus a rebuilt <dataset>/<label>/<lang>/ per cell")
    ap.add_argument("--limit", type=int, default=500,
                     help="rows per cell, spread-sampled; 0 = all (default 500)")
    ap.add_argument("--datasets", help="comma-separated dataset names (default: all registered)")
    ap.add_argument("--langs", help="comma-separated langs to restrict to")
    ap.add_argument("--natlangs", help="comma-separated natlangs to restrict datasets to")
    ap.add_argument("--report", help="write the report to this path instead of stdout")
    ap.add_argument("--local", action="append", default=[],
                     help="NAME=DIR:LABEL:LANG, repeatable")
    ap.add_argument("--skip-failures", action="store_true",
                     help="mark a cell 'not fetched' on exhausted retries instead of exiting")
    ap.add_argument("--fetch-only", action="store_true",
                     help="materialize every cell and write <dir>/fetched.json, then exit")
    ap.add_argument("--no-fetch", action="store_true",
                     help="score the cells <dir>/fetched.json lists; no network, no rewrite")
    ap.add_argument("--json", help="write results.json (rules, cells, per-message tallies, flagged lines)")
    ap.add_argument("--rules-doc", default="docs/rules.md", help="Markdown file holding the rule table")
    ap.add_argument("--self-check", action="store_true", help="assert the metric math and exit")
    args = ap.parse_args()
    if args.self_check:
        return self_check()
    if args.fetch_only and args.no_fetch:
        raise SystemExit("--fetch-only and --no-fetch are opposites; pass at most one")
    args.langs = set(args.langs.split(",")) if args.langs else None
    args.natlangs = set(args.natlangs.split(",")) if args.natlangs else None

    os.makedirs(os.path.join(args.dir, "cache"), exist_ok=True)
    registry = dict(DATASETS)
    registry.update(discover_synth_datasets(args.dir))
    for spec in args.local:
        name, directory, label, lang = parse_local(spec)
        registry[name] = {
            "kind": "local", "natlang": None, "url": None, "paper": None, "license": None,
            "human_provenance": "unverified",
            "human_note": f"local corpus at {directory}, provenance unknown to this script",
            "caveats": [f"local corpus at {directory}"],
            "cells": [{"label": label, "lang": lang, "dir": directory}],
        }
    manifest = read_manifest(args) if args.no_fetch else None
    if manifest:
        for name, entry in manifest["datasets"].items():
            if name not in registry and entry.get("registry"):
                registry[name] = entry["registry"]
        args.limit = manifest["limit"]

    if args.datasets:
        wanted = set(args.datasets.split(","))
        missing = wanted - set(registry)
        if missing:
            raise SystemExit(f"unknown dataset(s): {sorted(missing)}")
        selected = {n: registry[n] for n in wanted}
    else:
        selected = dict(registry)

    if args.natlangs:
        selected = {n: ds for n, ds in selected.items() if (ds.get("natlang") or "n/a") in args.natlangs}
    if manifest:
        selected = {n: ds for n, ds in selected.items() if n in manifest["datasets"]}

    fetched, datasets_built, revisions, not_fetched = {}, {}, {}, []
    for name in sorted(selected):
        ds = selected[name]
        if manifest:
            written = {(c["label"], c["lang"]): read_cell(cell_root(args, name, c["label"], c["lang"]), c["empty"])
                       | {"ext": c["ext"]}
                       for c in manifest["datasets"][name]["cells"]
                       if not args.langs or c["lang"] in args.langs}
            revisions[name] = manifest["datasets"][name]["revision"]
        else:
            written, skipped = fetch_dataset(name, ds, args)
            not_fetched += skipped
            if written:
                revisions[name] = dataset_revision(name, ds, args)
        if not written:
            continue
        fetched[name] = written
        if not args.fetch_only:
            datasets_built[name] = score_dataset(name, ds, written, args)

    if manifest:
        not_fetched = manifest["not_fetched"]
    if args.fetch_only:
        payload = write_manifest(args, fetched, revisions, selected, not_fetched, selected)
        cells = sum(len(d["cells"]) for d in payload["datasets"].values())
        sys.stderr.write(f"fetched {cells} cells across {len(payload['datasets'])} datasets "
                         f"-> {manifest_path(args)}\n")
        return
    if not manifest:
        write_manifest(args, fetched, revisions, selected, not_fetched, selected)

    out = build_report(datasets_built, revisions, selected, args, not_fetched)
    if args.report:
        with open(args.report, "w", encoding="utf-8") as fh:
            fh.write(out)
    else:
        sys.stdout.write(out)
    if args.json:
        rules = load_rules(args.bin, args.rules_doc)
        payload = results_payload(datasets_built, revisions, selected, args, rules, not_fetched)
        with open(args.json, "w", encoding="utf-8") as fh:
            json.dump(payload, fh, ensure_ascii=False, sort_keys=True)
            fh.write("\n")
        sys.stderr.write(f"{args.json}: {len(payload['cells'])} cells, {len(rules)} rules\n")


if __name__ == "__main__":
    main()
