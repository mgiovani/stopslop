import math

from corpus.metrics import MIN_AI_FILES, SEPARATES_LIFT, SEPARATES_RATE
from .phrases import MAX_N


# --------------------------------------------------------------------------------------
# Report.
# --------------------------------------------------------------------------------------

def fmt_lift(value):
    return value if isinstance(value, str) else f"{value:.1f}"


def fmt_rate(hit, files, rate):
    return f"{rate:.2f}% ({hit}/{files})"


VERDICT_RANK = {"separates": 0, "leans AI": 1, "at chance": 2, "leans human": 3, "too few hits": 4}


def verdict_sort_key(row):
    lift_value = row["measured"]["lift"]
    if lift_value == "inf":
        as_float = math.inf
    elif isinstance(lift_value, float):
        as_float = lift_value
    else:
        as_float = -math.inf
    return VERDICT_RANK[row["measured"]["verdict"]], -as_float


def candidates_section(rows, data):
    separating = [r for r in rows if r["measured"]["verdict"] == "separates"]
    lines = ["## Candidate tells", "",
             f"{len(separating)} of {len(rows)} candidates separate the splits at lift >= "
             f"{SEPARATES_LIFT:.0f} and an AI rate of at least {SEPARATES_RATE:.0f}%. "
             "Rates pool verified human splits against plain AI splits only.", "",
             "| candidate | scope | langs | verified human | plain AI | lift | verdict |",
             "|---|---|---|---|---|---|---|"]
    for row in sorted(rows, key=verdict_sort_key):
        c, m = row["candidate"], row["measured"]
        lines.append(
            f"| {c['name']} | {c['scope']} | {c['langs']} | "
            f"{fmt_rate(m['human']['hit'], m['human']['files'], m['human']['rate'])} | "
            f"{fmt_rate(m['ai']['hit'], m['ai']['files'], m['ai']['rate'])} | "
            f"{fmt_lift(m['lift'])} | {m['verdict']} |")
    lines.append("")
    for row in rows:
        c, m = row["candidate"], row["measured"]
        lines += [f"### {c['name']}", "",
                  f"- Verdict: **{m['verdict']}**, lift {fmt_lift(m['lift'])}"
                  + (f", precision at a 1:1 mix {m['precision']:.2f}" if m["precision"] is not None else ""),
                  f"- Scope: {c['scope']} on {c['langs']}"
                  + (f", natlangs {c['natlangs']}" if c.get("natlangs") else ""),
                  f"- Relation: {c['relation']} (would open at Tier {c['tier']})",
                  f"- Regex: `{c['regex']}`",
                  f"- Unverified human splits: "
                  f"{fmt_rate(m['human_unverified']['hit'], m['human_unverified']['files'], m['human_unverified']['rate'])}"
                  f"; AI robustness variants: "
                  f"{fmt_rate(m['ai_variant']['hit'], m['ai_variant']['files'], m['ai_variant']['rate'])}",
                  ""]
        if c.get("notes"):
            lines += [c["notes"].strip(), ""]
        lines += ["| split | class | files | hit | rate |", "|---|---|---|---|---|"]
        for s in sorted(m["splits"], key=lambda s: -s["rate"]):
            if not s["hit"]:
                continue
            lines.append(f"| {s['dataset']}/{s['label']}/{s['lang']} | {s['class']} | "
                         f"{s['files']} | {s['hit']} | {s['rate']:.2f}% |")
        quiet = [s for s in m["splits"] if not s["hit"]]
        if quiet:
            lines.append(f"| {len(quiet)} other splits | | | 0 | 0.00% |")
        lines.append("")
        for s in sorted(m["splits"], key=lambda s: -s["rate"])[:4]:
            if not s["examples"]:
                continue
            lines.append(f"Lines from {s['dataset']}/{s['label']}/{s['lang']}:")
            lines.append("")
            for ex in s["examples"]:
                lines.append(f"- `{ex['text']}`")
            lines.append("")
    if data.get("miss"):
        lines += ["## Rules that missed", "",
                  "| rule | what it missed | fix idea |", "|---|---|---|"]
        for m in data["miss"]:
            lines.append(f"| {m['rule']} | {m['what_it_missed']} | {m['fix_idea']} |")
        lines.append("")
    return lines


def messages_section(rows):
    lines = ["## What each rule's message actually was", "",
             "A rule's hit rate hides which of its messages did the firing. Rates are files "
             "carrying that message over all files in the pool.", ""]
    for row in rows:
        head = f"### {row['code']}"
        lines += [head, "", "| message | verified human | plain AI |", "|---|---|---|"]
        for m in row["messages"]:
            lines.append(f"| {m['message']} | {m['human_rate']:.2f}% ({m['human']}) | "
                         f"{m['ai_rate']:.2f}% ({m['ai']}) |")
        if row["folded"]:
            plural = "message" if row["folded"] == 1 else "messages"
            lines.append(f"| {row['folded']} rarer {plural} | | |")
        lines.append("")
    return lines


def phrases_section(groups):
    lines = ["## Phrases far more common in AI files", "",
             f"Every n-gram up to {MAX_N} words present in at least {MIN_AI_FILES} plain-AI "
             "files, ranked by how much more of the AI pool carries it than of the verified "
             "human pool. Prose is counted as written, one table per natural language; code "
             "is counted through its comments. This is where the next candidate comes from, "
             "and a high ratio here is a hypothesis, not a rule.", ""]
    for g in groups:
        if not g["phrases"]:
            continue
        lines += [f"### {g['group']} ({g['ai_files']} AI files, {g['human_files']} verified human)", ""]
        lines += ["Both sides come from the same datasets, so the two halves answer the same "
                  "prompts and a phrase that ranks here is not just this corpus's subject "
                  "matter.", ""] if g["topic_matched"] else [
                  "No dataset clears the human bar on both sides for code, so the human half "
                  "is the pinned 2019 checkouts and the AI half is a different corpus. Topic "
                  "differs as well as authorship: read a domain word here as evidence about "
                  "the corpora, not about models.", ""]
        lines += ["| phrase | AI | verified human | ratio |", "|---|---|---|---|"]
        for p in g["phrases"]:
            lines.append(f"| {p['phrase']} | {p['ai_rate']:.2f}% ({p['ai']}) | "
                         f"{p['human_rate']:.2f}% ({p['human']}) | {p['ratio']:.1f} |")
        lines.append("")
    return lines


def build_analysis_report(payload):
    lines = ["# Corpus analysis", "",
             f"- Corpus: {payload['cells']} cells, {payload['limit'] or 'all'} files per cell",
             f"- Verified human splits: {', '.join(payload['verified']) or 'none'}",
             f"- Unverified human splits (never pooled): {', '.join(payload['unverified']) or 'none'}",
             "", payload["provenance_note"], ""]
    if payload.get("candidates"):
        lines += candidates_section(payload["candidates"], payload["candidates_data"])
    if payload.get("messages"):
        lines += messages_section(payload["messages"])
    if payload.get("phrases"):
        lines += phrases_section(payload["phrases"])
    if payload["candidates_data"].get("paper_caveats"):
        lines += ["## Paper caveats", ""]
        lines += [f"- {c}" for c in payload["candidates_data"]["paper_caveats"]] + [""]
    if payload["candidates_data"].get("dropped"):
        lines += ["## Measured and dropped", ""]
        lines += [f"- {d}" for d in payload["candidates_data"]["dropped"]] + [""]
    return "\n".join(lines).rstrip() + "\n"
