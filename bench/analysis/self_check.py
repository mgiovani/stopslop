import argparse
import os
import re

from .candidates import (
    candidate_langs,
    candidate_natlangs,
    candidate_verdict,
    cell_has_comments,
    cell_matches_natlangs,
    compile_candidate,
    load_candidates,
)
from .cells import cell_class
from .messages import message_rows
from .phrases import BPE_MARKERS, file_ngrams, tokenize
from .report import verdict_sort_key
from .scan import CODE_LANGS, blank_strings, comment_lines, paragraph_blocks, scope_lines


# --------------------------------------------------------------------------------------
# Self-check + CLI.
# --------------------------------------------------------------------------------------

def _check_comment_scanning():
    blanked = blank_strings('x = "a # b"  # real', "python")
    assert blanked == "x =          # real" and len(blanked) == len('x = "a # b"  # real')
    assert blank_strings('s = """\nline\n"""\n', "python").count("\n") == 3
    assert comment_lines("# lead\nx = 1  # trail\n", "python") == [(1, "lead"), (2, "trail")]
    assert comment_lines('x = "// not a comment"\n// yes\n', "typescript") == [(2, "yes")]
    assert comment_lines("/* one\n * two */\nlet x = 1\n", "typescript") == [(1, "one"), (2, "two")]
    assert comment_lines("code\n", "prose") == []

    assert comment_lines("x = 1  # Django's default apps\nx = 2\n# real comment\n", "python") == [
        (1, "Django's default apps"), (3, "real comment")]
    assert comment_lines("let s = 1  // it's fine\nlet t = 2\n// real comment\n", "typescript") == [
        (1, "it's fine"), (3, "real comment")]
    assert comment_lines("/* it's a note */\nlet x = 1\n// after\n", "typescript") == [
        (1, "it's a note"), (3, "after")]
    assert comment_lines('const usage = `see https://x.io for // details`\n// real\n', "go") == [(2, "real")]

    assert paragraph_blocks("a\n\nb\nc\n") == [(1, "a"), (3, "b\nc")]
    assert scope_lines("a\nb\nc\nd\n", "prose", "file-first-line") == [(1, "a"), (2, "b"), (3, "c")]
    assert scope_lines("first\n\nlast one\n", "prose", "last-block") == [(3, "last one")]
    assert scope_lines("only\n", "prose", "line") == [(1, "only")]
    assert scope_lines("a\n\nb\n", "prose", "file") == [(2, "2 lines")], "file scope counts non-blank lines"


def _check_candidate_scoping():
    assert candidate_langs({"langs": "code", "name": "x"}) == set(CODE_LANGS)
    assert candidate_langs({"langs": "prose", "name": "x"}) == {"prose"}
    assert candidate_langs({"langs": "python, go", "name": "x"}) == {"python", "go"}

    assert candidate_natlangs({"natlangs": "en"}) == {"en"}
    assert candidate_natlangs({"natlangs": "pt-BR"}) == {"pt"}
    assert candidate_natlangs({"natlangs": "en, pt-BR"}) == {"en", "pt"}
    assert candidate_natlangs({}) is None
    nat_results = {"datasets": {"en-ds": {"natural_language": "en"}, "pt-ds": {"natural_language": "pt"},
                                "code-ds": {"natural_language": "n/a (code)"}}}
    assert cell_matches_natlangs(nat_results, {"dataset": "en-ds"}, {"en"}) is True
    assert cell_matches_natlangs(nat_results, {"dataset": "pt-ds"}, {"en"}) is False, \
        "a prose candidate scoped to natlangs=en must not count a pt-BR dataset's cells"
    assert cell_matches_natlangs(nat_results, {"dataset": "code-ds"}, {"en"}) is True, \
        "a code dataset states no natural language, so a natlangs restriction cannot exclude it"
    assert cell_matches_natlangs(nat_results, {"dataset": "pt-ds"}, None) is True


def _check_phrase_tokenizing():
    assert tokenize("It's a test, isn't it?") == ["it's", "a", "test", "isn't", "it"]
    assert tokenize("ĠconclusionĊthe end") == ["conclusion", "the", "end"]
    assert file_ngrams(["a b a b"], 2) == {("a", "b"), ("b", "a")}
    assert re.compile(r"\bthe end\b").search(BPE_MARKERS.sub(" ", "ĠconclusionĊthe end"))


def _check_candidate_verdict():
    assert candidate_verdict({"rate": 0.0, "hit": 0, "files": 10}, {"rate": 0.0, "hit": 0, "files": 10}) == "too few hits"
    assert candidate_verdict({"rate": 0.0, "hit": 0, "files": 100}, {"rate": 5.0, "hit": 50, "files": 1000}) == "separates"
    assert candidate_verdict({"rate": 2.0, "hit": 20, "files": 1000}, {"rate": 8.0, "hit": 80, "files": 1000}) == "separates"
    assert candidate_verdict({"rate": 4.0, "hit": 40, "files": 1000}, {"rate": 4.0, "hit": 40, "files": 1000}) == "at chance"
    assert candidate_verdict({"rate": 9.0, "hit": 90, "files": 1000}, {"rate": 2.0, "hit": 20, "files": 1000}) == "leans human"

    fake_rows = [
        {"measured": {"verdict": "too few hits", "lift": "inf"}},
        {"measured": {"verdict": "leans AI", "lift": 2.5}},
        {"measured": {"verdict": "separates", "lift": 5.0}},
    ]
    assert [r["measured"]["verdict"] for r in sorted(fake_rows, key=verdict_sort_key)] == [
        "separates", "leans AI", "too few hits"]


def _check_cell_classification():
    results = {
        "datasets": {"pinned": {"human_provenance": "pinned-2019"}, "recent": {"human_provenance": "unverified"}},
        "na_rules": {"codet_m4": ["SLOP042", "SLOP043"]},
    }
    assert cell_class(results, {"dataset": "pinned", "label": "human"}) == "human"
    assert cell_class(results, {"dataset": "recent", "label": "human"}) == "human-unverified"
    assert cell_class(results, {"dataset": "recent", "label": "ai"}) == "ai"
    assert cell_class(results, {"dataset": "recent", "label": "ai-paraphrased"}) == "ai-variant"
    assert not cell_has_comments(results, {"dataset": "codet_m4"}), \
        "codet_m4 strips every comment; a comment-scope candidate must skip its cells"
    assert cell_has_comments(results, {"dataset": "pinned"})


def _check_candidates_toml():
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    data = load_candidates(os.path.join(here, "candidates.toml"))
    by_name = {c["name"]: c for c in data["candidate"]}
    for cand in data["candidate"]:
        compile_candidate(cand)
    backslash_n = next(c for c in data["candidate"] if "backslash-n" in c["name"])
    assert backslash_n["regex"] == "\\\\n\\\\n", backslash_n["regex"]
    assert compile_candidate(backslash_n).search("ends here.\\n\\nAnd then")
    assert not compile_candidate(backslash_n).search("ends here.\n\nAnd then")
    narrated = compile_candidate(by_name[next(n for n in by_name if n.startswith("Narrated"))])
    assert narrated.search("Implementation of the parser would go here")
    assert not narrated.search("thereby avoiding the copy"), "bare `here` must keep its word boundary"
    fence = compile_candidate(by_name[next(n for n in by_name if n.startswith("Bare fence"))])
    assert fence.search("python  ") and fence.search(" rust,") and not fence.search("go func main() {")


def _check_message_rows():
    msg = "robotic rhythm: three or more sentences open with `X`"
    rows = message_rows({
        "cells": [
            {"dataset": "pinned", "label": "human", "lang": "prose", "files": 100, "msgs": {"SLOP030": {msg: 4}}},
            {"dataset": "recent", "label": "ai", "lang": "prose", "files": 100, "msgs": {"SLOP030": {msg: 40}}},
            {"dataset": "recent", "label": "human", "lang": "prose", "files": 100, "msgs": {"SLOP030": {msg: 90}}},
            {"dataset": "pinned", "label": "human", "lang": "python", "files": 500, "msgs": {}},
        ],
        "datasets": {"pinned": {"human_provenance": "pinned-2019"}, "recent": {"human_provenance": "unverified"}},
        "applicable": {"prose": ["SLOP030"], "python": ["SLOP006"]},
        "na_rules": {},
    }, argparse.Namespace(langs=None, datasets=None))
    assert rows[0]["messages"][0]["human"] == 4 and rows[0]["messages"][0]["ai"] == 40, \
        "an unverified human split must not enter the pooled human count"
    assert rows[0]["human_files"] == 100, "a prose rule's denominator must exclude the code cells"

    floor_rows = message_rows({
        "cells": [
            {"dataset": "pinned", "label": "human", "lang": "prose", "files": 1000,
             "msgs": {"SLOP030": {"common": 50, "rare": 3}}},
            {"dataset": "recent", "label": "ai", "lang": "prose", "files": 1000,
             "msgs": {"SLOP030": {"common": 60, "rare": 2}}},
        ],
        "datasets": {"pinned": {"human_provenance": "pinned-2019"}, "recent": {"human_provenance": "unverified"}},
        "applicable": {"prose": ["SLOP030"]},
        "na_rules": {},
    }, argparse.Namespace(langs=None, datasets=None))
    assert [m["message"] for m in floor_rows[0]["messages"]] == ["common"], floor_rows[0]["messages"]
    assert floor_rows[0]["folded"] == 1


def self_check():
    _check_comment_scanning()
    _check_candidate_scoping()
    _check_phrase_tokenizing()
    _check_candidate_verdict()
    _check_cell_classification()
    _check_candidates_toml()
    _check_message_rows()
    print("ok")
