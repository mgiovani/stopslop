import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from corpus.common import APPLICABLE, PROVENANCE
from corpus.registry import CELL_KINDS, DATASETS, DATASET_KINDS
from corpus.report import has_human, is_verified, split_by_provenance


class TestRegistry(unittest.TestCase):
    def test_every_dataset_declares_a_consistent_human_split(self):
        for name, ds in DATASETS.items():
            prov = ds.get("human_provenance")
            with self.subTest(dataset=name):
                if has_human(ds):
                    self.assertIn(prov, PROVENANCE)
                    self.assertTrue(ds.get("human_note"))
                else:
                    self.assertIsNone(prov)
                    self.assertFalse(ds.get("human_note"))
                self.assertIn(ds["kind"], CELL_KINDS + DATASET_KINDS + ("local",))

    def test_is_verified_needs_both_a_human_split_and_a_cleared_bar(self):
        self.assertTrue(is_verified({"cells": [{"label": "human"}], "human_provenance": "pinned-2019"}))
        self.assertFalse(is_verified({"cells": [{"label": "human"}], "human_provenance": "unverified"}))
        self.assertFalse(is_verified({"cells": [{"label": "ai"}], "human_provenance": "pinned-2019"}))

    def test_split_by_provenance(self):
        verified, unverified = split_by_provenance(["cpython-lib", "droid"], DATASETS)
        self.assertEqual(verified, ["cpython-lib"])
        self.assertEqual(unverified, ["droid"])


class TestApplicableDesign(unittest.TestCase):
    RULES_DOC = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))),
                             "docs", "rules.md")
    DOC_LANGS = {"CSS": "css", "HTML": "html", "TSX": "tsx"}

    def documented_design_langs(self):
        found = {}
        with open(self.RULES_DOC, encoding="utf-8") as fh:
            for line in fh:
                cells = [c.strip() for c in line.split("|")]
                if len(cells) > 5 and cells[1].startswith("SLOP") and cells[2] == "design":
                    names = {n.strip() for n in cells[5].split(",")}
                    found[cells[1]] = {self.DOC_LANGS[n] for n in names if n in self.DOC_LANGS}
        return found

    def test_applicable_matches_the_documented_languages_of_every_design_rule(self):
        documented = self.documented_design_langs()
        self.assertEqual(sorted(documented), ["SLOP052", "SLOP053", "SLOP054", "SLOP055", "SLOP056",
                                              "SLOP063", "SLOP064", "SLOP065", "SLOP066", "SLOP067",
                                              "SLOP070", "SLOP071", "SLOP072"])
        for code, langs in documented.items():
            applicable = {lang for lang in self.DOC_LANGS.values() if code in APPLICABLE[lang]}
            self.assertEqual(applicable, langs, code)


if __name__ == "__main__":
    unittest.main()
