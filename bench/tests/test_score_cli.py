import argparse
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from corpus.common import RESULTS_SCHEMA
from corpus.orchestrate import carry_over, cell_root, manifest_path

import score_corpus


class TestManifest(unittest.TestCase):
    def test_carry_over(self):
        with tempfile.TemporaryDirectory() as tmp:
            args = argparse.Namespace(dir=tmp, limit=500)
            root = cell_root(args, "x", "human", "python")
            os.makedirs(root)
            with open(os.path.join(root, "00000.py"), "w", encoding="utf-8") as fh:
                fh.write("pass\n")
            with open(f"{root}.index.json", "w", encoding="utf-8") as fh:
                json.dump({"00000.py": {"generator": "human", "words": 1}}, fh)
            with open(manifest_path(args), "w", encoding="utf-8") as fh:
                json.dump({
                    "schema": RESULTS_SCHEMA, "limit": 500, "not_fetched": [],
                    "datasets": {"x": {"revision": "r1", "cells": [
                        {"label": "human", "lang": "python", "ext": "py", "files": 1, "empty": 0},
                    ]}},
                }, fh)

            datasets = {}
            carry_over(args, {"y"}, datasets, [])
            self.assertIn("x", datasets, "a dataset outside this run's selection must be carried forward")

            datasets = {}
            not_fetched = carry_over(args, {"x"}, datasets, ["x/human/python"])
            self.assertIn("x", datasets, "a selected dataset whose refresh produced nothing must be restored")
            self.assertEqual(not_fetched, [], "a restored cell must not also read as not-fetched")

            with self.assertRaises(SystemExit):
                carry_over(argparse.Namespace(dir=tmp, limit=300), {"x"}, {}, ["x/human/python"])


class TestCli(unittest.TestCase):
    def test_parse_local_accepts_the_documented_spec(self):
        self.assertEqual(score_corpus.parse_local("name=dir:human:python"), ("name", "dir", "human", "python"))

    def test_parse_local_rejects_malformed_specs(self):
        for bad_spec in ("no-equals-sign", "name=dir:onlylabel", "name=dir:human:notalang"):
            with self.subTest(spec=bad_spec):
                with self.assertRaises(SystemExit):
                    score_corpus.parse_local(bad_spec)


if __name__ == "__main__":
    unittest.main()
