import argparse
import json
import os
import signal
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

from check import BUILD, input_file, validate


def measure_run(program, data, directory, timeout=60):
    def timed_out(signum, frame):
        raise TimeoutError(f"catalog site generation exceeded {timeout} seconds")

    started = time.monotonic()
    process = subprocess.Popen([program, data], cwd=directory)
    previous = signal.signal(signal.SIGALRM, timed_out)
    try:
        signal.setitimer(signal.ITIMER_REAL, timeout)
        _, status, usage = os.wait4(process.pid, 0)
        elapsed = time.monotonic() - started
        process.returncode = os.waitstatus_to_exitcode(status)
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)
        if process.returncode is None:
            process.kill()
            process.wait()
    if process.returncode:
        raise subprocess.CalledProcessError(process.returncode, process.args)
    rss_kib = usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1)
    return elapsed, rss_kib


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
        times = []
        peaks = []
        for run in range(3):
            output = root / str(run)
            output.mkdir()
            elapsed, peak = measure_run(program, data, output)
            times.append(elapsed)
            peaks.append(peak)
            validate(output, rows)
        print(json.dumps(dict(task="catalog_site", lang=options.lang, pages=len(rows) + 1,
                              runs=len(times), runtime_s=round(statistics.median(times), 4),
                              peak_kib=max(peaks), binary_bytes=program.stat().st_size,
                              build_s=round(build_seconds, 3))))


if __name__ == "__main__":
    main()
