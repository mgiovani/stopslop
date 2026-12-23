from ..fetchers import (
    fetch_aidev,
    fetch_apt_eval,
    fetch_beemo,
    fetch_faidset,
    fetch_ghostbuster,
    fetch_gpt2_output,
    fetch_hc3,
    fetch_hf_filter_cell,
    fetch_mage,
    fetch_pan25,
)
from ..git import fetch_git_before_cell, fetch_git_cell

ENGLISH_DATASETS = {
    "hc3": {
        "kind": "hf_rows", "natlang": "en",
        "dataset": "Hello-SimpleAI/HC3",
        "url": "https://huggingface.co/datasets/Hello-SimpleAI/HC3",
        "paper": "arXiv 2301.07597", "license": "CC-BY-SA-4.0",
        "generator_years": "ChatGPT (December 2022)",
        "human_provenance": "pinned-2019",
        "human_domains": ["reddit_eli5", "finance", "open_qa"],
        "human_note": "ELI5 (2019), FiQA (2018) and WikiQA (2015) answers; the wiki_csai (2022) and "
                      "medicine (2020) human rows are dropped, their ChatGPT rows kept",
        "caveats": ["`domain` is the HC3 config (wiki_csai, open_qa, reddit_eli5, finance, "
                    "medicine); every ai file is ChatGPT, so the per-generator table has "
                    "exactly one column here.",
                    "Answers were pasted out of the API payload: about one in seven ChatGPT "
                    "files carries a literal backslash-n paragraph break, a pipeline artifact "
                    "rather than model style."],
        "fetch": fetch_hc3,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai", "lang": "prose", "generator": "chatgpt"},
        ],
    },
    "mage": {
        "kind": "hf_rows", "natlang": "en",
        "dataset": "yaful/MAGE",
        "url": "https://huggingface.co/datasets/yaful/MAGE",
        "paper": "arXiv 2305.13242", "license": "Apache-2.0 on the card, CC-BY-4.0 in the repo",
        "generator_years": "27 LLMs from GPT-J to GPT-3.5 and LLaMA (2019-2022)",
        "human_provenance": "pinned-2019",
        "human_domains_excluded": ["sci_gen"],
        "human_note": "nine pre-2020 corpora (CMV, Yelp, XSum, TLDR, ELI5, WritingPrompts, ROC, "
                      "HellaSwag, SQuAD); the SciGen human rows (arXiv through 2021) are dropped",
        "caveats": ["MAGE's own license terms conflict across its source domains (it "
                    "re-publishes several licensed corpora); treat this dataset as "
                    "measurement-only, nothing republished beyond aggregate counts.",
                    "Punctuation was normalized and line breaks removed before release, so "
                    "paragraph, whitespace and markdown-structure signals are gone from both "
                    "splits."],
        "fetch": fetch_mage,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai", "lang": "prose"},
        ],
    },
    "semeval24-m4": {
        "kind": "hf_filter", "natlang": "en",
        "dataset": "d0rj/SemEval2024-task8", "config": "subtaskA_monolingual", "split": "train",
        "text_col": "text", "generator_col": "model",
        "url": "https://huggingface.co/datasets/d0rj/SemEval2024-task8",
        "paper": "arXiv 2404.14183 (task overview), arXiv 2305.14902 (corpus)",
        "license": "Apache-2.0",
        "generator_years": "ChatGPT, GPT-3 davinci, Cohere, Dolly (2023)",
        "human_provenance": "pinned-2019",
        "human_note": "PeerRead (2007-2017) plus pre-2020 arXiv, Reddit and WikiHow text; the "
                      "wikipedia human rows are dropped, their machine rows kept, the same "
                      "treatment HC3's wiki_csai config gets",
        "caveats": [
            "WikiHow is CC-BY-NC-SA and Wikipedia CC-BY-SA upstream, which the Apache-2.0 "
            "mirror label does not override; never quote a line from this dataset in an issue.",
        ],
        "fetch": fetch_hf_filter_cell,
        "cells": [
            {"label": "human", "lang": "prose", "generator": "human",
             "where": '"label"=0 and "source"<>\'wikipedia\''},
            {"label": "ai", "lang": "prose", "where": '"label"=1'},
        ],
    },
    "gpt2-output": {
        "kind": "url_jsonl", "natlang": "en",
        "url_human": "https://openaipublic.azureedge.net/gpt-2/output-dataset/v1/webtext.test.jsonl",
        "url_ai": "https://openaipublic.azureedge.net/gpt-2/output-dataset/v1/xl-1542M.test.jsonl",
        "url": "https://github.com/openai/gpt-2-output-dataset",
        "paper": None, "license": "MIT",
        "generator_years": "GPT-2 1542M (2019)",
        "human_provenance": "pinned-2019",
        "human_note": "WebText: Reddit-outbound links with karma >= 3, scraped through "
                      "December 2017",
        "caveats": [
            "Top-K 40 sampling shifts the part-of-speech distribution (underuses proper "
            "nouns, overuses pronouns) per OpenAI's own detection.md, so a pronoun or opener "
            "rule can look good here for a sampling reason rather than a style one; the "
            "plain xl-1542M file is registered, not a -k40 variant.",
            "Documents near 500 characters detect about 15% worse per the same note, so "
            "length is a confound on this dataset.",
        ],
        "fetch": fetch_gpt2_output,
        "cells": [
            {"label": "human", "lang": "prose", "generator": "human"},
            {"label": "ai", "lang": "prose", "generator": "gpt-2-xl-1542m"},
        ],
    },
    "ghostbuster": {
        "kind": "git_multi", "natlang": "en",
        "repo": "https://github.com/vivek3141/ghostbuster-data",
        "url": "https://github.com/vivek3141/ghostbuster-data",
        "paper": "arXiv 2305.15047", "license": "CC-BY-3.0",
        "generator_years": "gpt-3.5-turbo and claude (2023)",
        "human_provenance": "pinned-2019",
        "human_domains": ["reuter", "wp"],
        "human_note": "Reuters 50-50 news (1996-97) and r/WritingPrompts stories (2017-18); the "
                      "undated IvyPanda essays are dropped from the human split",
        "caveats": ["gpt_prompt*/gpt_semantic/gpt_writing variants are skipped; only the "
                    "plain gpt/ and claude/ generations are counted as `ai`.",
                    "Every split carries a sibling logprobs/ tree of GPT-2 token/score dumps, "
                    "two thirds of the .txt files under human/; they are excluded, because they "
                    "are model output about a document rather than the document.",
                    "AI documents were generated from prompts derived from the paired human "
                    "document with a target length, so length is matched by construction."],
        "fetch": fetch_ghostbuster,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai", "lang": "prose"},
        ],
        "exclude": ("gpt_prompt", "gpt_semantic", "gpt_writing", "logprobs"),
    },
    "faidset": {
        "kind": "url_table", "natlang": "en",
        "dataset": "ngocminhta/FAIDSet",
        "url_file": "https://huggingface.co/datasets/ngocminhta/FAIDSet/resolve/main/test.jsonl",
        "url": "https://huggingface.co/datasets/ngocminhta/FAIDSet",
        "paper": "arXiv 2505.14271", "license": "MIT",
        "generator_years": "GPT-4o, Gemini 2, Llama 3 and DeepSeek V3/R1 (2024-25; model column)",
        "human_provenance": "unverified",
        "human_note": "undated academic theses and essays collected 2024-25; English rows only",
        "caveats": ["The published `test.jsonl` mixes English and Vietnamese with no language "
                    "column; rows holding a Vietnamese-only letter are dropped before "
                    "sampling.",
                    "`ai-collab` is the dataset's human-LLM collaborative class, a robustness "
                    "split never pooled with plain ai."],
        "fetch": fetch_faidset,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai", "lang": "prose"},
            {"label": "ai-collab", "lang": "prose"},
        ],
    },
    "beemo": {
        "kind": "hf_rows", "natlang": "en",
        "dataset": "toloka/beemo",
        "url": "https://huggingface.co/datasets/toloka/beemo",
        "paper": "arXiv 2411.04032", "license": "MIT (edits); prompts and human outputs CC-BY-NC-4.0",
        "generator_years": "GPT-4o, Llama 3.1 70B, Mixtral, Gemma, Mistral 7B, Zephyr (2023-24)",
        "human_provenance": "verified-authors",
        "human_note": "No Robots (2023): responses written by expert annotators to the same prompts "
                      "the models answered",
        "caveats": ["`ai-human-edited` is the model output after an expert edit; `ai-llm-edited` "
                    "is the model output rewritten by GPT-4o or Llama 3.1 70B. Both are "
                    "robustness splits and never pooled with plain ai.",
                    "Every split answers the same 2,187 prompts, so topic is matched by "
                    "construction."],
        "fetch": fetch_beemo,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai", "lang": "prose"},
            {"label": "ai-human-edited", "lang": "prose"},
            {"label": "ai-llm-edited", "lang": "prose"},
        ],
    },
    "aidev": {
        "kind": "hf_rows", "natlang": "en",
        "dataset": "hao-li/AIDev",
        "url": "https://huggingface.co/datasets/hao-li/AIDev",
        "paper": "arXiv 2507.15003", "license": "CC-BY-4.0",
        "generator_years": "Claude Code, OpenAI Codex, Cursor, Devin, Copilot and Jules agents (2025)",
        "human_provenance": None,
        "human_note": None,
        "caveats": ["AI-only: pull-request descriptions written by autonomous coding agents on "
                    "public GitHub repositories; the technical-prose baseline is the pinned "
                    "cpython-doc and rust-book cells.",
                    "A description is Markdown a maintainer reads; SLOP029/SLOP035 style rules "
                    "see their natural habitat here."],
        "fetch": fetch_aidev,
        "cells": [{"label": "ai", "lang": "prose"}],
    },
    "apt-eval": {
        "kind": "url_table", "natlang": "en",
        "dataset": "smksaha/apt-eval",
        "url_file": "https://huggingface.co/datasets/smksaha/apt-eval/resolve/main/merged_apt_eval_dataset.csv",
        "url_human": "https://huggingface.co/datasets/smksaha/apt-eval/resolve/main/original.csv",
        "url": "https://huggingface.co/datasets/smksaha/apt-eval",
        "paper": "arXiv 2502.15666", "license": "CC-BY-4.0",
        "generator_years": "GPT-4o, Llama 3.1 70B, Llama 3 8B and DeepSeek-V3 as polishers (2024-25)",
        "human_provenance": "unverified",
        "human_note": "human blog, email, news, review and speech texts drawn from MixSet and "
                      "similar 2024 collections",
        "caveats": ["`ai-polished` is the human text after an LLM polish of a stated degree "
                    "(`domain` records domain/polish type/degree); there is no plain-ai split, "
                    "so this dataset measures how far a light polish moves each rule."],
        "fetch": fetch_apt_eval,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai-polished", "lang": "prose"},
        ],
    },
    "pan25": {
        "kind": "url_table", "natlang": "en",
        "url_file": "https://zenodo.org/records/14962653/files/"
                    "pan25-generative-ai-detection-task1-train.zip",
        "url": "https://zenodo.org/records/14962653",
        "paper": None,
        "license": "research use only, no redistribution (Zenodo record terms)",
        "generator_years": "23 models spanning 2023-2025, including gpt-4o, o3-mini, "
                           "gemini-2.0-flash, deepseek-r1-distill-qwen-32b, "
                           "llama-3.3-70b-instruct and gpt-4.5-preview (model column)",
        "human_provenance": "unverified",
        "human_note": "fiction, essay and news human text; the fiction/essay sources could "
                      "not be confirmed, the news text is dated 2021",
        "caveats": [
            "The dataset's license permits research use only and forbids redistribution; "
            "fetched and scored locally like CodeMirage, but never quote a line from it "
            "anywhere, including in an issue.",
            "`gpt-4-turbo-paraphrase` and `gemini-pro-paraphrase` are machine-humanized "
            "rewrites of existing ai text, not organic generations; they are labelled "
            "`ai-paraphrased` and never pooled with plain `ai`.",
        ],
        "fetch": fetch_pan25,
        "cells": [
            {"label": "human", "lang": "prose"},
            {"label": "ai", "lang": "prose"},
            {"label": "ai-paraphrased", "lang": "prose"},
        ],
    },
    "cpython-doc": {
        "kind": "git_tag", "natlang": "en",
        "repo": "https://github.com/python/cpython", "tag": "v3.8.0",
        "url": "https://github.com/python/cpython", "paper": None, "license": "PSF-2.0",
        "generator_years": None,
        "human_provenance": "pinned-2019",
        "human_note": "CPython 3.8.0 Doc, tagged October 2019",
        "caveats": ["Shares its clone with cpython-lib (same tag). Written as `.rst`: the "
                    "boldface/heading-style rules (SLOP019/SLOP021) never fire on `.rst`, "
                    "only on Md/Mdx/Html, so those two rows read 0 here by construction."],
        "fetch": fetch_git_cell,
        "cells": [{"label": "human", "lang": "prose", "ext": "rst", "generator": "human",
                   "subdir": "Doc", "glob": "*.rst"}],
        "exclude": (),
    },
    "rust-book": {
        "kind": "git_before", "natlang": "en",
        "repo": "https://github.com/rust-lang/book", "before": "2020-01-01",
        "url": "https://github.com/rust-lang/book", "paper": None, "license": "MIT OR Apache-2.0",
        "generator_years": None,
        "human_provenance": "pinned-2019",
        "human_note": "rust-lang/book at its last default-branch commit before 2020-01-01",
        "caveats": ["The repo has no release tags near the cutoff; cloned shallow-since 2019 and "
                    "checked out the last commit before 2020-01-01."],
        "fetch": fetch_git_before_cell,
        "cells": [{"label": "human", "lang": "prose", "generator": "human",
                   "subdir": "src", "glob": "*.md"}],
        "exclude": (),
    },
    "react-docs": {
        "kind": "git_before", "natlang": "en",
        "repo": "https://github.com/reactjs/react.dev", "before": "2020-01-01",
        "url": "https://github.com/reactjs/react.dev", "paper": None, "license": "CC-BY-4.0",
        "generator_years": None,
        "human_provenance": "pinned-2019",
        "human_note": "react.dev docs at their last default-branch commit before 2020-01-01",
        "caveats": ["Files carry YAML frontmatter (id/title/permalink); the repo has no "
                    "release tag near the cutoff, cloned shallow-since 2019 like rust-book."],
        "fetch": fetch_git_before_cell,
        "cells": [{"label": "human", "lang": "prose", "generator": "human",
                   "subdir": "content/docs", "glob": "*.md"}],
        "exclude": (),
    },
    "k8s-docs": {
        "kind": "git_tag", "natlang": "en",
        "repo": "https://github.com/kubernetes/website", "tag": "snapshot-initial-v1.17",
        "url": "https://github.com/kubernetes/website", "paper": None, "license": "CC-BY-4.0",
        "generator_years": None,
        "human_provenance": "pinned-2019",
        "human_note": "kubernetes/website English docs, tagged December 2019",
        "caveats": ["Pages carry Hugo shortcodes (`{{% capture body %}}`); some tutorials "
                    "ship as `.html` instead of `.md`, so the glob stays `.md`-only."],
        "fetch": fetch_git_cell,
        "cells": [{"label": "human", "lang": "prose", "generator": "human",
                   "subdir": "content/en/docs", "glob": "*.md"}],
        "exclude": (),
    },
}
