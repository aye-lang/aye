import argparse
import http.client
import json
import os
from pathlib import Path
import select
import shutil
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager

ROOT = Path(__file__).resolve().parents[2]
EXAMPLE = ROOT / "kit/examples/sqlite-value"


@contextmanager
def serve(binary, database):
    with subprocess.Popen([binary, database, "0"], stdout=subprocess.PIPE, text=True) as server:
        try:
            if not select.select([server.stdout], [], [], 10)[0]:
                raise TimeoutError("server did not print its port")
            port = server.stdout.readline()
            if not port.strip().isdigit():
                raise RuntimeError("server exited before opening a listener")
            yield int(port)
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
                raise
        if server.returncode:
            raise RuntimeError(f"server exited with status {server.returncode}")


def request(port, method, expected, body=None):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        conn.request(method, "/value", body, {"Content-Type": "application/json"})
        response = conn.getresponse()
        data = json.loads(response.read())
        if (response.status, response.getheader("Content-Type"), data) != (
                200, "application/json", {"value": expected}):
            raise RuntimeError(f"{method} /value returned {response.status} {data!r}")
    finally:
        conn.close()


def smoke(binary, database):
    number = 9007199254740993
    with serve(binary, database) as port:
        request(port, "GET", 0)
        request(port, "PUT", number, json.dumps({"value": number}))
    with serve(binary, database) as port:
        request(port, "GET", number)


def benchmark(aye, work):
    src = work / "replay"
    src.mkdir()
    shutil.copy(EXAMPLE / "value.aye", src)
    shutil.copy(Path(__file__).with_suffix(".aye"), src / "main.aye")
    server, replay = work / "server", work / "read"
    for source, executable in [(EXAMPLE, server), (src, replay)]:
        subprocess.run([aye, "build", "--mode", "fast", source, "-o", executable], check=True)
    times, peaks = [], []
    for i in range(3):
        trial = work / str(i)
        trial.mkdir()
        with subprocess.Popen([replay], cwd=trial, stdout=subprocess.PIPE, text=True) as child:
            deadline = time.monotonic() + 60
            while True:
                pid, status, usage = os.wait4(child.pid, os.WNOHANG)
                if pid:
                    break
                if time.monotonic() >= deadline:
                    child.kill()
                    child.wait()
                    raise TimeoutError("SQLite replay exceeded 60 seconds")
                time.sleep(0.01)
            child.returncode = os.waitstatus_to_exitcode(status)
            elapsed = child.stdout.read()
            if child.returncode:
                raise RuntimeError(f"replay exited with status {child.returncode}")
        with sqlite3.connect(trial / "bench.sqlite") as db:
            if db.execute("SELECT id, value FROM settings").fetchall() != [(1, 42)]:
                raise RuntimeError("persisted result differs")
        times.append(int(elapsed))
        peaks.append(usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024))
    print(json.dumps({"reads_per_trial": 10000, "elapsed_ms": times,
                      "median_ms": statistics.median(times), "peak_rss_bytes": peaks,
                      "server_binary_bytes": server.stat().st_size}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--aye", default="aye")
    parser.add_argument("--http-smoke", type=Path, metavar="SERVER")
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        if options.http_smoke:
            smoke(options.http_smoke.resolve(), Path(tmp) / "value.sqlite")
        else:
            benchmark(options.aye, Path(tmp))
