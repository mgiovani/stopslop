from .common import APPLICABLE
from .metrics import (
    LOW_SUPPORT,
    MIN_GENERATOR_FILES,
    density,
    fmt_ratio,
    lift,
    pct,
    precision,
    precision_at_prior,
)


def generator_table(cell, applicable, na_rules):
    by_generator = {}
    for name, meta in cell["index"].items():
        by_generator.setdefault(meta.get("generator", "unknown"), []).append(name)
    generators = sorted(g for g, files in by_generator.items() if len(files) >= MIN_GENERATOR_FILES)
    if not generators:
        return None
    rules = [c for c in applicable if c not in na_rules and len(cell["hits"].get(c, ())) >= LOW_SUPPORT]
    if not rules:
        return None
    generator_sets = {g: set(by_generator[g]) for g in generators}
    header = ["rule"] + generators
    rows = [header, ["---"] * len(header)]
    for code in rules:
        hit_files = cell["hits"].get(code, set())
        row = [code]
        for g in generators:
            files = generator_sets[g]
            row.append(f"{pct(len(hit_files & files), len(files)):.1f}%")
        rows.append(row)
    return "\n".join("| " + " | ".join(r) + " |" for r in rows)


def detail_table(by_label, lang, na_rules):
    applicable = APPLICABLE[lang]
    human, ai = by_label.get("human"), by_label.get("ai")
    robustness = [l for l in ("ai-paraphrased", "ai-refined", "ai-adversarial") if l in by_label]
    header = ["rule"]
    if human:
        header.append("human hits")
    if ai:
        header.append("ai hits")
    header += [f"{l} hits" for l in robustness]
    if human and ai:
        header += ["precision @1:1", "precision @prior", "lift", "human /KLoC" if lang != "prose" else "human /1k words", "ai /KLoC" if lang != "prose" else "ai /1k words"]
    lines = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]

    def hit_cell(cell, code):
        if cell is None:
            return None
        n = len(cell["hits"].get(code, ()))
        return n, pct(n, cell["files"])

    rows = []
    for code in applicable:
        if code in na_rules:
            row = [code] + ["n/a"] * (len(header) - 1)
            rows.append((0.0, row))
            continue
        row = [code]
        h_n = h_pct = a_n = a_pct = 0
        if human:
            h_n, h_pct = hit_cell(human, code)
            row.append(f"{h_n} ({h_pct:.2f}%)")
        if ai:
            a_n, a_pct = hit_cell(ai, code)
            row.append(f"{a_n} ({a_pct:.2f}%)")
        for label in robustness:
            n, p = hit_cell(by_label[label], code)
            row.append(f"{n} ({p:.2f}%)")
        if human and ai:
            star = "*" if 0 < h_n + a_n < LOW_SUPPORT else ""
            row.append(fmt_ratio(precision(h_pct, a_pct)) + star)
            row.append(fmt_ratio(precision_at_prior(a_n, h_n)) + star)
            row.append(fmt_ratio(lift(h_pct, a_pct)))
            row.append(f"{density(human, code, lang):.2f}")
            row.append(f"{density(ai, code, lang):.2f}")
        rows.append((a_pct if ai else h_pct, row))
    rows.sort(key=lambda r: (-r[0], r[1][0]))
    lines += ["| " + " | ".join(r) + " |" for _, r in rows]

    def union_row(label_text, set_key):
        row = [label_text]
        h_n = a_n = h_pct = a_pct = 0
        if human:
            h_n = len(human[set_key])
            h_pct = pct(h_n, human["files"])
            row.append(f"{h_n} ({h_pct:.2f}%)")
        if ai:
            a_n = len(ai[set_key])
            a_pct = pct(a_n, ai["files"])
            row.append(f"{a_n} ({a_pct:.2f}%)")
        for label in robustness:
            c = by_label[label]
            n = len(c[set_key])
            row.append(f"{n} ({pct(n, c['files']):.2f}%)")
        if human and ai:
            row.append(fmt_ratio(precision(h_pct, a_pct)))
            row.append(fmt_ratio(precision_at_prior(a_n, h_n)))
            row.append(fmt_ratio(lift(h_pct, a_pct)))
            row += ["", ""]
        return row

    lines.append("| " + " | ".join(union_row("**any Tier A rule**", "tier_a_hits")) + " |")
    lines.append("| " + " | ".join(union_row("**any rule**", "any_hits")) + " |")
    return "\n".join(lines)


def lang_summary_matrix(lang, datasets_built, registry, only):
    cols = []  # (dataset_name, header_suffix, by_label)
    for name, by_lang in datasets_built.items():
        if lang not in by_lang or name not in only:
            continue
        ds = registry[name]
        suffix = ""
        cells_for_lang = [c for c in ds.get("cells", []) if c.get("lang") == lang]
        if any(c.get("proxy") for c in cells_for_lang):
            suffix += " (js proxy)"
        if ds.get("synthesized"):
            suffix += " (synthesized)"
        cols.append((name, suffix, by_lang[lang], ds.get("na_rules", ())))
    if not cols:
        return None
    header = ["rule"]
    for name, suffix, _by_label, _na in cols:
        header += [f"{name}{suffix} H%", f"{name}{suffix} A%"]
    lines = ["#### " + lang, "", "| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    rule_rows = list(APPLICABLE[lang]) + ["**any Tier A rule**", "**any rule**"]
    for code in rule_rows:
        row = [code]
        for _name, _suffix, by_label, na in cols:
            human, ai = by_label.get("human"), by_label.get("ai")
            if code in na:
                row += ["n/a", "n/a"]
                continue
            for cell, key in ((human, "hits"), (ai, "hits")):
                if cell is None:
                    row.append("")
                    continue
                if code == "**any Tier A rule**":
                    n = len(cell["tier_a_hits"])
                elif code == "**any rule**":
                    n = len(cell["any_hits"])
                else:
                    n = len(cell[key].get(code, ()))
                row.append(f"{pct(n, cell['files']):.2f}%")
        lines.append("| " + " | ".join(row) + " |")
    return "\n".join(lines)
