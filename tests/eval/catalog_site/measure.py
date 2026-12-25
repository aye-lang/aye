import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

from check import BUILD, TASK, input_file, validate

sys.path.append(str(TASK.parent))
import timed


def main():
    args = argparse.ArgumentParser()
    args.add_argument("lang", choices=["aye", "go", "rust", "zig"])
    args.add_argument("source", type=Path)
    options = args.parse_args()
    rows = [(f"entry-{i}", f"Species {i} & relatives",
             f'Observations for plot {i}: growth < 10 cm, marked "annual".')
            for i in range(1000)]
    with tempfile.TemporaryDirectory(prefix="aye-catalog-bench-") as temp:
        root = Path(temp)
        program = root / "catalog"
        env = dict(os.environ, GOCACHE=str(root / "go-cache"),
                   ZIG_LOCAL_CACHE_DIR=str(root / "zig-local"),
                   ZIG_GLOBAL_CACHE_DIR=str(root / "zig-global"))
        started = time.monotonic()
        subprocess.run(["bash", BUILD, options.lang, options.source.resolve(), program, "fast"],
                       check=True, env=env, stdout=sys.stderr)
        build_seconds = time.monotonic() - started
        subprocess.run(["strip", program], check=True)
        data = root / "entries.tsv"
        input_file(data, rows)
        launcher = timed.build_launcher(root)
        times = []
        peaks = []
        for run in range(3):
            output = root / str(run)
            output.mkdir()
            elapsed, _, peak = timed.run(launcher, [program, data], output)
            times.append(elapsed)
            peaks.append(peak)
            validate(output, rows)
        print(json.dumps(dict(task="catalog_site", lang=options.lang, pages=len(rows) + 1,
                              runs=len(times), runtime_s=round(statistics.median(times), 4),
                              peak_kib=max(peaks), binary_bytes=program.stat().st_size,
                              build_s=round(build_seconds, 3))))


if __name__ == "__main__":
    main()
