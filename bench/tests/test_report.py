import argparse
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from corpus.registry import DATASETS
from corpus.report import build_report
from corpus.results import parse_rules, results_payload, scoreboard


class TestScoreboard(unittest.TestCase):
    def test_pools_human_and_ai_and_ranks_the_firing_datasets(self):
        applicable = {"python": ("SLOP003",)}
        dataset_meta_by_name = {"human-ds": {"verified": True}, "ai-ds": {"verified": False}}
        cells = [
            {"dataset": "human-ds", "label": "human", "lang": "python", "files": 100, "rules": {}},
            {"dataset": "ai-ds", "label": "ai", "lang": "python", "files": 100,
             "rules": {"SLOP003": {"files": 20, "findings": 25}}},
        ]
        rows = scoreboard(cells, applicable, {"SLOP003": {}}, {}, dataset_meta_by_name)
        self.assertEqual(len(rows), 1)
        row = rows[0]
        self.assertEqual(row["code"], "SLOP003")
        self.assertEqual(row["h"], {"f": 0, "t": 100, "r": 0.0})
        self.assertEqual(row["a"], {"f": 20, "t": 100, "r": 20.0})
        self.assertEqual(row["b"], {"f": 0, "t": 100, "r": 0.0}, "the lone human cell has no ai counterpart, so it is unpaired")
        self.assertIsNone(row["lift"], "a zero human rate is Infinity in JS, collapsed to None here")
        self.assertEqual(row["verdict"], "sep")
        self.assertEqual(row["ds_hits"], ["ai-ds"])
        self.assertEqual(row["any"], 20)

    def test_na_rules_exclude_a_cell_from_pooling(self):
        applicable = {"python": ("SLOP003",)}
        dataset_meta_by_name = {"ai-ds": {"verified": False}}
        cells = [{"dataset": "ai-ds", "label": "ai", "lang": "python", "files": 100,
                  "rules": {"SLOP003": {"files": 20, "findings": 25}}}]
        rows = scoreboard(cells, applicable, {"SLOP003": {}}, {"ai-ds": ["SLOP003"]}, dataset_meta_by_name)
        self.assertEqual(rows[0]["a"], {"f": 0, "t": 0, "r": 0.0}, "na_rules excludes the cell from pooling")
        self.assertEqual(rows[0]["ds_hits"], ["ai-ds"])
        self.assertEqual(rows[0]["any"], 20)


class TestReportResults(unittest.TestCase):
    def test_parse_rules(self):
        self.assertEqual(
            parse_rules("| SLOP001 | artifact | Elision | A, on | Python, Go | en | drops code |\n"),
            {"SLOP001": {"group": "artifact", "name": "Elision", "tier": "A", "default": "on",
                         "langs": "Python, Go", "natlangs": "en", "desc": "drops code"}},
        )
        self.assertEqual(
            parse_rules("| SLOP045 | format | Uniform | C, off | Rust | en | flat |\n")["SLOP045"]["tier"], "C",
        )

    def test_results_payload_survives_json_dumps(self):
        fake_cell = {
            "files": 2, "empty": 0, "index": {"00000.py": {"generator": "gpt-4", "words": 3}},
            "hits": {"SLOP003": {"00000.py"}}, "totals": {"SLOP003": 1},
            "stats": {"files": 2, "skipped": 0, "lines": 9}, "words_total": 3,
            "tier_a_hits": {"00000.py"}, "any_hits": {"00000.py"},
            "msgs": {"SLOP003": {"stray markdown code fence in source file": {"00000.py"}}},
            "examples": {"SLOP003": [{"file": "00000.py", "line": 1, "col": 1, "message": "m",
                                      "fix": None, "meta": {}, "more": 0, "snippet": [[1, "```py", True]]}]},
        }
        fake_args = argparse.Namespace(bin="/usr/bin/true", limit=500, dir=".")
        payload = results_payload({"aigcodeset": {"python": {"ai": fake_cell}}}, {"aigcodeset": "abc"},
                                  DATASETS, fake_args, {"SLOP003": {"tier": "A"}}, ["x/y/z"])
        dumped = json.loads(json.dumps(payload))
        self.assertEqual(dumped["cells"][0]["rules"], {"SLOP003": {"files": 1, "findings": 1}})
        self.assertEqual(payload["cells"][0]["msgs"]["SLOP003"], {"stray markdown code fence in source file": 1})
        self.assertIn("scoreboard", dumped, "the scoreboard must round-trip through JSON too")

    def test_build_report_smoke(self):
        fake_registry = {
            "fake-ds": {
                "url": "https://example.invalid/fake-ds", "paper": None, "license": "MIT",
                "natlang": None, "generator_years": None,
                "human_provenance": "pinned-2019", "human_note": "fabricated for the smoke test",
                "caveats": [], "cells": [{"label": "human", "lang": "python"}, {"label": "ai", "lang": "python"}],
            },
        }
        fake_cell = {
            "files": 2, "empty": 0, "index": {"00000.py": {"generator": "human", "words": 3}},
            "hits": {}, "totals": {}, "stats": {"files": 2, "skipped": 0, "lines": 9},
            "words_total": 3, "tier_a_hits": set(), "any_hits": set(), "msgs": {}, "examples": {},
        }
        datasets_built = {"fake-ds": {"python": {"human": fake_cell, "ai": fake_cell}}}
        args = argparse.Namespace(bin="/usr/bin/true", limit=500, langs=None)
        report = build_report(datasets_built, {"fake-ds": "abc123"}, fake_registry, args, [])
        self.assertIn("## Per-rule hit rate across the corpus registry", report)
        self.assertIn("### fake-ds", report)
        self.assertIn("## Per-dataset detail", report)


if __name__ == "__main__":
    unittest.main()
