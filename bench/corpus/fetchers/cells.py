import json
import os

from ..common import sample_indices
from ..hf import hf_filter_sample, hf_rows_sample


def fetch_hf_filter_cell(ds, cell, limit, cache_dir, skip_failures):
    what = f"{ds['name']}/{cell['label']}/{cell['lang']}"
    rows = hf_filter_sample(
        ds["dataset"], ds.get("config", "default"), ds.get("split", "train"),
        cell["where"], limit, cache_dir, what, skip_failures,
    )
    if rows is None:
        return None
    text_col, gen_col = ds["text_col"], ds.get("generator_col")
    gen_literal = cell.get("generator")
    items = []
    for row in rows:
        gen = gen_literal if gen_literal is not None else (row.get(gen_col) or "unknown")
        items.append((row.get(text_col) or "", {"generator": gen}))
    return items


def fetch_hf_text_rows(ds, cell, limit, cache_dir, skip_failures):
    what = f"{ds['name']}/{cell['label']}/{cell['lang']}"
    rows = hf_rows_sample(ds["dataset"], cell.get("config", "default"), ds.get("split", "train"),
                          limit, cache_dir, what, skip_failures)
    if rows is None:
        return None
    col = ds["text_col"]
    missing = [row for row in rows if not row.get(col)]
    if missing:
        raise SystemExit(f"{what}: {len(missing)} of {len(rows)} rows have no {col!r} text")
    return [(row[col], {"generator": cell["generator"]}) for row in rows]


def fetch_local_cell(directory, limit, label):
    if not os.path.isdir(directory):
        raise SystemExit(f"{directory}: no such directory")
    cell_dir = os.path.dirname(os.path.dirname(directory))
    index_path = os.path.join(cell_dir, "index.json")
    synth_index = {}
    if os.path.exists(index_path):
        with open(index_path, encoding="utf-8") as fh:
            synth_index = json.load(fh)
    files = sorted(
        os.path.join(dp, f) for dp, _dn, fs in os.walk(directory) for f in fs
        if not f.startswith(".")
    )
    idx = sample_indices(len(files), limit)
    items = []
    for i in idx:
        path = files[i]
        rel_to_cell = os.path.relpath(path, cell_dir).replace(os.sep, "/")
        generator = synth_index.get(rel_to_cell, {}).get("generator", label)
        with open(path, encoding="utf-8", errors="replace") as fh:
            text = fh.read()
        items.append((text, {"generator": generator, "domain": os.path.relpath(path, directory)}))
    return items
