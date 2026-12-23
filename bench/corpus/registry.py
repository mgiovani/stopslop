import os

from .datasets.code import CODE_DATASETS
from .datasets.english import ENGLISH_DATASETS
from .datasets.html_pages import HTML_PAGE_DATASETS
from .datasets.portuguese import PORTUGUESE_DATASETS
from .datasets.source_trees import SOURCE_TREE_DATASETS
from .datasets.ui import UI_DATASETS

DATASETS = {
    **CODE_DATASETS,
    **SOURCE_TREE_DATASETS,
    **HTML_PAGE_DATASETS,
    **ENGLISH_DATASETS,
    **PORTUGUESE_DATASETS,
    **UI_DATASETS,
}

SYNTH_CELLS = {
    "synth-pt-wiki": {"lang": "prose", "natlang": "pt"},
    "synth-pt-essay": {"lang": "prose", "natlang": "pt"},
    "synth-tsx": {"lang": "tsx", "natlang": None},
    "synth-ts": {"lang": "typescript", "natlang": None},
    "synth-en-readme": {"lang": "prose", "natlang": "en"},
    "synth-rust": {"lang": "rust", "natlang": None},
}


def discover_synth_datasets(root):
    found = {}
    for name, spec in SYNTH_CELLS.items():
        cell_dir = os.path.join(root, "synth", name, "ai", spec["lang"])
        if not os.path.isdir(cell_dir):
            continue
        found[name] = {
            "kind": "local", "natlang": spec["natlang"], "url": None, "paper": None, "license": None,
            "synthesized": True,
            "caveats": ["synthesized by bench/generate_corpus.py, not a real-world sample."],
            "cells": [{"label": "ai", "lang": spec["lang"], "dir": cell_dir}],
        }
    return found


CELL_KINDS = ("hf_filter", "hf_text_rows", "url_csv", "git_tag", "git_before", "git_pinned")
DATASET_KINDS = ("hf_rows", "url_jsonl", "url_json", "url_table", "git_multi")
