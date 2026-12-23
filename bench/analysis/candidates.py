import re
import tomllib

from corpus.common import EXT
from corpus.lint import clip
from corpus.metrics import lift, pct, precision, rule_verdict
from .cells import cell_class, cell_files, natlang_of, selected_cells
from .scan import CODE_LANGS, SCOPES, scope_lines

# Flagged lines quoted per split for a candidate.
CAND_EXAMPLES = 6


def load_candidates(path):
    with open(path, "rb") as fh:
        data = tomllib.load(fh)
    for cand in data.get("candidate", ()):
        missing = {"name", "kind", "langs", "scope", "regex", "relation", "tier"} - set(cand)
        if missing:
            raise SystemExit(f"{path}: candidate {cand.get('name')!r} is missing {sorted(missing)}")
        if cand["scope"] not in SCOPES:
            raise SystemExit(f"{path}: candidate {cand['name']!r} has scope {cand['scope']!r}")
        if cand["scope"] == "file" and "min_lines" not in cand:
            raise SystemExit(f"{path}: candidate {cand['name']!r} has scope 'file' and no min_lines")
        if cand["kind"] not in ("code", "prose"):
            raise SystemExit(f"{path}: candidate {cand['name']!r} has kind {cand['kind']!r}")
    return data


def candidate_langs(cand):
    langs = cand["langs"].strip()
    if langs == "code":
        return set(CODE_LANGS)
    if langs == "prose":
        return {"prose"}
    unknown = {x.strip() for x in langs.split(",")} - set(EXT)
    if unknown:
        raise SystemExit(f"candidate {cand['name']!r}: unknown lang(s) {sorted(unknown)}")
    return {x.strip() for x in langs.split(",")}


def compile_candidate(cand):
    return re.compile(cand["regex"], re.IGNORECASE if cand.get("ignorecase") else 0)


NATLANG_ALIASES = {"pt-br": "pt"}


def candidate_natlangs(cand):
    raw = cand.get("natlangs")
    if not raw:
        return None
    return {NATLANG_ALIASES.get(x.strip().lower(), x.strip().lower()) for x in raw.split(",")}


def cell_matches_natlangs(results, cell, natlangs):
    if natlangs is None:
        return True
    stated = natlang_of(results, cell)
    return stated is None or stated in natlangs


# --------------------------------------------------------------------------------------
# Pass a: candidates.
# --------------------------------------------------------------------------------------

COMMENT_RULES = ("SLOP042", "SLOP043")


def cell_has_comments(results, cell):
    na = set(results["na_rules"].get(cell["dataset"], ()))
    return not na.intersection(COMMENT_RULES)


def measure_candidates(results, root, candidates, args):
    compiled = [(c, compile_candidate(c), candidate_langs(c), candidate_natlangs(c)) for c in candidates]
    tallies = {c["name"]: {} for c in candidates}
    for cell in selected_cells(results, args):
        comments_ok = cell_has_comments(results, cell)
        active = [(c, rx) for c, rx, langs, nats in compiled
                  if cell["lang"] in langs and cell_matches_natlangs(results, cell, nats)
                  and (c["scope"] != "comment" or comments_ok)]
        if not active:
            continue
        key = (cell["dataset"], cell["label"], cell["lang"])
        for c, _rx in active:
            tallies[c["name"]][key] = {"files": cell["files"], "hit": 0, "occurrences": 0, "examples": []}
        for name, text in cell_files(root, cell):
            by_scope = {}
            for c, rx in active:
                lines = by_scope.get(c["scope"])
                if lines is None:
                    lines = by_scope[c["scope"]] = scope_lines(text, cell["lang"], c["scope"])
                found = [(n, line) for n, line in lines if n >= c.get("min_lines", 0) and rx.search(line)]
                if not found:
                    continue
                row = tallies[c["name"]][key]
                row["hit"] += 1
                row["occurrences"] += len(found)
                if len(row["examples"]) < CAND_EXAMPLES:
                    n, line = found[0]
                    row["examples"].append({"file": name, "line": n, "text": clip(line.strip(), 1)[0]})
    return tallies


def pool(results, tally, wanted_class):
    files = hit = 0
    for (dataset, label, lang), row in tally.items():
        cell = {"dataset": dataset, "label": label, "lang": lang}
        if cell_class(results, cell) != wanted_class:
            continue
        files += row["files"]
        hit += row["hit"]
    return {"files": files, "hit": hit, "rate": pct(hit, files)}


VERDICT_LABEL = {"nodata": "too few hits", "sep": "separates", "weak": "leans AI",
                  "inv": "leans human", "chance": "at chance"}


def candidate_verdict(human, ai):
    return VERDICT_LABEL[rule_verdict(human["hit"], human["files"], ai["hit"], ai["files"])]


def candidate_rows(results, root, data, args):
    tallies = measure_candidates(results, root, data.get("candidate", ()), args)
    rows = []
    for cand in data.get("candidate", ()):
        tally = tallies[cand["name"]]
        human = pool(results, tally, "human")
        ai = pool(results, tally, "ai")
        splits = [
            {"dataset": dataset, "label": label, "lang": lang, "class": cell_class(
                results, {"dataset": dataset, "label": label, "lang": lang}),
             "files": row["files"], "hit": row["hit"], "occurrences": row["occurrences"],
             "rate": pct(row["hit"], row["files"]), "examples": row["examples"]}
            for (dataset, label, lang), row in sorted(tally.items()) if row["files"]
        ]
        ratio = lift(human["rate"], ai["rate"])
        rows.append({
            "candidate": {k: v for k, v in cand.items()},
            "measured": {
                "human": human, "ai": ai,
                "human_unverified": pool(results, tally, "human-unverified"),
                "ai_variant": pool(results, tally, "ai-variant"),
                "lift": ratio if isinstance(ratio, str) else round(ratio, 2),
                "precision": precision(human["rate"], ai["rate"]),
                "verdict": candidate_verdict(human, ai),
                "splits": splits,
            },
        })
    return rows
