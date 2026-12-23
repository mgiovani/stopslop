from ..fetchers import fetch_diplomatrix, fetch_essay_br, fetch_wetbench_pt
from ..git import fetch_git_cell

PORTUGUESE_DATASETS = {
    "wetbench-pt": {
        "kind": "url_jsonl", "natlang": "pt",
        "url_tmpl": "https://huggingface.co/datasets/cs928346/WETBench/resolve/main/mgt/paragraphs_pt_{model}.jsonl",
        "url": "https://huggingface.co/datasets/cs928346/WETBench",
        "paper": "arXiv 2507.03373", "license": "CC-BY-NC-SA-4.0",
        "generator_years": "GPT-4o mini, Gemini 2.0 Flash, Qwen2.5-7B, Mistral-7B (2024)",
        "human_provenance": "unverified",
        "human_note": "Portuguese Wikipedia paragraphs from 2024 revisions",
        "caveats": ["Portuguese Wikipedia mixes pt-PT and pt-BR; paragraphs are short so "
                    "document-level rules like SLOP041 (needs 200 words) rarely apply."],
        "fetch": fetch_wetbench_pt,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai", "lang": "prose"},
        ],
    },
    "diplomatrix": {
        "kind": "url_json", "natlang": "pt",
        "url": "https://huggingface.co/datasets/melll-uff/diplomatrixbr-gen/resolve/main/Diplomatrixbr.json",
        "paper": None, "license": "MIT",
        "generator_years": "GPT-4o, Claude 3, Gemini, Llama 3, Sabiá and other 2024 models",
        "human_provenance": "verified-authors",
        "human_note": "CACD diplomatic-career exam essays, handwritten by identified candidates "
                      "under supervision",
        "caveats": ["The human split holds under a hundred essays, so its rates move a full "
                    "point per file."],
        "fetch": fetch_diplomatrix,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai", "lang": "prose"},
        ],
    },
    "essay-br": {
        "kind": "url_csv", "natlang": "pt",
        "url": "https://raw.githubusercontent.com/rafaelanchieta/essay/master/essay-br/essay-br.csv",
        "paper": None, "license": "MIT",
        "generator_years": None,
        "human_provenance": "unverified",
        "human_note": "ENEM-style student essays published on a correction site 2015-2020; the "
                      "2020 tail postdates the bar and authors are anonymous",
        "caveats": ["Human-only: student essays for a national exam prompt.",
                    "ENEM pedagogy teaches the recap-connective close, so SLOP029-family "
                    "signals read as genre here, not as a tell."],
        "fetch": fetch_essay_br,
        "cells": [{"label": "human", "lang": "prose",
                   "url": "https://raw.githubusercontent.com/rafaelanchieta/essay/master/essay-br/essay-br.csv"}],
    },
    "lener-br": {
        "kind": "git_tag", "natlang": "pt",
        "repo": "https://github.com/peluz/lener-br",
        "url": "https://github.com/peluz/lener-br",
        "paper": "PROPOR 2018 (Universidade de Brasília)",
        "license": "MIT (packaging); the raw texts are public-domain Brazilian federal "
                   "statutes and court rulings (Lei 9.610/98 Art. 8)",
        "generator_years": None,
        "human_provenance": "pinned-2019",
        "human_note": "Brazilian federal statutes and court rulings dated 2008-2018 by their "
                      "own text; the repo's own commit history only starts 2020-05-15, so the "
                      "cutoff rests on the documents' stated dates, not the clone",
        "caveats": [],
        "fetch": fetch_git_cell,
        "cells": [{"label": "human", "lang": "prose", "generator": "human",
                   "subdir": "leNER-Br/raw_text", "glob": "*.txt"}],
        "exclude": (),
    },
}
