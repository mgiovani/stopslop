from ..common import JS_PROXY
from ..fetchers import fetch_aigcodeset, fetch_hf_filter_cell, fetch_naples_code

AIGCODESET_BASE = "https://huggingface.co/datasets/basakdemirok/AIGCodeSet/resolve/main/data"

CODE_DATASETS = {
    "aigcodeset": {
        "kind": "url_csv", "natlang": None, "dataset": "basakdemirok/AIGCodeSet",
        "url": "https://huggingface.co/datasets/basakdemirok/AIGCodeSet",
        "paper": "arXiv 2412.16594", "license": "CDLA-Permissive-2.0",
        "generator_years": "CodeLlama-34B, Codestral-22B, Gemini 1.5 Flash (2024)",
        "human_provenance": "unverified",
        "human_note": "IBM CodeNet submissions, collected through 2020 and published 2021; AtCoder "
                      "and AIZU users, unverified for assistant use",
        "caveats": [
            "The machine side is post-extraction code: the dataset authors kept the code "
            "block and dropped the surrounding chat answer, so SLOP001-SLOP004 are measured "
            "at their hardest case here, a floor rather than a typical number.",
            "Both sides are competitive-programming solutions: short, single-file, few "
            "abstractions. SLOP037, SLOP039 and SLOP040 have little to bite, and this "
            "false-positive rate does not transfer to application code.",
            "AtCoder is Japanese and many human files carry Japanese comments, which the "
            "English-lexicon rules cannot match.",
            "The machine side is entirely code that failed; the human side is one third "
            "accepted: the dataset authors matched outcome buckets deliberately.",
        ],
        "fetch": fetch_aigcodeset,
        "cells": [
            {"label": "human", "lang": "python", "url": f"{AIGCODESET_BASE}/human_selected_dataset.csv",
             "csv_label": "0", "generator": "human"},
            {"label": "ai", "lang": "python", "url": f"{AIGCODESET_BASE}/created_dataset_with_llms.csv",
             "csv_label": "1"},
        ],
    },
    "droid": {
        "kind": "hf_filter", "natlang": None,
        "dataset": "project-droid/DroidCollection", "config": "default", "split": "train",
        "text_col": "Code", "generator_col": "Generator",
        "url": "https://huggingface.co/datasets/project-droid/DroidCollection",
        "paper": "arXiv 2507.10583", "license": None,
        "generator_years": "open and API code models, 2024-25 (Generator column)",
        "human_provenance": "unverified",
        "human_note": "GitHub, LeetCode and Codeforces code collected 2024-25; the paper says the "
                      "human class may contain assistant-written code",
        "caveats": [
            "MACHINE_REFINED exists for Python only on this dataset; the adversarial split "
            "exists for Python and Rust only.",
            "DroidCollection ships no plain machine-generated Rust; the adversarial label is "
            "the only AI Rust it has.",
        ],
        "fetch": fetch_hf_filter_cell,
        "cells": [
            {"label": "human", "lang": "python", "generator": "human",
             "where": '"Language"=\'Python\' and "Label"=\'HUMAN_GENERATED\''},
            {"label": "ai", "lang": "python",
             "where": '"Language"=\'Python\' and "Label"=\'MACHINE_GENERATED\''},
            {"label": "ai-refined", "lang": "python",
             "where": '"Language"=\'Python\' and "Label"=\'MACHINE_REFINED\''},
            {"label": "ai-adversarial", "lang": "python",
             "where": '"Language"=\'Python\' and "Label"=\'MACHINE_GENERATED_ADVERSARIAL\''},
            {"label": "human", "lang": "go", "generator": "human",
             "where": '"Language"=\'Go\' and "Label"=\'HUMAN_GENERATED\''},
            {"label": "ai", "lang": "go",
             "where": '"Language"=\'Go\' and "Label"=\'MACHINE_GENERATED\''},
            {"label": "human", "lang": "rust", "generator": "human",
             "where": '"Language"=\'Rust\' and "Label"=\'HUMAN_GENERATED\''},
            {"label": "ai-adversarial", "lang": "rust",
             "where": '"Language"=\'Rust\' and "Label"=\'MACHINE_GENERATED_ADVERSARIAL\''},
            {"label": "human", "lang": "typescript", "generator": "human", "proxy": JS_PROXY,
             "where": '"Language"=\'JavaScript\' and "Label"=\'HUMAN_GENERATED\''},
            {"label": "ai", "lang": "typescript", "proxy": JS_PROXY,
             "where": '"Language"=\'JavaScript\' and "Label"=\'MACHINE_GENERATED\''},
        ],
    },
    "semeval13": {
        "kind": "hf_filter", "natlang": None,
        "dataset": "DaniilOr/SemEval-2026-Task13", "config": "C", "split": "train",
        "text_col": "code", "generator_col": "generator",
        "url": "https://huggingface.co/datasets/DaniilOr/SemEval-2026-Task13",
        "paper": None, "license": "Apache-2.0",
        "generator_years": "Qwen2.5-Coder, DeepSeek-Coder, Llama 3.x, GPT-4o and other 2024-25 "
                           "models (generator column)",
        "human_provenance": "unverified",
        "human_note": "Droid-derived GitHub, LeetCode and Codeforces code collected 2024-25",
        "caveats": [
            "Config C is the four-way subtask: label 0 human, 1 machine, 2 hybrid (human and "
            "model in one file), 3 adversarially humanized machine code. Hybrid and "
            "adversarial are robustness splits and are never pooled with plain ai.",
            "Subtask C ships no Rust and no TypeScript; its JavaScript is written as .ts like "
            "the other JavaScript cells.",
        ],
        "fetch": fetch_hf_filter_cell,
        "cells": [
            {"label": "human", "lang": "python", "generator": "human",
             "where": '"language"=\'Python\' and "label"=0'},
            {"label": "ai", "lang": "python", "where": '"language"=\'Python\' and "label"=1'},
            {"label": "ai-hybrid", "lang": "python", "where": '"language"=\'Python\' and "label"=2'},
            {"label": "ai-adversarial", "lang": "python", "where": '"language"=\'Python\' and "label"=3'},
            {"label": "human", "lang": "go", "generator": "human", "where": '"language"=\'Go\' and "label"=0'},
            {"label": "ai", "lang": "go", "where": '"language"=\'Go\' and "label"=1'},
            {"label": "human", "lang": "typescript", "generator": "human", "proxy": JS_PROXY,
             "where": '"language"=\'JavaScript\' and "label"=0'},
            {"label": "ai", "lang": "typescript", "proxy": JS_PROXY,
             "where": '"language"=\'JavaScript\' and "label"=1'},
        ],
    },
    "codemirage": {
        "kind": "hf_filter", "natlang": None,
        "dataset": "HanxiGuo/CodeMirage", "config": "default", "split": "train",
        "text_col": "code", "generator_col": "source",
        "url": "https://huggingface.co/datasets/HanxiGuo/CodeMirage",
        "paper": "arXiv 2506.11059", "license": "CC-BY-NC-ND-4.0",
        "generator_years": "ten LLMs, 2025 (source column)",
        "human_provenance": "unverified",
        "human_note": "CodeParrot github-code-clean, a GitHub snapshot from May 2022",
        "caveats": ["CC-BY-NC-ND-4.0 forbids redistributing a derivative; measurement only, "
                    "nothing from this dataset is republished here beyond aggregate counts.",
                    "Every AI file is regenerated to match its paired human file's line count "
                    "and size and filtered to BLEU < 0.5 against it, so length-based tells "
                    "are suppressed by construction."],
        "fetch": fetch_hf_filter_cell,
        "cells": [
            {"label": "human", "lang": "python", "generator": "human",
             "where": '"language"=\'Python\' and "source"=\'Human\''},
            {"label": "ai", "lang": "python",
             "where": '"language"=\'Python\' and "source"<>\'Human\' and "variant"=\'Normal\''},
            {"label": "ai-paraphrased", "lang": "python",
             "where": '"language"=\'Python\' and "source"<>\'Human\' and "variant"=\'Paraphrased\''},
            {"label": "human", "lang": "go", "generator": "human",
             "where": '"language"=\'Go\' and "source"=\'Human\''},
            {"label": "ai", "lang": "go",
             "where": '"language"=\'Go\' and "source"<>\'Human\' and "variant"=\'Normal\''},
            {"label": "ai-paraphrased", "lang": "go",
             "where": '"language"=\'Go\' and "source"<>\'Human\' and "variant"=\'Paraphrased\''},
            {"label": "human", "lang": "typescript", "generator": "human", "proxy": JS_PROXY,
             "where": '"language"=\'JavaScript\' and "source"=\'Human\''},
            {"label": "ai", "lang": "typescript", "proxy": JS_PROXY,
             "where": '"language"=\'JavaScript\' and "source"<>\'Human\' and "variant"=\'Normal\''},
            {"label": "ai-paraphrased", "lang": "typescript", "proxy": JS_PROXY,
             "where": '"language"=\'JavaScript\' and "source"<>\'Human\' and "variant"=\'Paraphrased\''},
        ],
    },
    "codet_m4": {
        "kind": "hf_filter", "natlang": None,
        "dataset": "DaniilOr/CoDET-M4", "config": "default", "split": "train",
        "text_col": "code", "generator_col": "model",
        "url": "https://huggingface.co/datasets/DaniilOr/CoDET-M4",
        "paper": "arXiv 2503.13733", "license": "MIT",
        "generator_years": "GPT-4o, Llama 3, Qwen and other 2024 models (model column)",
        "human_provenance": "unverified",
        "human_note": "LeetCode and Codeforces solutions, undated, plus CodeSearchNet (2019)",
        "na_rules": {"SLOP001", "SLOP002", "SLOP003", "SLOP004", "SLOP042", "SLOP043",
                     "SLOP045"},
        "caveats": [
            "Comments and docstrings are stripped by the publisher's extraction pass, so "
            "SLOP001-SLOP004, SLOP042 and SLOP043 print `n/a` here instead of a number that "
            "would just measure the extraction, not the code. SLOP045 too: deleting comment "
            "lines rewrites the line and block lengths it measures.",
        ],
        "fetch": fetch_hf_filter_cell,
        "cells": [
            {"label": "human", "lang": "python", "generator": "human",
             "where": '"language"=\'python\' and "model"=\'human\''},
            {"label": "ai", "lang": "python",
             "where": '"language"=\'python\' and "model"<>\'human\''},
        ],
    },
    "naples-code": {
        "kind": "url_jsonl", "natlang": "en",
        "url_file": "https://zenodo.org/records/15423067/files/python_dataset.jsonl",
        "url": "https://zenodo.org/records/15423067",
        "paper": "arXiv 2508.21634", "license": "CC-BY-4.0",
        "generator_years": "gpt-3.5-turbo (2023), DeepSeek-Coder-Instruct-33B and "
                           "Qwen2.5-Coder-Instruct-32B (2024)",
        "human_provenance": "pinned-2019",
        "human_note": "HMCorp: 16,928 non-forked GitHub repos sorted by stars, filtered from "
                      "CodeSearchNet (2019)",
        "na_rules": {"SLOP001", "SLOP002", "SLOP003", "SLOP004", "SLOP042", "SLOP043",
                     "SLOP045"},
        "caveats": [
            "`docstring` ships as its own column, separate from `human_code`, so "
            "SLOP001-SLOP004, SLOP042, SLOP043 and SLOP045 print `n/a` here the same way they do on "
            "codet_m4: the extraction pass strips comments and docstrings out of the code "
            "columns, not the model.",
            "The file is 651 MB; `fetch_naples_code` streams it and stops once both samples "
            "are full, so this is a head sample of file order rather than the spread sample "
            "every HF-backed dataset above gets through `/filter`.",
            "The Java half of this Zenodo record is not registered: stopslop has no Java lang.",
        ],
        "fetch": fetch_naples_code,
        "cells": [
            {"label": "human", "lang": "python", "generator": "human"},
            {"label": "ai", "lang": "python"},
        ],
    },
    "rosetta": {
        "kind": "hf_filter", "natlang": None,
        "dataset": "christopher/rosetta-code", "config": "default", "split": "train",
        "text_col": "code", "generator_col": None,
        "url": "https://huggingface.co/datasets/christopher/rosetta-code",
        "paper": None, "license": "GFDL",
        "generator_years": None,
        "human_provenance": "unverified",
        "human_note": "Rosetta Code wiki solutions in a 2022-23 snapshot; individual edits are undated",
        "caveats": ["Human-only: every task/language pair is a solution someone wrote for the "
                    "Rosetta Code wiki, so this dataset measures the false-positive rate alone.",
                    "About nine in ten Python solutions are Python 2 and do not parse under "
                    "Python 3, so any parse-validity signal has nothing to separate here."],
        "fetch": fetch_hf_filter_cell,
        "cells": [
            {"label": "human", "lang": "python", "generator": "human", "where": '"language_name"=\'Python\''},
            {"label": "human", "lang": "go", "generator": "human", "where": '"language_name"=\'Go\''},
            {"label": "human", "lang": "rust", "generator": "human", "where": '"language_name"=\'Rust\''},
            {"label": "human", "lang": "typescript", "generator": "human",
             "where": '"language_name"=\'TypeScript\''},
        ],
    },
    "hairosetta": {
        "kind": "hf_filter", "natlang": "en",
        "dataset": "isThisYouLLM/H-AIRosettaMP", "config": "default", "split": "train",
        "text_col": "code", "generator_col": None,
        "url": "https://huggingface.co/datasets/isThisYouLLM/H-AIRosettaMP",
        "paper": "arXiv 2412.14611", "license": "MIT",
        "generator_years": "StarCoder2 (2024)",
        "human_provenance": "unverified",
        "human_note": "Rosetta Code wiki solutions, retrieved 2022-07-01, after Copilot shipped",
        "caveats": [
            "The ai side is StarCoder2 translating a human solution from another language "
            "into this one (named in the `set` column, e.g. `Rust_from_Java`), not writing "
            "from a task prompt; translated code may carry different tells than prompted "
            "code, so every ai cell here is labelled `ai-translated`, never plain `ai`.",
            "Rosetta Code is already registered on its own (`rosetta`); this is the "
            "derivative that adds the ai half, not a re-proposal.",
        ],
        "fetch": fetch_hf_filter_cell,
        "cells": [
            {"label": "human", "lang": "python", "generator": "human",
             "where": '"language_name"=\'Python\' and "target"=\'Human_written\''},
            {"label": "ai-translated", "lang": "python", "generator": "starcoder2",
             "where": '"language_name"=\'Python\' and "target"=\'Ai_generated\''},
            {"label": "human", "lang": "go", "generator": "human",
             "where": '"language_name"=\'Go\' and "target"=\'Human_written\''},
            {"label": "ai-translated", "lang": "go", "generator": "starcoder2",
             "where": '"language_name"=\'Go\' and "target"=\'Ai_generated\''},
            {"label": "human", "lang": "rust", "generator": "human",
             "where": '"language_name"=\'Rust\' and "target"=\'Human_written\''},
            {"label": "ai-translated", "lang": "rust", "generator": "starcoder2",
             "where": '"language_name"=\'Rust\' and "target"=\'Ai_generated\''},
            {"label": "human", "lang": "typescript", "generator": "human", "proxy": JS_PROXY,
             "where": '"language_name"=\'JavaScript\' and "target"=\'Human_written\''},
            {"label": "ai-translated", "lang": "typescript", "generator": "starcoder2", "proxy": JS_PROXY,
             "where": '"language_name"=\'JavaScript\' and "target"=\'Ai_generated\''},
        ],
    },
}
