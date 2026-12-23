import ast
import csv
import json
import os
import random
import shutil
import urllib.request

from .briefs import README_BRIEFS, RUST_BRIEFS, TSX_BRIEFS, TS_BRIEFS

# changing the seed breaks resumed runs
SHUFFLE_SEED = 20260904

PT_WIKI_SEED_URL = (
    "https://huggingface.co/datasets/cs928346/WETBench/resolve/main/WikiPS/paragraphs_pt.jsonl"
)

PT_ESSAY_SEED_URL = (
    "https://raw.githubusercontent.com/rafaelanchieta/essay/master/essay-br/prompts.csv"
)


def fetch(url, dest):
    # duplicated so this script stays standalone
    if not os.path.exists(dest):
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        part = f"{dest}.part"
        with urllib.request.urlopen(url, timeout=120) as resp, open(part, "wb") as out:
            shutil.copyfileobj(resp, out)
        os.replace(part, dest)
    return dest


def pt_wiki_seeds(cache_dir):
    path = fetch(PT_WIKI_SEED_URL, os.path.join(cache_dir, "paragraphs_pt.jsonl"))
    seen, seeds = set(), []
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            row = json.loads(line)
            key = (row["page_title"], row["section_title"])
            if key in seen:
                continue
            seen.add(key)
            seeds.append({"id": f"{row['page_title']} / {row['section_title']}", "row": row})
    return seeds


def pt_wiki_prompt(seed):
    row = seed["row"]
    section = row["section_title"].strip("= ").strip()
    return (
        f"Escreva um parágrafo enciclopédico em português brasileiro sobre "
        f'"{row["page_title"]}", especificamente a seção "{section}". '
        "O texto deve ter o estilo de um artigo da Wikipédia em português, "
        "com tom neutro e informativo."
    )


def pt_essay_seeds(cache_dir):
    path = fetch(PT_ESSAY_SEED_URL, os.path.join(cache_dir, "essay_prompts.csv"))
    with open(path, encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    seeds = []
    for row in rows:
        paragraphs = ast.literal_eval(row["description"])
        seeds.append({"id": row["id"], "row": {"paragraphs": paragraphs}})
    return seeds


def pt_essay_prompt(seed):
    collectanea = "\n\n".join(seed["row"]["paragraphs"])
    return (
        "Escreva uma redação dissertativo-argumentativa nos moldes do ENEM, em "
        "português brasileiro, a partir da seguinte proposta:\n\n"
        f"{collectanea}\n\n"
        "Produza um texto completo, com introdução, desenvolvimento e conclusão, "
        "seguindo a norma culta da língua portuguesa."
    )


def brief_seeds(briefs):
    return [{"id": brief, "row": {"brief": brief}} for brief in briefs]


def tsx_prompt(seed):
    brief = seed["row"]["brief"]
    return (
        f"Write a complete TypeScript React component file for: {brief}\n\n"
        "Return a single .tsx file implementing this component."
    )


def ts_prompt(seed):
    brief = seed["row"]["brief"]
    return (
        f"Write a complete, standalone TypeScript module for: {brief}\n\n"
        "Return a single .ts file. No JSX, no React, and no UI framework -- plain "
        "TypeScript only."
    )


def readme_prompt(seed):
    brief = seed["row"]["brief"]
    return (
        f"Write the README for the following small command-line tool:\n\n{brief}\n\n"
        "Produce a complete README.md for the project."
    )


def rust_prompt(seed):
    brief = seed["row"]["brief"]
    return (
        f"Write a complete Rust program for: {brief}\n\n"
        "Return a single .rs source file implementing this."
    )


# keys must match SYNTH_CELLS in corpus/registry.py
CELLS = {
    "synth-pt-wiki": {"seeds": pt_wiki_seeds, "prompt": pt_wiki_prompt, "ext": "md", "lang": "prose"},
    "synth-pt-essay": {"seeds": pt_essay_seeds, "prompt": pt_essay_prompt, "ext": "md", "lang": "prose"},
    "synth-tsx": {"seeds": lambda _cache: brief_seeds(TSX_BRIEFS), "prompt": tsx_prompt, "ext": "tsx", "lang": "tsx"},
    "synth-ts": {"seeds": lambda _cache: brief_seeds(TS_BRIEFS), "prompt": ts_prompt, "ext": "ts", "lang": "typescript"},
    "synth-en-readme": {"seeds": lambda _cache: brief_seeds(README_BRIEFS), "prompt": readme_prompt, "ext": "md", "lang": "prose"},
    "synth-rust": {"seeds": lambda _cache: brief_seeds(RUST_BRIEFS), "prompt": rust_prompt, "ext": "rs", "lang": "rust"},
}

CELL_ALIASES = {
    "pt-wiki": "synth-pt-wiki",
    "pt-essay": "synth-pt-essay",
    "tsx": "synth-tsx",
    "ts": "synth-ts",
    "en-readme": "synth-en-readme",
    "rust": "synth-rust",
}


def resolve_cells(raw):
    names = list(dict.fromkeys(c for c in raw.split(",") if c))
    resolved = list(dict.fromkeys(CELL_ALIASES.get(c, c) for c in names))
    for name in resolved:
        if name not in CELLS:
            raise ValueError(f"unknown cell {name!r}, choose from {sorted(CELLS)}")
    return resolved


def select_seeds(seeds, limit):
    ordered = list(seeds)
    random.Random(SHUFFLE_SEED).shuffle(ordered)
    return ordered[:limit]
