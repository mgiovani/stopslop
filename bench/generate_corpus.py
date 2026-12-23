# /// script
# requires-python = ">=3.10"
# dependencies = ["anthropic"]
# ///
# keep model output verbatim; residue gets measured
import argparse
import os
import sys

from generation.client import DEFAULT_MODEL
from generation.run import run
from generation.seeds import CELLS, resolve_cells
from generation.self_check import self_check


def main():
    parser = argparse.ArgumentParser(description="Synthesize AI-authored corpus cells for cells no public dataset covers.")
    parser.add_argument("--cells", default=",".join(CELLS), help="comma-separated cell names")
    parser.add_argument("--limit", type=int, default=200, help="max files per cell")
    parser.add_argument("--dir", default="target/corpus", help="output root")
    parser.add_argument("--workers", type=int, default=4, help="concurrent API requests")
    parser.add_argument("--model", default=DEFAULT_MODEL, help="Anthropic model id to generate with")
    parser.add_argument("--yes", action="store_true", help="skip the confirmation prompt")
    parser.add_argument("--self-check", action="store_true", help="run offline self-checks and exit")
    args = parser.parse_args()

    if args.self_check:
        self_check()
        return 0

    try:
        args.cells = resolve_cells(args.cells)
    except ValueError as e:
        parser.error(str(e))
    try:
        return run(args)
    except KeyboardInterrupt:
        # os._exit: normal exit waits on in-flight requests
        print("interrupted; in-flight requests still finish and are billed", file=sys.stderr)
        sys.stderr.flush()
        os._exit(130)


if __name__ == "__main__":
    sys.exit(main())
