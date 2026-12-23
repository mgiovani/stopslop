import re

from corpus.lint import clip
from corpus.metrics import MIN_AI_FILES, pct
from .cells import cell_class, cell_files, natlang_of, selected_cells
from .scan import CODE_LANGS, comment_lines

TOP_PHRASES = 150
PHRASE_EXAMPLES = 3
MAX_N = 4
WORD = re.compile(r"[^\W\d_]+(?:'[^\W\d_]+)*", re.UNICODE)
BPE_MARKERS = re.compile(r"[ĠĊ]")

STOPWORDS = frozenset("""
a an and are as at be been but by can could do does for from had has have he her his i if in
is it its me my no not of on or our she so than that the their them then there these they
this to too was we were what when which who will with would you your
a as ao aos com como da das de do dos e em na nas no nos o os ou para pela pelas pelo pelos
por que se sem seu seus sua suas um uma umas uns é são foi ser tem têm mais mas muito também
""".split())


# --------------------------------------------------------------------------------------
# Pass c: phrase differential.
# --------------------------------------------------------------------------------------

def cell_text_lines(text, lang):
    if lang == "prose":
        return [line for line in text.split("\n") if line.strip()]
    return [body for _n, body in comment_lines(text, lang)]


def tokenize(line):
    return [w.lower() for w in WORD.findall(BPE_MARKERS.sub(" ", line))]


def file_ngrams(lines, n):
    out = set()
    for line in lines:
        words = tokenize(line)
        for i in range(len(words) - n + 1):
            out.add(tuple(words[i:i + n]))
    return out


def paired_cells(results, args, langs, natlang=None):
    # one-sided datasets would rank topics as style
    by_pair = {}
    for cell in selected_cells(results, args, langs=langs):
        if natlang and natlang_of(results, cell) != natlang:
            continue
        by_pair.setdefault((cell["dataset"], cell["lang"]), []).append(cell)
    out = []
    for cells in by_pair.values():
        classes = {cell_class(results, c) for c in cells}
        if "human" in classes and "ai" in classes:
            out += [c for c in cells if cell_class(results, c) in ("human", "ai")]
    return out


def lang_paired_cells(results, args, langs):
    out = [c for c in selected_cells(results, args, langs=langs)
           if cell_class(results, c) in ("human", "ai")]
    by_lang = {}
    for cell in out:
        by_lang.setdefault(cell["lang"], set()).add(cell_class(results, cell))
    return [c for c in out if by_lang[c["lang"]] == {"human", "ai"}]


def phrase_pass(results, root, cells):
    docs = []  # (class, dataset, filename, lines) per file
    for cell in cells:
        klass = cell_class(results, cell)
        for name, text in cell_files(root, cell):
            docs.append((klass, cell["dataset"], name, cell_text_lines(text, cell["lang"])))
    totals = {"human": sum(1 for d in docs if d[0] == "human"), "ai": sum(1 for d in docs if d[0] == "ai")}
    if not totals["ai"]:
        return {}, totals
    surviving, kept = {}, None
    for n in range(1, MAX_N + 1):
        counts = {}
        for klass, _dataset, _name, lines in docs:
            for gram in file_ngrams(lines, n):
                if kept is not None and gram[:-1] not in kept:
                    continue
                slot = counts.setdefault(gram, [0, 0])
                slot[0 if klass == "human" else 1] += 1
        kept = {gram for gram, (_h, a) in counts.items() if a >= MIN_AI_FILES}
        if not kept:
            break
        surviving.update({gram: counts[gram] for gram in kept})
    return surviving, totals


def phrase_rows(results, root, cells, label, topic_matched):
    counts, totals = phrase_pass(results, root, cells)
    rows = []
    for gram, (h, a) in counts.items():
        if a < MIN_AI_FILES or all(w in STOPWORDS for w in gram):
            continue
        h_rate, a_rate = pct(h, totals["human"]), pct(a, totals["ai"])
        ratio = a_rate / (h_rate + pct(1, max(1, totals["human"])))
        rows.append({"phrase": " ".join(gram), "human": h, "ai": a,
                     "human_rate": h_rate, "ai_rate": a_rate, "ratio": round(ratio, 2)})
    rows.sort(key=lambda r: (-r["ratio"], -r["ai"], r["phrase"]))
    return {"group": label, "topic_matched": topic_matched, "cells": cells,
            "human_files": totals["human"], "ai_files": totals["ai"], "phrases": rows[:TOP_PHRASES]}


def phrase_examples(results, root, groups):
    for g in groups:
        phrases = {p["phrase"]: [] for p in g["phrases"]}
        if not phrases:
            continue
        patterns = {p: re.compile(r"\b" + r"\s+".join(re.escape(w) for w in p.split()) + r"\b", re.IGNORECASE)
                    for p in phrases}
        for cell in g["cells"]:
            if cell_class(results, cell) != "ai":
                continue
            pending = [p for p, seen in phrases.items() if len(seen) < PHRASE_EXAMPLES]
            if not pending:
                break
            for _name, text in cell_files(root, cell):
                for line in cell_text_lines(text, cell["lang"]):
                    # must match the substitution tokenize applies
                    clean = BPE_MARKERS.sub(" ", line)
                    for p in list(pending):
                        if len(phrases[p]) >= PHRASE_EXAMPLES:
                            pending.remove(p)
                            continue
                        if patterns[p].search(clean):
                            phrases[p].append(clip(clean.strip(), 1)[0])
        for p in g["phrases"]:
            p["examples"] = phrases[p["phrase"]]
    for g in groups:
        del g["cells"]
    return groups


def phrase_groups(results, root, args):
    groups = []
    for nat, label in (("en", "prose, English"), ("pt", "prose, Portuguese")):
        cells = paired_cells(results, args, {"prose"}, natlang=nat)
        if cells:
            groups.append(phrase_rows(results, root, cells, label, True))
    code = lang_paired_cells(results, args, set(CODE_LANGS))
    if code:
        groups.append(phrase_rows(results, root, code, "code comments", False))
    return [g for g in groups if g["phrases"]]
