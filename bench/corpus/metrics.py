LOW_SUPPORT = 20
MIN_GENERATOR_FILES = 20
MIN_AI_FILES = 15
SEPARATES_LIFT = 3
SEPARATES_RATE = 1


def precision(rate_h, rate_ai):
    if rate_h + rate_ai == 0:
        return None
    return rate_ai / (rate_h + rate_ai)


def precision_at_prior(hits_ai, hits_h):
    if hits_ai + hits_h == 0:
        return None
    return hits_ai / (hits_ai + hits_h)


def lift(rate_h, rate_ai):
    if rate_h == 0:
        return "inf" if rate_ai > 0 else "n/a"
    return rate_ai / rate_h


def pct(n, total):
    return 100.0 * n / total if total else 0.0


def per_kloc(findings_n, lines):
    return 1000.0 * findings_n / lines if lines else 0.0


def per_1k_words(findings_n, words):
    return 1000.0 * findings_n / words if words else 0.0


def density(cell, code, lang):
    n = cell["totals"].get(code, 0)
    return per_1k_words(n, cell["words_total"]) if lang == "prose" else per_kloc(n, cell["stats"]["lines"])


def dist(counts):
    ordered = sorted(counts.items(), key=lambda kv: -kv[1])
    return ", ".join(f"{k} {v}" for k, v in ordered[:8]) or "none"


def fmt_ratio(x):
    if x is None:
        return "n/a"
    if x == "inf":
        return "inf"
    if x == "n/a":
        return "n/a"
    return f"{x:.2f}"


def rule_verdict(h_files, h_total, a_files, a_total):
    if a_files < MIN_AI_FILES:
        return "nodata"
    ratio = lift(pct(h_files, h_total), pct(a_files, a_total))
    if ratio == "inf" or (isinstance(ratio, float) and ratio >= SEPARATES_LIFT and pct(a_files, a_total) >= SEPARATES_RATE):
        return "sep"
    if isinstance(ratio, float) and ratio >= 1.5:
        return "weak"
    if isinstance(ratio, float) and ratio < 0.67:
        return "inv"
    return "chance"
