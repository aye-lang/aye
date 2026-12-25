#!/bin/sh
# Builds and runs the four kit examples of an installed or unpacked release
# (smoke.sh runs it on the tarball, install.yml on the published release):
#
#     sh scripts/release/kit-smoke.sh <installed prefix>
#
# Needs python3, libclang, the SQLite headers and libjpeg-turbo.
set -eu

[ "$#" -eq 1 ] || { echo "usage: $0 <installed prefix>" >&2; exit 2; }
prefix=$(cd "$1" && pwd)
repo=$(cd "$(dirname "$0")/../.." && pwd)
aye=$prefix/bin/aye
lib=$prefix/lib/aye
examples=$lib/kit/examples
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"

"$aye" build "$examples/sqlite-value" -o sqlite-value
python3 "$repo/scripts/bench/sqlite_value.py" --http-smoke "$tmp/sqlite-value"
"$aye" build "$lib/framework/examples/hello" -o hello
python3 - <<'PY'
import select
import subprocess
import urllib.request

server = subprocess.Popen(["./hello", "--port", "0"], stdout=subprocess.PIPE, text=True)
try:
    if not select.select([server.stdout], [], [], 15)[0]:
        raise SystemExit("framework hello timed out before serving")
    address = server.stdout.readline().strip()
    if not address.startswith("listening on 127.0.0.1:"):
        raise SystemExit(f"unexpected framework listener: {address}")
    port = int(address.rsplit(":", 1)[1])
    with urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=5) as response:
        if b"<h1>Hello from Aye</h1>" not in response.read():
            raise SystemExit("framework hello returned the wrong page")
finally:
    server.kill()
    server.wait()
PY

"$aye" run "$examples/thumb" -- "$lib/kit/image/testdata/png_c0_d1_i_7x5.png" thumb.png 3
python3 - <<'PY'
import struct
from pathlib import Path

header = Path("thumb.png").read_bytes()[:24]
if header[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", header[16:24]) != (3, 2):
    raise SystemExit("thumb did not encode a 3 x 2 PNG")
PY

awk 'BEGIN {
    print "1600 32 10" > "train.txt"
    print "100 32 10" > "test.txt"
    for (row = 0; row < 1700; row++) {
        label = row % 10
        file = row < 1600 ? "train.txt" : "test.txt"
        if (row < 1600) printf "%d ", label > file
        for (col = 0; col < 32; col++)
            printf "%d%s", (col == label), (col < 31 ? " " : "\n") > file
    }
}'
"$aye" run --mode fast "$examples/train" -- train.txt test.txt predictions.txt
awk '$0 == (NR - 1) % 10 { correct++ }
     END { if (NR != 100 || correct < 90) exit 1 }' predictions.txt || {
    echo "train did not predict at least 90 of the 100 smoke labels" >&2
    exit 1
}
echo "installed kit: SQLite, website, image and CPU training passed"
