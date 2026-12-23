import json
import os
import sys

import anthropic

from .briefs import README_BRIEFS, RUST_BRIEFS, TSX_BRIEFS
from .client import DEFAULT_MODEL, PRICE_PER_MTOK, call_claude, estimate_cost
from .run import apply_result, plan_cell, run_one
from .seeds import CELLS, brief_seeds, resolve_cells, select_seeds


def check_seed_selection():
    a = select_seeds(brief_seeds(TSX_BRIEFS), 60)
    b = select_seeds(brief_seeds(TSX_BRIEFS), 60)
    assert [s["id"] for s in a] == [s["id"] for s in b], "same seed pool + same SHUFFLE_SEED must select identically"
    assert [s["id"] for s in a] != [s["row"]["brief"] for s in brief_seeds(TSX_BRIEFS)], "selection should not equal input order"
    assert len(select_seeds(brief_seeds(TSX_BRIEFS), 5)) == 5
    assert len(RUST_BRIEFS) == 60, f"synth-rust wants 60 distinct briefs, has {len(RUST_BRIEFS)}"
    assert len(set(RUST_BRIEFS)) == len(RUST_BRIEFS), "RUST_BRIEFS has a duplicate"


def check_cost_estimate():
    price_in, price_out = PRICE_PER_MTOK[DEFAULT_MODEL]
    got = estimate_cost(10, DEFAULT_MODEL)
    want = 10 * (200 / 1e6 * price_in + 800 / 1e6 * price_out)
    assert abs(got - want) < 1e-12, (got, want)
    assert estimate_cost(0, DEFAULT_MODEL) == 0.0


class _FakeBlock:
    def __init__(self, text):
        self.type = "text"
        self.text = text


class _FakeResponse:
    def __init__(self, stop_reason, text, model):
        self.stop_reason = stop_reason
        self.content = [] if stop_reason == "refusal" else [_FakeBlock(text)]
        self.model = model


class _FakeMessages:
    def __init__(self):
        self.calls = 0

    def create(self, **_kwargs):
        self.calls += 1
        cycle = ["end_turn", "refusal", "max_tokens"][(self.calls - 1) % 3]
        return _FakeResponse(cycle, f"body {self.calls}", f"{DEFAULT_MODEL}-fake")


class _FakeBeta:
    def __init__(self):
        self.messages = _FakeMessages()


class _FakeClient:
    def __init__(self):
        self.beta = _FakeBeta()


def _index_on_disk(cell_dir):
    with open(os.path.join(cell_dir, "index.json"), encoding="utf-8") as fh:
        return json.load(fh)


def check_index_shape_and_write_through():
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        client = _FakeClient()
        cfg = CELLS["synth-en-readme"]
        seeds = select_seeds(brief_seeds(README_BRIEFS), 3)
        plan = [{"cell": "synth-en-readme", "cfg": cfg, "seed": s, "rel": f"ai/prose/{i:05d}.md", "done": False} for i, s in enumerate(seeds, start=1)]
        cell_dir = os.path.join(tmp, "synth", "synth-en-readme")
        index = {}
        counts = {"written": 0, "refused": 0, "truncated": 0, "error": 0, "input_tokens": 0, "output_tokens": 0}
        for item in plan:
            _, result = run_one(client, DEFAULT_MODEL, item)
            apply_result(cell_dir, index, item, result, DEFAULT_MODEL, counts)
            assert _index_on_disk(cell_dir) == index, "index.json on disk must match in-memory state after every applied result"

        assert counts == {"written": 2, "refused": 1, "truncated": 1, "error": 0, "input_tokens": 0, "output_tokens": 0}, counts
        assert len(index) == 3
        for rel, entry in index.items():
            assert set(entry) >= {"generator", "seed", "stop_reason"}, entry
            if entry["stop_reason"] == "refusal":
                assert not os.path.exists(os.path.join(cell_dir, rel))
            else:
                assert entry["served_by"] == f"{DEFAULT_MODEL}-fake"
                assert os.path.exists(os.path.join(cell_dir, rel))

        before = _index_on_disk(cell_dir)
        crashed = False
        try:
            apply_result(cell_dir, index, plan[0], {"error": "connection error: boom"}, DEFAULT_MODEL, counts)
            raise RuntimeError("simulated crash right after an applied result")
        except RuntimeError:
            crashed = True
        assert crashed, "the simulated crash should have propagated past apply_result"
        after = _index_on_disk(cell_dir)
        assert after != before, "the simulated error result should have changed the ledger"
        assert after[plan[0]["rel"]]["error"] == "connection error: boom"


def check_plan_cell_retry():
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        rel0 = "ai/prose/00001.md"
        cell_dir = os.path.join(tmp, "synth", "synth-en-readme")
        os.makedirs(cell_dir, exist_ok=True)
        with open(os.path.join(cell_dir, "index.json"), "w", encoding="utf-8") as fh:
            json.dump({rel0: {"generator": "m", "seed": "x", "error": "rate limited: slow down"}}, fh)
        _cd, _idx, plan = plan_cell("synth-en-readme", CELLS["synth-en-readme"], tmp, tmp, 1)
        assert plan[0]["rel"] == rel0
        assert plan[0]["done"] is False, "an error-only index entry must be retried, not treated as done"

        with open(os.path.join(cell_dir, "index.json"), "w", encoding="utf-8") as fh:
            json.dump({rel0: {"generator": "m", "seed": "x", "stop_reason": "refusal"}}, fh)
        _cd, _idx, plan = plan_cell("synth-en-readme", CELLS["synth-en-readme"], tmp, tmp, 1)
        assert plan[0]["done"] is True, "an entry with a stop_reason is terminal"


def check_cells_dedupe():
    assert resolve_cells("tsx,tsx,synth-tsx") == ["synth-tsx"]
    assert resolve_cells("pt-wiki,en-readme,pt-wiki") == ["synth-pt-wiki", "synth-en-readme"]
    rejected = False
    try:
        resolve_cells("bogus")
    except ValueError:
        rejected = True
    assert rejected, "resolve_cells must reject an unknown cell name"


def check_synth_cells_contract():
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    from corpus.registry import SYNTH_CELLS

    assert set(CELLS) == set(SYNTH_CELLS), "CELLS keys must equal bench/corpus/registry.py's SYNTH_CELLS names"
    for name, spec in SYNTH_CELLS.items():
        assert CELLS[name]["lang"] == spec["lang"], f"{name}: lang must be {spec['lang']!r} to match SYNTH_CELLS"


def check_call_claude_maps_sdk_errors():
    import httpx2

    class _RaisingMessages:
        def create(self, **_kwargs):
            request = httpx2.Request("POST", "https://api.anthropic.com/v1/messages")
            response = httpx2.Response(429, request=request, json={"error": {"type": "rate_limit_error", "message": "slow down"}})
            raise anthropic.RateLimitError("slow down", response=response, body={"error": {"type": "rate_limit_error", "message": "slow down"}})

    class _RaisingBeta:
        def __init__(self):
            self.messages = _RaisingMessages()

    class _RaisingClient:
        def __init__(self):
            self.beta = _RaisingBeta()

    result = call_claude(_RaisingClient(), DEFAULT_MODEL, "prompt")
    assert result == {"error": "rate limited: slow down"}, result


def self_check():
    check_seed_selection()
    check_cost_estimate()
    check_index_shape_and_write_through()
    check_plan_cell_retry()
    check_cells_dedupe()
    check_synth_cells_contract()
    check_call_claude_maps_sdk_errors()
    print("self-check ok")
