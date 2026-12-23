import json
import os
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from corpus.fetchers import (
    FAIDSET_LABELS,
    VIETNAMESE,
    fetch_hf_text_rows,
    fetch_local_cell,
    parse_beemo_edits,
    parse_mage_src,
)
from corpus.lint import write_cell


class TestHfTextRows(unittest.TestCase):
    ds = {"name": "d", "dataset": "x/y", "text_col": "text"}
    cell = {"label": "ai", "lang": "html", "generator": "g"}

    def fetch(self, rows):
        with mock.patch("corpus.fetchers.cells.hf_rows_sample", return_value=rows):
            return fetch_hf_text_rows(self.ds, self.cell, 10, "cache", False)

    def test_rows_become_text_and_generator(self):
        self.assertEqual(self.fetch([{"text": "<p>a</p>"}]), [("<p>a</p>", {"generator": "g"})])

    def test_a_missing_or_empty_text_column_is_fatal(self):
        with self.assertRaises(SystemExit):
            self.fetch([{"text": "ok"}, {"other": "x"}])
        with self.assertRaises(SystemExit):
            self.fetch([{"text": ""}])

    def test_a_failed_fetch_passes_none_through(self):
        self.assertIsNone(self.fetch(None))


class TestFetchers(unittest.TestCase):
    def test_parse_mage_src(self):
        self.assertEqual(parse_mage_src("cmv_human"), ("cmv", "human"))
        self.assertEqual(parse_mage_src("eli5_machine_topical_text-davinci-003"), ("eli5", "text-davinci-003"))

    def test_vietnamese_letter_detection(self):
        self.assertTrue(VIETNAMESE.search("Ứng dụng giao đồ ăn"))
        self.assertFalse(VIETNAMESE.search("Among its noteworthy features"))
        self.assertEqual(set(FAIDSET_LABELS), {"human", "ai", "ai-collab"})

    def test_parse_beemo_edits(self):
        self.assertEqual(parse_beemo_edits("[{'P1': 'first'}, {'P2': 'second'}]"), ["first", "second"])
        self.assertEqual(parse_beemo_edits("not a literal"), [])
        self.assertEqual(parse_beemo_edits(None), [])

    def test_write_cell_drops_blank_and_whitespace_only_items(self):
        with tempfile.TemporaryDirectory() as tmp:
            counts = write_cell(os.path.join(tmp, "cell"), [
                ("hello world", {"generator": "human"}),
                ("", {"generator": "human"}),
                ("   \n\t  ", {"generator": "human"}),
            ], "py")
            self.assertEqual(counts["files"], 1)
            self.assertEqual(counts["empty"], 2)
            self.assertEqual(next(iter(counts["index"].values()))["words"], 2)

    def test_fetch_local_cell_prefers_the_synth_index_over_the_label(self):
        with tempfile.TemporaryDirectory() as tmp:
            cell_dir = os.path.join(tmp, "synth", "mycell")
            ai_dir = os.path.join(cell_dir, "ai", "python")
            os.makedirs(ai_dir)
            for fname, body in (("00000.py", "print(1)\n"), ("00001.py", "print(2)\n")):
                with open(os.path.join(ai_dir, fname), "w", encoding="utf-8") as fh:
                    fh.write(body)
            indexed_rel = os.path.relpath(os.path.join(ai_dir, "00000.py"), cell_dir).replace(os.sep, "/")
            with open(os.path.join(cell_dir, "index.json"), "w", encoding="utf-8") as fh:
                json.dump({indexed_rel: {"generator": "gpt-4"}}, fh)
            local_gens = sorted(meta["generator"] for _text, meta in fetch_local_cell(ai_dir, 0, "fallback"))
            self.assertEqual(local_gens, ["fallback", "gpt-4"])


if __name__ == "__main__":
    unittest.main()
