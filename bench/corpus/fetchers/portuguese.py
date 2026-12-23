import ast
import csv
import json
import os
import sys

from ..common import fetch, sample_indices, spread_pair
from ..hf import hf_headers


def fetch_essay_br(ds, cell, limit, cache_dir, skip_failures):
    what = f"{ds['name']}/{cell['label']}/{cell['lang']}"
    path = fetch(cell["url"], os.path.join(cache_dir, "essay-br.csv"), what, skip_failures)
    if path is None:
        return None
    with open(path, encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    items, malformed = [], 0
    for i in sample_indices(len(rows), limit):
        row = rows[i]
        try:
            paragraphs = ast.literal_eval(row["essay"])
            text = "\n\n".join(paragraphs)
        except (KeyError, SyntaxError, ValueError, TypeError):
            malformed += 1
            continue
        items.append((text, {"generator": "human", "domain": row.get("score")}))
    if malformed:
        sys.stderr.write(f"{what}: skipped {malformed} malformed row(s)\n")
    return items


def fetch_wetbench_pt(ds, limit, cache_dir, skip_failures):
    models = ("gemini", "gpt", "mistral", "qwen")
    human_by_revid, ai_items = {}, []
    for model in models:
        url = ds["url_tmpl"].format(model=model)
        path = fetch(url, os.path.join(cache_dir, f"paragraphs_pt_{model}.jsonl"),
                      f"{ds['name']}/{model}", skip_failures, hf_headers())
        if path is None:
            return None
        with open(path, encoding="utf-8") as fh:
            for line in fh:
                if not line.strip():
                    continue
                row = json.loads(line)
                human_by_revid.setdefault(row["revid"], row["trgt"])
                ai_items.append((row["mgt"], {"generator": model, "domain": row.get("page_title")}))
    human_items = [(text, {"generator": "human"}) for text in human_by_revid.values()]
    return spread_pair(human_items, ai_items, limit)


def fetch_diplomatrix(ds, limit, cache_dir, skip_failures):
    path = fetch(ds["url"], os.path.join(cache_dir, "Diplomatrixbr.json"), ds["name"], skip_failures, hf_headers())
    if path is None:
        return None
    with open(path, encoding="utf-8") as fh:
        data = json.load(fh)
    human_items, ai_items = [], []
    for year, entry in data.get("Candidates_Essays", {}).items():
        for cand in entry.get("Candidates", []):
            if cand.get("Essay"):
                human_items.append((cand["Essay"], {"generator": "human", "domain": year}))
    for year, entry in data.get("Models_Essays", {}).items():
        for model_name, payload in entry.get("Models", {}).items():
            if payload.get("Essay"):
                ai_items.append((payload["Essay"], {"generator": model_name, "domain": year}))
    return spread_pair(human_items, ai_items, limit)
