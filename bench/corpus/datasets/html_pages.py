from ..fetchers import fetch_hf_text_rows

HTML_PAGE_DATASETS = {
    "design2code": {
        "kind": "hf_text_rows", "natlang": None, "dataset": "SALT-NLP/Design2Code-hf",
        "text_col": "text",
        "url": "https://huggingface.co/datasets/SALT-NLP/Design2Code-hf",
        "paper": "arXiv 2403.03163", "license": "CC-BY-4.0",
        "generator_years": None,
        "human_provenance": "unverified",
        "human_note": "484 real web pages sampled from the C4 validation split (Common Crawl, "
                      "April 2019) and cleaned by the authors; some pages carry Bootstrap 5 "
                      "custom properties (2021), so a later re-crawl cannot be ruled out",
        "caveats": ["The authors replaced images with placeholders and trimmed scripts, so "
                    "page furniture reads cleaner than the live web.",
                    "Fetched at run time and never committed to this repo."],
        "fetch": fetch_hf_text_rows,
        "cells": [{"label": "human", "lang": "html", "generator": "human"}],
    },
    "websight-v01": {
        "kind": "hf_text_rows", "natlang": None, "dataset": "HuggingFaceM4/WebSight",
        "text_col": "text", "split": "train",
        "url": "https://huggingface.co/datasets/HuggingFaceM4/WebSight",
        "paper": "arXiv 2403.09029", "license": "CC-BY-4.0",
        "generator_years": "code LLM, 2024 (v0.1: HTML with inline CSS)",
        "human_provenance": None,
        "caveats": ["Every page is synthetic: an LLM expanded a short idea into a page.",
                    "Fetched at run time and never committed to this repo."],
        "fetch": fetch_hf_text_rows,
        "cells": [{"label": "ai", "lang": "html", "config": "v0.1", "generator": "websight-v0.1"}],
    },
    "websight-v02": {
        "kind": "hf_text_rows", "natlang": None, "dataset": "HuggingFaceM4/WebSight",
        "text_col": "text", "split": "train",
        "url": "https://huggingface.co/datasets/HuggingFaceM4/WebSight",
        "paper": "arXiv 2403.09029", "license": "CC-BY-4.0",
        "generator_years": "code LLM, 2024 (v0.2: HTML with Tailwind classes)",
        "human_provenance": None,
        "caveats": ["Every page is synthetic and styled with Tailwind utility classes, so "
                    "class-list rules have far more to read here than on the v0.1 pages.",
                    "Fetched at run time and never committed to this repo."],
        "fetch": fetch_hf_text_rows,
        "cells": [{"label": "ai", "lang": "html", "config": "v0.2", "generator": "websight-v0.2"}],
    },
}
