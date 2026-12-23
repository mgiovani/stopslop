import argparse
import json
import os
import sys

from analysis.candidates import candidate_rows, load_candidates
from analysis.cells import cell_class, selected_cells
from analysis.messages import message_rows
from analysis.phrases import phrase_examples, phrase_groups
from analysis.report import build_analysis_report
from analysis.self_check import self_check


def main():
    ap = argparse.ArgumentParser(description="Deterministic analysis over the corpus `bench/score_corpus.py` materialized and scored.")
    ap.add_argument("--dir", default="target/corpus", help="corpus root written by score_corpus.py")
    ap.add_argument("--results", default="target/corpus/results.json", help="results.json from score_corpus.py")
    ap.add_argument("--candidates", default="bench/candidates.toml", help="candidate table to measure")
    ap.add_argument("--json", help="write analysis.json to this path")
    ap.add_argument("--report", help="write the markdown report here instead of stdout")
    ap.add_argument("--only", help="comma-separated passes: candidates, messages, phrases")
    ap.add_argument("--langs", help="comma-separated langs to restrict to")
    ap.add_argument("--datasets", help="comma-separated dataset names to restrict to")
    ap.add_argument("--self-check", action="store_true", help="assert the scanners and exit")
    args = ap.parse_args()
    if args.self_check:
        return self_check()
    args.langs = set(args.langs.split(",")) if args.langs else None
    args.datasets = set(args.datasets.split(",")) if args.datasets else None
    passes = set((args.only or "candidates,messages,phrases").split(","))
    unknown = passes - {"candidates", "messages", "phrases"}
    if unknown:
        raise SystemExit(f"--only: unknown pass(es) {sorted(unknown)}")

    if not os.path.exists(args.results):
        raise SystemExit(f"{args.results}: no results; run just corpus-score first")
    with open(args.results, encoding="utf-8") as fh:
        results = json.load(fh)
    data = load_candidates(args.candidates)
    cells = selected_cells(results, args)
    verified = sorted({c["dataset"] for c in cells if cell_class(results, c) == "human"})
    unverified = sorted({c["dataset"] for c in cells if cell_class(results, c) == "human-unverified"})

    payload = {"schema": results["schema"], "limit": results["limit"], "cells": len(cells),
               "verified": verified, "unverified": unverified,
               "provenance_note": results["provenance_note"],
               "candidates_data": {k: v for k, v in data.items() if k != "candidate"}}
    if "candidates" in passes:
        payload["candidates"] = candidate_rows(results, args.dir, data, args)
        sys.stderr.write(f"candidates: {len(payload['candidates'])} measured\n")
    if "messages" in passes:
        payload["messages"] = message_rows(results, args)
        sys.stderr.write(f"messages: {len(payload['messages'])} rules\n")
    if "phrases" in passes:
        payload["phrases"] = phrase_examples(results, args.dir, phrase_groups(results, args.dir, args))
        sys.stderr.write(f"phrases: {sum(len(g['phrases']) for g in payload['phrases'])} kept\n")

    out = build_analysis_report(payload)
    if args.report:
        with open(args.report, "w", encoding="utf-8") as fh:
            fh.write(out)
    else:
        sys.stdout.write(out)
    if args.json:
        with open(args.json, "w", encoding="utf-8") as fh:
            json.dump(payload, fh, ensure_ascii=False, sort_keys=True)
            fh.write("\n")


if __name__ == "__main__":
    main()
