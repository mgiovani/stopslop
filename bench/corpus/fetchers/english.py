import ast
import csv
import json
import math
import os
import re
import zipfile

from ..common import fetch, sample_indices, spread_labeled, spread_pair
from ..git import clone_dir_for, git_clone_ref, git_files
from ..hf import hf_filter_sample, hf_headers, hf_rows_sample


def fetch_ghostbuster(ds, limit, cache_dir, skip_failures):
    clone_dir = clone_dir_for(ds, cache_dir)
    if git_clone_ref(ds["repo"], None, clone_dir, ds["name"], skip_failures) is None:
        return None
    domains = ("essay", "reuter", "wp")
    human_domains = ds.get("human_domains") or domains
    human_items, ai_items = [], []
    for domain in domains:
        if domain in human_domains:
            for rel in git_files(clone_dir, f"{domain}/human", "*.txt", ds.get("exclude", ())):
                with open(os.path.join(clone_dir, rel), encoding="utf-8", errors="replace") as fh:
                    human_items.append((fh.read(), {"generator": "human", "domain": domain}))
        for generator in ("gpt", "claude"):
            for rel in git_files(clone_dir, f"{domain}/{generator}", "*.txt", ds.get("exclude", ())):
                with open(os.path.join(clone_dir, rel), encoding="utf-8", errors="replace") as fh:
                    ai_items.append((fh.read(), {"generator": generator, "domain": domain}))
    if not human_items or not ai_items:
        if skip_failures:
            return None
        empty = "human" if not human_items else "ai"
        raise SystemExit(f"{ds['name']}/{empty}: 0 files found")
    return spread_pair(human_items, ai_items, limit)


def fetch_hc3(ds, limit, cache_dir, skip_failures):
    configs = ("wiki_csai", "open_qa", "reddit_eli5", "finance", "medicine")
    human_configs = ds.get("human_domains") or configs
    per_config = None if not limit else max(1, math.ceil(limit / len(configs)))
    human_items, ai_items = [], []
    for cfg in configs:
        rows = hf_rows_sample(ds["dataset"], cfg, "train", per_config, cache_dir, f"hc3/{cfg}", skip_failures)
        if rows is None:
            continue
        for row in rows:
            for h in (row.get("human_answers") or []) if cfg in human_configs else []:
                if h and h.strip():
                    human_items.append((h, {"generator": "human", "domain": cfg}))
            for a in row.get("chatgpt_answers") or []:
                if a and a.strip():
                    ai_items.append((a, {"generator": "chatgpt", "domain": cfg}))
    return spread_pair(human_items, ai_items, limit)


def parse_mage_src(src):
    if src.endswith("_human"):
        return src[: -len("_human")], "human"
    marker = "_machine_"
    at = src.find(marker)
    if at == -1:
        return src, "unknown"
    domain, rest = src[:at], src[at + len(marker):]
    _mode, _sep, model = rest.partition("_")
    return domain, model or rest


def fetch_mage(ds, limit, cache_dir, skip_failures):
    out = {}
    excluded = " and ".join(f'"src"<>\'{d}_human\'' for d in ds.get("human_domains_excluded", ()))
    for label_value, key in ((1, "human"), (0, "ai")):
        where = f'"label"={label_value}' + (f" and {excluded}" if excluded and key == "human" else "")
        rows = hf_filter_sample(ds["dataset"], "default", "train", where,
                                 limit, cache_dir, f"mage/label={label_value}", skip_failures)
        if rows is None:
            return None
        items = []
        for row in rows:
            domain, generator = parse_mage_src(row.get("src", ""))
            items.append((row["text"], {"generator": generator, "domain": domain}))
        out[key] = items
    return out


VIETNAMESE = re.compile(r"[đĐăĂơƠưƯẠ-ỹ]")
FAIDSET_LABELS = {"human": "human-written", "ai": "LLM-generated", "ai-collab": "human–LLM collaborative"}


def fetch_faidset(ds, limit, cache_dir, skip_failures):
    path = fetch(ds["url_file"], os.path.join(cache_dir, "test.jsonl"), ds["name"], skip_failures, hf_headers())
    if path is None:
        return None
    by_label = {key: [] for key in FAIDSET_LABELS}
    wanted = {v: k for k, v in FAIDSET_LABELS.items()}
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            if not line.strip():
                continue
            row = json.loads(line)
            key = wanted.get(row.get("label"))
            text = row.get("text") or ""
            if key is None or VIETNAMESE.search(text):
                continue
            generator = "human" if key == "human" else row.get("model") or "unknown"
            by_label[key].append((text, {"generator": generator}))
    return spread_labeled(by_label, limit)


def parse_beemo_edits(raw):
    try:
        edits = ast.literal_eval(raw) if isinstance(raw, str) else raw
    except (SyntaxError, ValueError):
        return []
    return [text for d in edits or () if isinstance(d, dict) for text in d.values() if isinstance(text, str)]


def fetch_beemo(ds, limit, cache_dir, skip_failures):
    rows = hf_rows_sample(ds["dataset"], "default", "train", limit, cache_dir, ds["name"], skip_failures)
    if rows is None:
        return None
    out = {"human": [], "ai": [], "ai-human-edited": [], "ai-llm-edited": []}
    for row in rows:
        model = (row.get("model") or "unknown").rsplit("/", 1)[-1]
        domain = row.get("category")
        out["human"].append((row.get("human_output") or "", {"generator": "human", "domain": domain}))
        out["ai"].append((row.get("model_output") or "", {"generator": model, "domain": domain}))
        out["ai-human-edited"].append((row.get("human_edits") or "", {"generator": f"{model}+human", "domain": domain}))
        for editor in ("gpt-4o", "llama-3.1-70b"):
            for text in parse_beemo_edits(row.get(f"{editor}_edits")):
                out["ai-llm-edited"].append((text, {"generator": f"{model}+{editor}", "domain": domain}))
    return spread_labeled(out, limit)


def fetch_aidev(ds, limit, cache_dir, skip_failures):
    rows = hf_rows_sample(ds["dataset"], "pull_request", "train", limit, cache_dir, ds["name"], skip_failures)
    if rows is None:
        return None
    items = []
    for row in rows:
        body = row.get("body")
        if not body or body == "None":
            continue
        items.append((body, {"generator": row.get("agent") or "unknown", "domain": row.get("repo_url")}))
    return {"ai": items}


def fetch_apt_eval(ds, limit, cache_dir, skip_failures):
    human_items, polished = [], []
    for url, sink in ((ds["url_human"], human_items), (ds["url_file"], polished)):
        path = fetch(url, os.path.join(cache_dir, os.path.basename(url)), ds["name"], skip_failures, hf_headers())
        if path is None:
            return None
        with open(path, encoding="utf-8", newline="") as fh:
            for row in csv.DictReader(fh):
                text = row.get("generation") or ""
                if sink is human_items:
                    sink.append((text, {"generator": "human", "domain": row.get("domain")}))
                    continue
                degree = row.get("polishing_degree") or row.get("polishing_percent") or "unstated"
                sink.append((text, {"generator": row.get("polisher") or "unknown",
                                    "domain": f"{row.get('domain')}/{row.get('polish_type')}/{degree}"}))
    return {"human": [human_items[i] for i in sample_indices(len(human_items), limit)],
            "ai-polished": [polished[i] for i in sample_indices(len(polished), limit)]}


def fetch_gpt2_output(ds, limit, cache_dir, skip_failures):
    out = {}
    for label, url, generator in (
        ("human", ds["url_human"], "human"),
        ("ai", ds["url_ai"], "gpt-2-xl-1542m"),
    ):
        path = fetch(url, os.path.join(cache_dir, os.path.basename(url)), f"{ds['name']}/{label}", skip_failures)
        if path is None:
            out[label] = None
            continue
        items = []
        with open(path, encoding="utf-8") as fh:
            for line in fh:
                if not line.strip():
                    continue
                row = json.loads(line)
                items.append((row.get("text") or "", {"generator": generator}))
        out[label] = [items[i] for i in sample_indices(len(items), limit)]
    return out


PAN25_PARAPHRASE_MODELS = ("gpt-4-turbo-paraphrase", "gemini-pro-paraphrase")


def fetch_pan25(ds, limit, cache_dir, skip_failures):
    path = fetch(ds["url_file"], os.path.join(cache_dir, "pan25.zip"), ds["name"], skip_failures)
    if path is None:
        return None
    out = {"human": [], "ai": [], "ai-paraphrased": []}
    with zipfile.ZipFile(path) as zf, zf.open("train.jsonl") as fh:
        for line in fh:
            if not line.strip():
                continue
            row = json.loads(line)
            model = row.get("model") or "unknown"
            text = row.get("text") or ""
            domain = row.get("genre")
            if row.get("label") == 0:
                out["human"].append((text, {"generator": "human", "domain": domain}))
            elif model in PAN25_PARAPHRASE_MODELS:
                out["ai-paraphrased"].append((text, {"generator": model, "domain": domain}))
            else:
                out["ai"].append((text, {"generator": model, "domain": domain}))
    return spread_labeled(out, limit)
