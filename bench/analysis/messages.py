from corpus.metrics import pct
from .cells import cell_class, selected_cells

# pct scale is 0-100, not a fraction
MESSAGE_FLOOR = 2.0


# --------------------------------------------------------------------------------------
# Pass b: per-message breakdown.
# --------------------------------------------------------------------------------------

def message_rows(results, args):
    cells = selected_cells(results, args)
    pools = {"human": {}, "ai": {}}
    totals = {"human": {}, "ai": {}}
    for cell in cells:
        klass = cell_class(results, cell)
        if klass not in pools:
            continue
        na = set(results["na_rules"].get(cell["dataset"], ()))
        for code in results["applicable"].get(cell["lang"], ()):
            if code not in na:
                totals[klass][code] = totals[klass].get(code, 0) + cell["files"]
        for code, by_msg in cell["msgs"].items():
            if code in na:
                continue
            for msg, files in by_msg.items():
                bucket = pools[klass].setdefault(code, {})
                bucket[msg] = bucket.get(msg, 0) + files
    rows = []
    for code in sorted(set(pools["human"]) | set(pools["ai"])):
        ht, at = totals["human"].get(code, 0), totals["ai"].get(code, 0)
        msgs = []
        for msg in sorted(set(pools["human"].get(code, {})) | set(pools["ai"].get(code, {}))):
            h = pools["human"].get(code, {}).get(msg, 0)
            a = pools["ai"].get(code, {}).get(msg, 0)
            msgs.append({"message": msg, "human": h, "ai": a,
                         "human_rate": pct(h, ht), "ai_rate": pct(a, at)})
        msgs.sort(key=lambda m: (-m["ai"], -m["human"], m["message"]))
        keep = [m for m in msgs if max(m["human_rate"], m["ai_rate"]) >= MESSAGE_FLOOR] or msgs[:1]
        rows.append({"code": code, "human_files": ht, "ai_files": at,
                     "messages": keep, "folded": len(msgs) - len(keep)})
    return rows
