import os

from corpus.common import VERIFIED


# --------------------------------------------------------------------------------------
# Corpus access.
# --------------------------------------------------------------------------------------

def cell_dir(root, cell):
    return os.path.join(root, cell["dataset"], cell["label"], cell["lang"])


def cell_files(root, cell):
    directory = cell_dir(root, cell)
    if not os.path.isdir(directory):
        raise SystemExit(f"{directory}: cell missing; rerun just corpus-fetch")
    for name in sorted(f for f in os.listdir(directory) if not f.startswith(".")):
        with open(os.path.join(directory, name), encoding="utf-8", errors="replace") as fh:
            yield name, fh.read()


def is_verified_human(results, cell):
    return cell["label"] == "human" and results["datasets"][cell["dataset"]]["human_provenance"] in VERIFIED


def cell_class(results, cell):
    if cell["label"] == "human":
        return "human" if is_verified_human(results, cell) else "human-unverified"
    return "ai" if cell["label"] == "ai" else "ai-variant"


def selected_cells(results, args, langs=None):
    out = []
    for cell in results["cells"]:
        if langs and cell["lang"] not in langs:
            continue
        if args.langs and cell["lang"] not in args.langs:
            continue
        if args.datasets and cell["dataset"] not in args.datasets:
            continue
        out.append(cell)
    return out


def natlang_of(results, cell):
    stated = results["datasets"][cell["dataset"]].get("natural_language") or ""
    return stated if stated in ("en", "pt") else None
