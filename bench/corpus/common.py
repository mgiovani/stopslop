import hashlib
import os
import shutil
import time
import urllib.error
import urllib.request

# datasets-server builds indexes lazily, answering 500 meanwhile
RETRY_SLEEPS = (5, 10, 20, 40, 60, 60, 90, 120, 120, 120)
MANIFEST = "fetched.json"
RESULTS_SCHEMA = 1
VERIFIED = ("pinned-2019", "verified-authors")
PROVENANCE = VERIFIED + ("unverified",)
PROVENANCE_NOTE = (
    "The splits below were collected after coding assistants and chat models came into "
    "general use, so nobody can guarantee their human side was written without one unless "
    "the dataset's authors verified it. They are fetched, scored and read exactly like the "
    "splits above, but they stay out of the pooled human rates, the lift and precision "
    "columns, and the takeaways."
)

EXT = {
    "python": "py", "go": "go", "rust": "rs", "typescript": "ts", "tsx": "tsx", "prose": "md",
    "html": "html", "css": "css",
}
JS_PROXY = "javascript written as .ts; SLOP007 cannot fire"

APPLICABLE = {
    "python": (
        "SLOP001", "SLOP002", "SLOP003", "SLOP004", "SLOP006", "SLOP008",
        "SLOP009", "SLOP037", "SLOP039", "SLOP040", "SLOP042", "SLOP043", "SLOP050", "SLOP051", "SLOP060", "SLOP045", "SLOP057",
    ),
    "go": (
        "SLOP001", "SLOP002", "SLOP003", "SLOP004", "SLOP005", "SLOP008",
        "SLOP009", "SLOP037", "SLOP039", "SLOP042", "SLOP043", "SLOP050", "SLOP051", "SLOP060", "SLOP057", "SLOP061", "SLOP068",
    ),
    "rust": (
        "SLOP001", "SLOP002", "SLOP003", "SLOP004", "SLOP005", "SLOP008",
        "SLOP009", "SLOP037", "SLOP039", "SLOP042", "SLOP043", "SLOP050", "SLOP051", "SLOP060", "SLOP045", "SLOP057",
    ),
    "typescript": (
        "SLOP001", "SLOP002", "SLOP003", "SLOP004", "SLOP005", "SLOP007", "SLOP008",
        "SLOP009", "SLOP037", "SLOP038", "SLOP039", "SLOP040", "SLOP042", "SLOP043", "SLOP050", "SLOP051", "SLOP060",
        "SLOP045", "SLOP057", "SLOP061", "SLOP062",
    ),
    "tsx": (
        "SLOP001", "SLOP002", "SLOP003", "SLOP004", "SLOP005", "SLOP007", "SLOP008",
        "SLOP009", "SLOP037", "SLOP038", "SLOP039", "SLOP040", "SLOP042", "SLOP043", "SLOP050", "SLOP051", "SLOP060",
        "SLOP045", "SLOP052", "SLOP053", "SLOP054", "SLOP055", "SLOP057", "SLOP061", "SLOP062", "SLOP063",
        "SLOP071", "SLOP072",
    ),
    "prose": (
        "SLOP011", "SLOP012", "SLOP013", "SLOP014", "SLOP015", "SLOP016", "SLOP017",
        "SLOP018", "SLOP019", "SLOP020", "SLOP021", "SLOP022", "SLOP023", "SLOP024",
        "SLOP025", "SLOP026", "SLOP027", "SLOP028", "SLOP029", "SLOP030", "SLOP031",
        "SLOP032", "SLOP033", "SLOP034", "SLOP035", "SLOP036", "SLOP041", "SLOP057",
        "SLOP058", "SLOP059",
    ),
    "html": (
        "SLOP001", "SLOP009", "SLOP011", "SLOP012", "SLOP013", "SLOP014", "SLOP015", "SLOP016",
        "SLOP017", "SLOP018", "SLOP019", "SLOP020", "SLOP021", "SLOP022", "SLOP023", "SLOP024",
        "SLOP025", "SLOP026", "SLOP027", "SLOP028", "SLOP029", "SLOP030", "SLOP031", "SLOP032",
        "SLOP033", "SLOP034", "SLOP035", "SLOP036", "SLOP041", "SLOP044",
        "SLOP052", "SLOP053", "SLOP054", "SLOP055", "SLOP056", "SLOP057",
        "SLOP058", "SLOP059", "SLOP063", "SLOP064", "SLOP065", "SLOP066", "SLOP067",
        "SLOP070", "SLOP071", "SLOP072",
    ),
    "css": (
        "SLOP052", "SLOP053", "SLOP054", "SLOP056", "SLOP064", "SLOP065", "SLOP066", "SLOP067", "SLOP070",
    ),
}
UNSCOREABLE_NOTE = (
    "SLOP010 names every code `Lang` too, but its check needs a dependency manifest a "
    "per-file corpus cell has no reason to carry, so it can never fire here and the "
    "tables leave it out rather than show a rule that structurally cannot score. SLOP046-SLOP048 "
    "(images) are left out for the plainer reason that no registered dataset carries an image "
    "cell. SLOP045 reads only files of 60+ "
    "non-blank lines, which excludes nearly every file in the snippet and contest corpora "
    "(2.6% of AIGCodeSet's human `.py` files clear it): its 0% there means it barely ran, "
    "not that it found nothing. The pinned standard libraries clear it (67% of rust-std)."
)


def sample_indices(n_total, limit):
    if not limit or limit >= n_total:
        return list(range(n_total))
    return [i * n_total // limit for i in range(limit)]


def spread_labeled(by_label, limit):
    return {label: [items[i] for i in sample_indices(len(items), limit)] for label, items in by_label.items()}


def spread_pair(human_items, ai_items, limit):
    return spread_labeled({"human": human_items, "ai": ai_items}, limit)


def fetch(url, dest, what, skip_failures, headers=None):
    if os.path.exists(dest):
        return dest
    os.makedirs(os.path.dirname(dest) or ".", exist_ok=True)
    last_err = None
    for attempt, delay in enumerate((0,) + RETRY_SLEEPS):
        if delay:
            time.sleep(delay)
        part = f"{dest}.part"
        try:
            req = urllib.request.Request(url, headers=headers or {})
            with urllib.request.urlopen(req, timeout=120) as resp, open(part, "wb") as out:
                shutil.copyfileobj(resp, out)
        except urllib.error.HTTPError as e:
            last_err = f"HTTP {e.code}"
            if e.code >= 500:
                continue
            break
        except (urllib.error.URLError, TimeoutError) as e:
            last_err = f"connection error: {getattr(e, 'reason', e)}"
            continue
        os.replace(part, dest)
        return dest
    if skip_failures:
        return None
    raise SystemExit(f"{what}: giving up: {last_err}")


def _slug(text):
    return hashlib.sha1(text.encode("utf-8")).hexdigest()[:16]


def read_text_files(clone_dir, files, limit, meta=None):
    idx = sample_indices(len(files), limit)
    items = []
    for i in idx:
        rel = files[i]
        with open(os.path.join(clone_dir, rel), encoding="utf-8", errors="replace") as fh:
            text = fh.read()
        items.append((text, meta(rel) if meta else {"generator": "human", "domain": rel}))
    return items
