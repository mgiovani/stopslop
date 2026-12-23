import json
import math
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

from .common import RETRY_SLEEPS, _slug

HF_FILTER_URL = "https://datasets-server.huggingface.co/filter"
HF_ROWS_URL = "https://datasets-server.huggingface.co/rows"
HF_API_URL = "https://huggingface.co/api/datasets"
FILTER_RETRY_SLEEPS = (5, 10, 20)
SCAN_MAX_PAGES = 600
SCAN_MIN_PAGES = 50


def hf_headers():
    token = os.environ.get("HF_TOKEN") or os.environ.get("HF_API_TOKEN")
    return {"Authorization": f"Bearer {token}"} if token else {}


def _looks_retryable(body):
    # error bodies are transient; never cache them
    try:
        return bool(json.loads(body).get("error"))
    except (ValueError, AttributeError):
        return False


def hf_get_cached(url, cache_path, what, skip_failures, sleeps=RETRY_SLEEPS):
    if os.path.exists(cache_path):
        with open(cache_path, encoding="utf-8") as fh:
            return json.load(fh)
    last_err = None
    for attempt, delay in enumerate((0,) + tuple(sleeps)):
        if delay:
            time.sleep(delay)
        try:
            req = urllib.request.Request(url, headers=hf_headers())
            with urllib.request.urlopen(req, timeout=60) as resp:
                body, status = resp.read(), resp.status
        except urllib.error.HTTPError as e:
            body, status = e.read(), e.code
        except (urllib.error.URLError, TimeoutError) as e:
            # read timeouts raise bare TimeoutError, not URLError
            last_err = f"connection error: {getattr(e, 'reason', e)}"
            continue
        if status >= 500 or _looks_retryable(body):
            last_err = f"HTTP {status}: {body[:200]!r}"
            continue
        if status >= 400:
            last_err = f"HTTP {status}: {body[:200]!r}"
            break
        os.makedirs(os.path.dirname(cache_path) or ".", exist_ok=True)
        part = f"{cache_path}.part"
        with open(part, "wb") as fh:
            fh.write(body)
        os.replace(part, cache_path)
        return json.loads(body)
    if skip_failures:
        return None
    raise SystemExit(f"{what}: giving up: {last_err}")


def spread_page_offsets(total, pages):
    if pages <= 0 or total <= 0:
        return []
    share = total / pages
    if total >= 100 * pages:
        return [(min(max(0, int((i + 0.5) * share) - 50), total - 100), 100) for i in range(pages)]
    bounds = [int(round(i * share)) for i in range(pages + 1)]
    bounds[-1] = total
    return [(bounds[i], bounds[i + 1] - bounds[i]) for i in range(pages)]


def _windows_overlap(windows):
    ordered = sorted(windows)
    return any(a[0] + a[1] > b[0] for a, b in zip(ordered, ordered[1:]))


def _paged_rows(call_page, total, want, skip_failures):
    # shortcut: all rows held in memory; stream later
    pages = max(1, math.ceil(want / 100))
    seen, rows = set(), []
    for offset, length in spread_page_offsets(total, pages):
        page = call_page(offset, length)
        if page is None:
            return None
        for r in page["rows"]:
            idx = r.get("row_idx")
            if idx in seen:
                continue
            seen.add(idx)
            rows.append(r["row"])
    return rows[:want]


def hf_filter_sample(dataset, config, split, where, limit, cache_dir, what, skip_failures):
    def call(offset, length):
        params = {"dataset": dataset, "config": config, "split": split, "where": where,
                  "offset": offset, "length": length}
        url = f"{HF_FILTER_URL}?{urllib.parse.urlencode(params)}"
        # length in key, else probe shadows page
        cache_path = os.path.join(cache_dir, f"filter_{_slug(where)}_{offset}_{length}.json")
        return hf_get_cached(url, cache_path, f"{what} (offset {offset})", True, FILTER_RETRY_SLEEPS)

    if os.path.exists(scan_marker(cache_dir, where)):
        return hf_rows_scan(dataset, config, split, where, limit, cache_dir, what, skip_failures)
    probe = call(0, 1)
    if probe is None:
        return hf_rows_scan(dataset, config, split, where, limit, cache_dir, what, skip_failures)
    total = probe["num_rows_total"]
    if total == 0:
        if skip_failures:
            return None
        raise SystemExit(f"{what}: where={where!r} matched 0 rows on the probe call")
    want = total if not limit else min(limit, total)
    rows = _paged_rows(call, total, want, True)
    if rows is None:
        return hf_rows_scan(dataset, config, split, where, want, cache_dir, what, skip_failures)
    return rows


def scan_marker(cache_dir, where):
    return os.path.join(cache_dir, f"scan_{_slug(where)}")


WHERE_TERM = re.compile(r'"(\w+)"\s*(=|<>)\s*(?:\'([^\']*)\'|(-?\d+))')


def where_predicate(where):
    # rows may type MAGE label either way
    terms = WHERE_TERM.findall(where)
    if not terms or len(terms) != where.lower().count(" and ") + 1:
        raise SystemExit(f"where clause is not scannable: {where!r}")
    wanted = [(c, op, s if num == "" else num) for c, op, s, num in terms]
    return lambda row: all(
        (str(row.get(c)) == v) if op == "=" else (str(row.get(c)) != v) for c, op, v in wanted
    )


def scan_order(pages):
    # golden-ratio order keeps early stops spread out
    return sorted(range(pages), key=lambda i: ((i + 1) * 0.6180339887498949) % 1.0)


def hf_rows_scan(dataset, config, split, where, want, cache_dir, what, skip_failures):
    # per-page cap spreads common cells across windows
    keep = where_predicate(where)
    probe = hf_rows_page(dataset, config, split, 0, 1, cache_dir, what, skip_failures)
    if probe is None:
        return None
    total = probe["num_rows_total"]
    sys.stderr.write(f"{what}: /filter unavailable, scanning /rows\n")
    windows = spread_page_offsets(total, min(SCAN_MAX_PAGES, math.ceil(total / 100)))
    per_page = max(1, math.ceil(want / SCAN_MIN_PAGES)) if want else 100
    rows, seen = [], set()
    for i in scan_order(len(windows)):
        offset, length = windows[i]
        page = hf_rows_page(dataset, config, split, offset, length, cache_dir, what, skip_failures)
        if page is None:
            return None
        taken = 0
        for r in page["rows"]:
            if r["row_idx"] in seen or taken >= per_page:
                continue
            seen.add(r["row_idx"])
            if keep(r["row"]):
                rows.append(r["row"])
                taken += 1
        if want and len(rows) >= want:
            break
    if want and len(rows) < want:
        sys.stderr.write(f"{what}: scan found {len(rows)} of {want} rows in {len(windows)} pages\n")
    if not rows:
        if skip_failures:
            return None
        raise SystemExit(f"{what}: scan found no rows for where={where!r}")
    with open(scan_marker(cache_dir, where), "w", encoding="utf-8") as fh:
        fh.write(where)
    return rows[:want] if want else rows


def hf_rows_page(dataset, config, split, offset, length, cache_dir, what, skip_failures):
    params = {"dataset": dataset, "config": config, "split": split, "offset": offset, "length": length}
    url = f"{HF_ROWS_URL}?{urllib.parse.urlencode(params)}"
    cache_path = os.path.join(cache_dir, f"rows_{config}_{split}_{offset}_{length}.json")
    return hf_get_cached(url, cache_path, f"{what} (offset {offset})", skip_failures)


def hf_rows_sample(dataset, config, split, limit, cache_dir, what, skip_failures):
    probe = hf_rows_page(dataset, config, split, 0, 1, cache_dir, what, skip_failures)
    if probe is None:
        return None
    total = probe["num_rows_total"]
    if total == 0:
        return []
    want = total if not limit else min(limit, total)
    return _paged_rows(
        lambda offset, length: hf_rows_page(dataset, config, split, offset, length, cache_dir, what, skip_failures),
        total, want, skip_failures,
    )


def hf_revision(dataset_id, cache_dir, skip_failures):
    cache_path = os.path.join(cache_dir, "revision.json")
    data = hf_get_cached(f"{HF_API_URL}/{dataset_id}", cache_path, f"{dataset_id} revision", skip_failures)
    return data["sha"][:12] if data else "unknown (fetch failed)"
