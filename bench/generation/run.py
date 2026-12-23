import concurrent.futures
import json
import os
import sys
import threading

import anthropic

from .client import (
    ASSUMED_INPUT_TOKENS,
    ASSUMED_OUTPUT_TOKENS,
    AUTH_HELP,
    AuthUnresolved,
    MAX_TOKENS,
    call_claude,
    estimate_cost,
)
from .seeds import CELLS, select_seeds


def plan_cell(cell_name, cfg, cache_dir, out_dir, limit):
    seeds = select_seeds(cfg["seeds"](cache_dir), limit)
    cell_dir = os.path.join(out_dir, "synth", cell_name)
    index_path = os.path.join(cell_dir, "index.json")
    if os.path.exists(index_path):
        with open(index_path, encoding="utf-8") as fh:
            index = json.load(fh)
    else:
        index = {}
    plan = []
    for i, seed in enumerate(seeds, start=1):
        rel = f"ai/{cfg['lang']}/{i:05d}.{cfg['ext']}"
        # error-only entries are transient and must retry
        done = "stop_reason" in index.get(rel, {})
        plan.append({"cell": cell_name, "cfg": cfg, "seed": seed, "rel": rel, "done": done})
    return cell_dir, index, plan


def run_one(client, model, item):
    prompt = item["cfg"]["prompt"](item["seed"])
    try:
        result = call_claude(client, model, prompt)
    except AuthUnresolved:
        return item, {"auth_error": True}
    return item, result


def persist_index(cell_dir, index):
    os.makedirs(cell_dir, exist_ok=True)
    path = os.path.join(cell_dir, "index.json")
    part = f"{path}.part"
    with open(part, "w", encoding="utf-8") as fh:
        json.dump(index, fh, indent=2, sort_keys=True)
        fh.write("\n")
    os.replace(part, path)


# shortcut: one global lock; split if contended
_INDEX_LOCK = threading.Lock()


def apply_result(cell_dir, index, item, result, model, counts):
    # persist before returning: results are already paid
    rel = item["rel"]
    with _INDEX_LOCK:
        if "error" in result:
            index[rel] = {"generator": model, "seed": item["seed"]["id"], "error": result["error"]}
            counts["error"] += 1
            persist_index(cell_dir, index)
            return
        entry = {"generator": model, "seed": item["seed"]["id"], "stop_reason": result["stop_reason"]}
        if result["stop_reason"] == "refusal":
            index[rel] = entry
            counts["refused"] += 1
            persist_index(cell_dir, index)
            return
        entry["served_by"] = result["served_by"]
        if result.get("input_tokens") is not None:
            entry["input_tokens"] = result["input_tokens"]
            counts["input_tokens"] += result["input_tokens"]
        if result.get("output_tokens") is not None:
            entry["output_tokens"] = result["output_tokens"]
            counts["output_tokens"] += result["output_tokens"]
        index[rel] = entry
        path = os.path.join(cell_dir, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(result["text"])
        persist_index(cell_dir, index)
        counts["written"] += 1
        if result["stop_reason"] == "max_tokens":
            counts["truncated"] += 1


def confirm(n_pending, model, auto_yes):
    floor = estimate_cost(n_pending, model)
    ceiling = estimate_cost(n_pending, model, MAX_TOKENS)
    print(f"about to make {n_pending} request(s), estimated cost ${floor:.4f} (assumed, "
          f"{ASSUMED_INPUT_TOKENS} input / {ASSUMED_OUTPUT_TOKENS} output tokens per request) "
          f"to ${ceiling:.4f} (ceiling, max_tokens={MAX_TOKENS} output tokens per request)")
    if n_pending == 0:
        return True
    if auto_yes:
        return True
    if not sys.stdin.isatty():
        print("refusing to spend money non-interactively without --yes", file=sys.stderr)
        return False
    return input("proceed? [y/N] ").strip().lower() == "y"


def execute_pending(client, model, workers, pending, cell_dir_by_name, index_by_name, counts_by_cell):
    cell_dir0, index0, item0 = pending[0]
    _, result0 = run_one(client, model, item0)
    if result0.get("auth_error"):
        print(f"error: {AUTH_HELP}", file=sys.stderr)
        return 2
    apply_result(cell_dir0, index0, item0, result0, model, counts_by_cell[item0["cell"]])

    rest = pending[1:]
    # no with block: exit would join workers
    pool = concurrent.futures.ThreadPoolExecutor(max_workers=workers)
    futures = [pool.submit(run_one, client, model, item) for _cd, _idx, item in rest]
    try:
        for future in concurrent.futures.as_completed(futures):
            item, result = future.result()
            if result.get("auth_error"):
                print(f"error: {AUTH_HELP}", file=sys.stderr)
                pool.shutdown(wait=False, cancel_futures=True)
                return 2
            apply_result(cell_dir_by_name[item["cell"]], index_by_name[item["cell"]], item, result, model, counts_by_cell[item["cell"]])
    except KeyboardInterrupt:
        # in-flight requests keep running and are billed
        pool.shutdown(wait=False, cancel_futures=True)
        raise
    pool.shutdown(wait=True)
    return 0


def run(args):
    cache_dir = os.path.join(args.dir, "cache", "seeds")
    plans = []
    for cell_name in args.cells:
        cell_dir, index, plan = plan_cell(cell_name, CELLS[cell_name], cache_dir, args.dir, args.limit)
        plans.append((cell_name, cell_dir, index, plan))

    pending = [(cell_dir, index, item) for _cell, cell_dir, index, plan in plans for item in plan if not item["done"]]
    if not confirm(len(pending), args.model, args.yes):
        return 1
    if not pending:
        for cell_name, _cell_dir, _index, plan in plans:
            print(f"{cell_name}: {len(plan)} selected, 0 pending (already done)")
        return 0

    client = anthropic.Anthropic()
    counts_by_cell = {
        cell_name: {"written": 0, "refused": 0, "truncated": 0, "error": 0, "input_tokens": 0, "output_tokens": 0}
        for cell_name, *_ in plans
    }
    cell_dir_by_name = {cell_name: cell_dir for cell_name, cell_dir, _index, _plan in plans}
    index_by_name = {cell_name: index for cell_name, _cell_dir, index, _plan in plans}

    try:
        status = execute_pending(client, args.model, args.workers, pending, cell_dir_by_name, index_by_name, counts_by_cell)
    finally:
        for cell_name, *_rest in plans:
            c = counts_by_cell[cell_name]
            print(f"{cell_name}: written {c['written']}, refused {c['refused']}, truncated {c['truncated']}, errored {c['error']}")
        total_in = sum(c["input_tokens"] for c in counts_by_cell.values())
        total_out = sum(c["output_tokens"] for c in counts_by_cell.values())
        if total_in or total_out:
            print(f"measured usage: {total_in} input tokens, {total_out} output tokens across this run")
    return status
