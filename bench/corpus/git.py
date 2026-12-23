import fnmatch
import json
import os
import shutil
import subprocess
import sys

from .common import _slug, read_text_files, sample_indices


# deleted repos prompt for credentials and hang
GIT_STEP_TIMEOUT = 300


def _git(*args, timeout=None):
    try:
        return subprocess.run(
            ["git", *args], capture_output=True, text=True,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"}, timeout=timeout,
        )
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(args, 1, "", f"timed out after {timeout}s")


def _step_error(step, proc):
    return None if proc.returncode == 0 else f"git {step} failed:\n{proc.stderr}"


def _land(dest, what, skip_failures, build):
    # atomic: a killed clone must not look cached
    if os.path.isdir(os.path.join(dest, ".git")):
        return dest
    part = f"{dest}.part"
    shutil.rmtree(part, ignore_errors=True)
    os.makedirs(os.path.dirname(dest) or ".", exist_ok=True)
    error = build(part)
    if error:
        shutil.rmtree(part, ignore_errors=True)
        if skip_failures:
            return None
        raise SystemExit(f"{what}: {error}")
    os.replace(part, dest)
    return dest


def git_clone_ref(repo, ref, dest, what, skip_failures):
    def build(part):
        branch = ["--branch", ref] if ref else []
        return _step_error("clone", _git("clone", "--depth", "1", "--quiet", *branch, repo, part))
    return _land(dest, what, skip_failures, build)


def git_clone_before(repo, cutoff_date, dest, what, skip_failures):
    since = f"{int(cutoff_date[:4]) - 1}-{cutoff_date[5:]}"

    def build(part):
        error = _step_error("clone", _git("clone", "--quiet", f"--shallow-since={since}", repo, part))
        if error:
            return error
        log = _git("-C", part, "log", f"--until={cutoff_date}T00:00:00", "-1", "--format=%H")
        sha = log.stdout.strip()
        if not sha:
            return f"no commit before {cutoff_date} in the shallow history"
        return _step_error("checkout", _git("-C", part, "checkout", "--quiet", sha))
    return _land(dest, what, skip_failures, build)


def git_clone_sha(repo, sha, dest, what, skip_failures):
    def build(part):
        os.makedirs(part)
        for step, args in (("init", ["init", "--quiet"]),
                           ("fetch", ["fetch", "--depth", "1", "--quiet", repo, sha]),
                           ("checkout", ["checkout", "--quiet", "FETCH_HEAD"])):
            error = _step_error(step, _git("-C", part, *args, timeout=GIT_STEP_TIMEOUT))
            if error:
                return error
        return None
    return _land(dest, what, skip_failures, build)


def git_head_sha(clone_dir):
    return subprocess.run(
        ["git", "-C", clone_dir, "rev-parse", "--short=12", "HEAD"],
        capture_output=True, text=True,
    ).stdout.strip()


def git_files(clone_dir, subdirs, glob_pat, exclude=()):
    if isinstance(subdirs, str):
        subdirs = (subdirs,)
    matches = []
    for subdir in subdirs:
        root = os.path.join(clone_dir, subdir)
        if os.path.isfile(root):
            if fnmatch.fnmatch(os.path.basename(root), glob_pat) and not any(x in subdir for x in exclude):
                matches.append(subdir)
            continue
        if not os.path.isdir(root):
            continue
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in (".git", "node_modules")]
            for name in fnmatch.filter(filenames, glob_pat):
                rel = os.path.relpath(os.path.join(dirpath, name), clone_dir).replace(os.sep, "/")
                if any(x in rel for x in exclude):
                    continue
                matches.append(rel)
    return sorted(matches)


def shared_clone_dir(cache_dir, repo, ref):
    git_cache = os.path.join(os.path.dirname(cache_dir), "_git")
    return os.path.join(git_cache, _slug(f"{repo}@{ref or ''}"))


def materialize_from_clone(ds, cell, clone_dir, limit, skip_failures):
    files = git_files(clone_dir, cell["subdir"], cell["glob"], ds.get("exclude", ()))
    if not files:
        if skip_failures:
            return None
        raise SystemExit(f"{ds['name']}/{cell['label']}/{cell['lang']}: 0 files under {cell['subdir']}")
    return read_text_files(clone_dir, files, limit)


def clone_dir_for(ds, cache_dir):
    ref = ds.get("tag") or (f"before-{ds['before']}" if ds.get("before") else None)
    return shared_clone_dir(cache_dir, ds["repo"], ref)


def fetch_git_cell(ds, cell, limit, cache_dir, skip_failures):
    clone_dir = clone_dir_for(ds, cache_dir)
    if git_clone_ref(ds["repo"], ds.get("tag"), clone_dir, ds["name"], skip_failures) is None:
        return None
    return materialize_from_clone(ds, cell, clone_dir, limit, skip_failures)


def fetch_git_before_cell(ds, cell, limit, cache_dir, skip_failures):
    clone_dir = clone_dir_for(ds, cache_dir)
    if git_clone_before(ds["repo"], ds["before"], clone_dir, ds["name"], skip_failures) is None:
        return None
    return materialize_from_clone(ds, cell, clone_dir, limit, skip_failures)


def pinned_set_revision(ds):
    spec = [ds["repos"], [[c.get("subdir"), c["glob"]] for c in ds["cells"]], list(ds.get("exclude", ()))]
    return "pinned-set:" + _slug(json.dumps(spec, sort_keys=True))


def fetch_git_pinned_set(ds, cell, limit, cache_dir, skip_failures):
    pooled, origin = [], {}
    for entry in ds["repos"]:
        url = f"https://github.com/{entry['repo']}"
        dest = shared_clone_dir(cache_dir, url, entry["sha"])
        if git_clone_sha(url, entry["sha"], dest, entry["repo"], skip_failures) is None:
            print(f"skipped {entry['repo']}@{entry['sha'][:12]}: clone failed", file=sys.stderr)
            continue
        for rel in git_files(dest, cell["subdir"], cell["glob"], ds.get("exclude", ())):
            path = os.path.join(dest, rel)
            pooled.append(path)
            origin[path] = f"{entry['repo']}:{rel}"
    if not pooled:
        if skip_failures:
            return None
        raise SystemExit(f"{ds['name']}/{cell['label']}/{cell['lang']}: 0 files across the pinned repos")
    generator = cell.get("generator", ds.get("generator", "unknown"))
    return read_text_files("", pooled, limit, lambda path: {"generator": generator, "domain": origin[path]})
