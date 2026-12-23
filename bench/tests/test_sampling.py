import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from corpus.common import APPLICABLE, EXT, sample_indices
from corpus.hf import (
    _looks_retryable,
    _paged_rows,
    _windows_overlap,
    hf_get_cached,
    scan_order,
    spread_page_offsets,
    where_predicate,
)
from corpus.registry import DATASETS


class TestSampling(unittest.TestCase):
    def test_sample_indices(self):
        self.assertEqual(sample_indices(10, 0), list(range(10)))
        self.assertEqual(sample_indices(10, 20), list(range(10)))
        self.assertEqual(sample_indices(10, 5), [0, 2, 4, 6, 8])
        self.assertEqual(len(sample_indices(1000, 7)), 7)
        self.assertEqual(sample_indices(1000, 7), sorted(set(sample_indices(1000, 7))))

    def test_spread_page_offsets(self):
        sparse = spread_page_offsets(100000, 5)
        self.assertEqual(len(sparse), 5)
        self.assertFalse(_windows_overlap(sparse))
        self.assertTrue(any(offset for offset, _ in sparse), "a spread sample must not read the literal head")
        single = spread_page_offsets(100000, 1)
        self.assertNotEqual(single[0][0], 0, "a single page must still center, not read offset 0")
        dense = spread_page_offsets(250, 3)
        self.assertFalse(_windows_overlap(dense))
        self.assertEqual(sum(length for _, length in dense), 250, "full coverage must not drop rows")

    def test_ext_and_applicable_share_the_same_langs(self):
        self.assertEqual(set(EXT), set(APPLICABLE))


class TestHfPaging(unittest.TestCase):
    def test_where_predicate_round_trips(self):
        keep = where_predicate("\"Language\"='Go' and \"Label\"<>'HUMAN_GENERATED'")
        self.assertTrue(keep({"Language": "Go", "Label": "MACHINE_GENERATED"}))
        self.assertFalse(keep({"Language": "Go", "Label": "HUMAN_GENERATED"}))
        self.assertFalse(keep({"Language": "Rust", "Label": "MACHINE_GENERATED"}))
        label_is_one = where_predicate('"label"=1')
        self.assertTrue(label_is_one({"label": 1}))
        self.assertTrue(label_is_one({"label": "1"}))
        self.assertFalse(label_is_one({"label": 0}))

    def test_every_registered_where_clause_is_scannable(self):
        for spec in DATASETS.values():
            for cell in spec.get("cells", []):
                if "where" in cell:
                    where_predicate(cell["where"])  # must not raise

    def test_unsupported_where_clause_is_rejected(self):
        with self.assertRaises(SystemExit):
            where_predicate("\"a\" LIKE 'b%'")

    def test_scan_order_is_a_permutation_that_avoids_the_head(self):
        self.assertEqual(sorted(scan_order(7)), list(range(7)))
        self.assertNotEqual(scan_order(7)[:2], [0, 1], "the scan must not walk the head first")

    def test_paged_rows_dedupes_overlapping_boundaries(self):
        calls = []

        def fake_call_page(offset, length):
            base = 0 if not calls else 50
            calls.append((offset, length))
            return {"rows": [{"row_idx": base + i, "row": base + i} for i in range(100)]}

        self.assertEqual(_paged_rows(fake_call_page, 300, 150, False), list(range(150)))

    def test_looks_retryable(self):
        self.assertIs(_looks_retryable(b'{"error": "index is loading"}'), True)
        self.assertIs(_looks_retryable(b'{"rows": []}'), False)
        self.assertIs(_looks_retryable(b"not json"), False)
        self.assertIs(_looks_retryable(b"[1, 2, 3]"), False)
        self.assertIs(_looks_retryable(b"\x80\x81\x82\x83"), False)

    def test_hf_get_cached_short_circuits_on_a_cache_hit(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache_path = os.path.join(tmp, "cached.json")
            with open(cache_path, "w", encoding="utf-8") as fh:
                json.dump({"ok": True}, fh)
            cached = hf_get_cached("https://definitely-not-a-real-host.invalid/x", cache_path, "test", False)
            self.assertEqual(cached, {"ok": True})


if __name__ == "__main__":
    unittest.main()
