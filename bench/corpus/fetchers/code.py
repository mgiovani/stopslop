import csv
import json
import os
import urllib.request

from ..common import fetch, sample_indices
from ..hf import hf_headers


def fetch_aigcodeset(ds, cell, limit, cache_dir, skip_failures):
    what = f"{ds['name']}/{cell['label']}/{cell['lang']}"
    path = fetch(cell["url"], os.path.join(cache_dir, os.path.basename(cell["url"])),
                  what, skip_failures, hf_headers())
    if path is None:
        return None
    rows = []
    with open(path, encoding="utf-8", newline="") as fh:
        for row in csv.DictReader(fh):
            if row["label"] != cell["csv_label"]:
                raise SystemExit(f"{path}: expected label {cell['csv_label']}, saw {row['label']!r}")
            rows.append(row)
    items = []
    for i in sample_indices(len(rows), limit):
        row = rows[i]
        gen = cell.get("generator") or row.get("LLM") or "unknown"
        items.append((row["code"], {"generator": gen, "outcome": row.get("status_in_folder")}))
    return items


NAPLES_CODE_GENERATORS = ("chatgpt_code", "dsc_code", "qwen_code")


def fetch_naples_code(ds, limit, cache_dir, skip_failures):
    # shortcut: head sample; Zenodo has no query endpoint
    cache_path = os.path.join(cache_dir, "sample.head.jsonl")
    want = limit or None
    if os.path.exists(cache_path):
        with open(cache_path, encoding="utf-8") as fh:
            raw_lines = fh.readlines()
    else:
        raw_lines = []
        try:
            req = urllib.request.Request(ds["url_file"])
            with urllib.request.urlopen(req, timeout=120) as resp:
                human_n = ai_n = 0
                for raw in resp:
                    line = raw.decode("utf-8", errors="replace")
                    if not line.strip():
                        continue
                    row = json.loads(line)
                    raw_lines.append(line)
                    human_n += bool(row.get("human_code"))
                    ai_n += sum(bool(row.get(c)) for c in NAPLES_CODE_GENERATORS)
                    if want and human_n >= want and ai_n >= want:
                        break
        except (urllib.error.URLError, urllib.error.HTTPError, TimeoutError) as e:
            if skip_failures:
                return None
            raise SystemExit(f"{ds['name']}: giving up: {e}")
        part = f"{cache_path}.part"
        with open(part, "w", encoding="utf-8") as fh:
            fh.writelines(raw_lines)
        os.replace(part, cache_path)
    human_items, ai_items = [], []
    for line in raw_lines:
        row = json.loads(line)
        if row.get("human_code"):
            human_items.append((row["human_code"], {"generator": "human"}))
        for col in NAPLES_CODE_GENERATORS:
            code = row.get(col)
            if code:
                ai_items.append((code, {"generator": col[: -len("_code")]}))
    return {"human": [human_items[i] for i in sample_indices(len(human_items), limit)],
            "ai": [ai_items[i] for i in sample_indices(len(ai_items), limit)]}
