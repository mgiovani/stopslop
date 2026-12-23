import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from corpus.lint import message_tally, normalize_message, read_cell, tally, write_cell


class TestLintTallyMessages(unittest.TestCase):
    def test_tally_keys_on_the_bare_filename(self):
        hits, totals = tally([
            {"code": "SLOP001", "path": "/a/00001.py"},
            {"code": "SLOP001", "path": "/b/00001.py"},
            {"code": "SLOP002", "path": "/a/00002.py"},
        ])
        self.assertEqual(hits["SLOP001"], {"00001.py"})
        self.assertEqual(totals, {"SLOP001": 2, "SLOP002": 1})

    def test_normalize_message(self):
        self.assertEqual(
            normalize_message("SLOP039", "`newClient` only forwards to `client`"),
            "`X` only forwards to `X`",
        )
        self.assertEqual(
            normalize_message("SLOP037", "`ioutil.ReadFile` has a direct `os`/`io` replacement"),
            "`ioutil.ReadFile` has a direct `os`/`io` replacement",
        )
        self.assertEqual(
            normalize_message("SLOP037", "`sha256sum` ran on 3 files"), "`sha256sum` ran on N files",
            "a digit inside a KEEP_BACKTICKS span must survive; only the digit outside it collapses",
        )
        self.assertEqual(
            normalize_message("SLOP033", "sentence runs 51 words; split it"), "sentence runs N words; split it",
        )
        self.assertEqual(
            normalize_message("SLOP027", 'filler phrase repeated: "in order to" appears multiple times'),
            'filler phrase repeated: "in order to" appears multiple times',
        )

    def test_message_tally_groups_by_normalized_shape(self):
        msgs = message_tally([
            {"code": "SLOP033", "path": "/a/1.md", "message": "sentence runs 51 words; split it"},
            {"code": "SLOP033", "path": "/a/2.md", "message": "sentence runs 62 words; split it"},
            {"code": "SLOP033", "path": "/a/2.md", "message": "sentence runs 71 words; split it"},
        ])
        self.assertEqual(msgs, {"SLOP033": {"sentence runs N words; split it": {"1.md", "2.md"}}})

    def test_read_cell_matches_the_walk_exactly(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = os.path.join(tmp, "cell")
            write_cell(root, [("a", {"generator": "human"}), ("b", {"generator": "human"})], "py")
            with open(os.path.join(root, ".DS_Store"), "w", encoding="utf-8") as fh:
                fh.write("junk")
            self.assertEqual(read_cell(root, 3)["files"], 2)
            self.assertEqual(read_cell(root, 3)["empty"], 3)
            os.remove(os.path.join(root, "00001.py"))
            with self.assertRaises(SystemExit) as ctx:
                read_cell(root, 0)
            self.assertIn("disagree", str(ctx.exception))


if __name__ == "__main__":
    unittest.main()
