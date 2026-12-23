import os
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from corpus.git import clone_dir_for, fetch_git_pinned_set, git_files, pinned_set_revision, shared_clone_dir


class TestPinnedSetRevision(unittest.TestCase):
    base = {
        "repos": [{"repo": "a/b", "sha": "1"}, {"repo": "c/d", "sha": "2"}],
        "cells": [{"subdir": "src", "glob": "*.tsx"}],
    }

    def test_stable_across_dict_order_and_sensitive_to_every_pin(self):
        reordered = {"cells": self.base["cells"], "repos": self.base["repos"]}
        self.assertEqual(pinned_set_revision(self.base), pinned_set_revision(reordered))
        moved_sha = {**self.base, "repos": [{"repo": "a/b", "sha": "9"}, self.base["repos"][1]]}
        self.assertNotEqual(pinned_set_revision(self.base), pinned_set_revision(moved_sha))
        new_glob = {**self.base, "cells": [{"subdir": "src", "glob": "*.css"}]}
        self.assertNotEqual(pinned_set_revision(self.base), pinned_set_revision(new_glob))
        excluded = {**self.base, "exclude": ("dist/",)}
        self.assertNotEqual(pinned_set_revision(self.base), pinned_set_revision(excluded))


class TestFetchGitPinnedSet(unittest.TestCase):
    def test_pools_files_across_repos_and_labels_each_with_its_origin(self):
        ds = {"name": "d", "repos": [{"repo": "a/b", "sha": "1"}, {"repo": "c/d", "sha": "2"}],
              "exclude": (), "generator": "g"}
        cell = {"label": "ai", "lang": "css", "subdir": "src", "glob": "*.css"}
        with tempfile.TemporaryDirectory() as tmp:
            def clone(url, sha, dest, what, skip_failures):
                os.makedirs(os.path.join(dest, "src"))
                with open(os.path.join(dest, "src", f"{sha}.css"), "w", encoding="utf-8") as fh:
                    fh.write(f"body{sha}")
                return dest
            with mock.patch("corpus.git.git_clone_sha", side_effect=clone):
                items = fetch_git_pinned_set(ds, cell, 10, os.path.join(tmp, "cache", "x"), False)
        self.assertEqual(
            sorted((text, meta["domain"], meta["generator"]) for text, meta in items),
            [("body1", "a/b:src/1.css", "g"), ("body2", "c/d:src/2.css", "g")],
        )

    def test_a_pin_that_fails_to_clone_is_fatal_unless_failures_are_skipped(self):
        ds = {"name": "d", "repos": [{"repo": "a/b", "sha": "1"}], "exclude": ()}
        cell = {"label": "ai", "lang": "css", "subdir": "src", "glob": "*.css"}
        with mock.patch("corpus.git.git_clone_sha", return_value=None):
            self.assertIsNone(fetch_git_pinned_set(ds, cell, 10, "cache/x", True))
            with self.assertRaises(SystemExit):
                fetch_git_pinned_set(ds, cell, 10, "cache/x", False)


class TestGit(unittest.TestCase):
    def test_git_files_globs_and_excludes_without_a_real_clone(self):
        with tempfile.TemporaryDirectory() as tmp:
            os.makedirs(os.path.join(tmp, "src", "sub"))
            os.makedirs(os.path.join(tmp, "src", "sub", "_test"))
            for rel in ("src/a.py", "src/sub/b.py", "src/sub/_test/c.py", "src/notes.md"):
                path = os.path.join(tmp, rel)
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w", encoding="utf-8") as fh:
                    fh.write("x")
            found = git_files(tmp, "src", "*.py", exclude=("_test/",))
            self.assertEqual(found, ["src/a.py", "src/sub/b.py"])

    def test_git_files_reads_a_single_file_root_and_prunes_vcs_and_dependency_dirs(self):
        with tempfile.TemporaryDirectory() as tmp:
            for rel in ("index.html", "src/a.html", "src/node_modules/b.html", "src/.git/c.html"):
                path = os.path.join(tmp, rel)
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w", encoding="utf-8") as fh:
                    fh.write("x")
            self.assertEqual(git_files(tmp, ("src", "index.html"), "*.html"), ["index.html", "src/a.html"])
            self.assertEqual(git_files(tmp, ("src", "index.html"), "*.html", exclude=("index",)), ["src/a.html"])
            self.assertEqual(git_files(tmp, "missing", "*.html"), [])

    def test_clone_dir_is_stable_per_repo_and_ref(self):
        cache_dir = "/tmp/does-not-need-to-exist/cache/go-std"
        a = clone_dir_for({"repo": "https://example.invalid/x", "tag": "v1"}, cache_dir)
        b = clone_dir_for({"repo": "https://example.invalid/x", "tag": "v1"}, cache_dir)
        c = clone_dir_for({"repo": "https://example.invalid/x", "tag": "v2"}, cache_dir)
        self.assertEqual(a, b)
        self.assertNotEqual(a, c)
        self.assertEqual(shared_clone_dir(cache_dir, "r", "t"), shared_clone_dir(cache_dir, "r", "t"))


if __name__ == "__main__":
    unittest.main()
