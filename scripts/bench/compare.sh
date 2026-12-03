#!/bin/bash
# compare.sh <lang> <dir>: measure one rest_json service (tests/eval/rest_json)
# written in <lang> (aye, go, rust or zig). <dir> is a work directory as
# tests/eval/build.sh takes it; for aye it may also be the .aye file itself.
# Method and caveats: docs/aye-compare.md.
#
#   1. Fetch the third-party packages (cargo fetch, go mod download) so the
#      timed build does not download.
#   2. Time one clean, optimized build with tests/eval/build.sh ... fast,
#      every compiler cache empty (a fresh GOCACHE, CARGO_TARGET_DIR and
#      Zig cache; aye keeps none).
#   3. Start the server on a free port, POST 1,000 items, then
#      `wrk -t2 -c64 -d15s --latency` on GET /items/500 and on GET /items,
#      three times each (alternating), after a 2 s warm-up of each.
#   4. Read VmHWM of the server from /proc/<pid>/status, stop it.
#
# Progress goes to stderr; stdout gets one line of JSON:
#   lang, build (the optimized build line), rps_item and rps_list (median
#   requests per second of the three runs), runs_item and runs_list,
#   errors (socket errors plus non-2xx responses over all wrk runs),
#   peak_rss_kb, binary_bytes (stripped), build_s, packages (third-party
#   packages in the build, transitive).
# Needs wrk, curl, python3, strip and the toolchain of <lang> on PATH (aye:
# `aye` from PATH, as build.sh).
set -u
if [ $# -ne 2 ]; then
    echo "usage: compare.sh <aye|go|rust|zig> <dir>" >&2; exit 2
fi
LANG_=$1
case $LANG_ in aye|go|rust|zig) ;; *) echo "compare.sh: unknown language $LANG_" >&2; exit 2 ;; esac
for tool in wrk curl python3 strip; do
    command -v "$tool" >/dev/null || { echo "compare.sh: $tool not found" >&2; exit 2; }
done
BUILD=$(cd "$(dirname "$0")/../../tests/eval" && pwd)/build.sh
T=$(mktemp -d)
PID=
trap '[ -n "$PID" ] && kill "$PID" 2>/dev/null; rm -rf "$T"' EXIT
log() { echo "compare.sh: $*" >&2; }

if [ "$LANG_" = aye ] && [ -f "$2" ]; then
    mkdir "$T/src" && cp "$2" "$T/src/main.aye" || exit 2
    D=$T/src
else
    D=$(cd "$2" && pwd) || exit 2
fi

case $LANG_ in
aye)  BUILDLINE="aye build --mode fast main.aye" ;;
go)   BUILDLINE="go build (default flags)" ;;
rust) BUILDLINE="cargo build --release" ;;
zig)  BUILDLINE="zig build-exe -O ReleaseFast main.zig" ;;
esac
log "$LANG_: $BUILDLINE"

# 1. packages: fetch, then count what the build uses.
case $LANG_ in
aye)
    # [deps] lines of aye.toml with a url (path deps are local code).
    PACKAGES=0
    if [ -f "$D/aye.toml" ]; then
        PACKAGES=$(grep -cE '^[^#]*=[[:space:]]*\{[[:space:]]*url[[:space:]]*=' "$D/aye.toml")
    fi
    ;;
go)
    (cd "$D" && go mod download) >"$T/fetch.log" 2>&1 || { log "go mod download failed"; tail -n 20 "$T/fetch.log" >&2; exit 1; }
    # Modules of the build list other than the main one.
    PACKAGES=$(cd "$D" && go list -m all 2>/dev/null | tail -n +2 | wc -l)
    ;;
rust)
    (cd "$D" && cargo fetch) >"$T/fetch.log" 2>&1 || { log "cargo fetch failed"; tail -n 20 "$T/fetch.log" >&2; exit 1; }
    # Packages resolved for this host, minus the workspace's own.
    HOST=$(rustc -vV | sed -n 's/^host: //p')
    PACKAGES=$(cd "$D" && cargo metadata --format-version 1 --filter-platform "$HOST" 2>/dev/null | python3 -c '
import json, sys
m = json.load(sys.stdin)
print(len(m["resolve"]["nodes"]) - len(m["workspace_members"]))')
    ;;
zig)
    # Dependencies with a url in build.zig.zon (build-exe uses none).
    PACKAGES=0
    if [ -f "$D/build.zig.zon" ]; then
        PACKAGES=$(grep -cE '\.url[[:space:]]*=' "$D/build.zig.zon")
    fi
    ;;
esac

# 2. clean optimized build, timed.
export GOCACHE=$T/gocache ZIG_GLOBAL_CACHE_DIR=$T/zigcache ZIG_LOCAL_CACHE_DIR=$T/zigcache-local
mkdir "$T/run"
cd "$T/run" || exit 1
start=$(date +%s.%N)
bash "$BUILD" "$LANG_" "$D" "$T/prog" fast >"$T/build.log" 2>&1 || {
    log "build failed"; tail -n 20 "$T/build.log" >&2; exit 1
}
end=$(date +%s.%N)
BUILD_S=$(python3 -c "print(round($end - $start, 2))")
strip -o "$T/prog.stripped" "$T/prog" || { log "strip failed"; exit 1; }
BINARY_BYTES=$(stat -c %s "$T/prog.stripped")
log "built in ${BUILD_S}s, stripped binary $BINARY_BYTES bytes, $PACKAGES third-party packages"

# 3. start, load, measure.
PORT=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
"$T/prog" "$PORT" >"$T/stdout" 2>"$T/err" &
PID=$!
up=0
for _ in $(seq 1 50); do
    if ! kill -0 "$PID" 2>/dev/null; then break; fi
    if curl -s -o /dev/null "http://127.0.0.1:$PORT/"; then up=1; break; fi
    sleep 0.2
done
if [ "$up" -ne 1 ]; then
    log "no server on port $PORT"; head -n 5 "$T/err" >&2; exit 1
fi
python3 - "$PORT" <<'EOF' || { log "loading 1,000 items failed"; exit 1; }
import http.client, json, sys
c = http.client.HTTPConnection("127.0.0.1", int(sys.argv[1]), timeout=10)
for i in range(1, 1001):
    body = json.dumps({"name": "item %d" % i})
    c.request("POST", "/items", body, {"Content-Type": "application/json"})
    r = c.getresponse()
    got = r.read()
    if r.status != 201 or json.loads(got).get("id") != i:
        sys.exit("POST %d: status %d, %r" % (i, r.status, got[:100]))
    if r.getheader("Connection", "").lower() == "close":
        c.close()
        c = http.client.HTTPConnection("127.0.0.1", int(sys.argv[1]), timeout=10)
EOF
want='{"id": 500, "name": "item 500"}'
got=$(curl -s -m 5 "http://127.0.0.1:$PORT/items/500")
python3 -c 'import json, sys; sys.exit(0 if json.loads(sys.argv[1]) == json.loads(sys.argv[2]) else 1)' "$want" "$got" 2>/dev/null || {
    log "GET /items/500 gave $got"; exit 1
}
n=$(curl -s -m 5 "http://127.0.0.1:$PORT/items" | python3 -c 'import json, sys; print(len(json.load(sys.stdin)["items"]))' 2>/dev/null)
[ "$n" = 1000 ] || { log "GET /items has ${n:-no} items, want 1000"; exit 1; }
log "1,000 items loaded"

# wrk_run <path> <seconds> <name>: wrk's output in $T/wrk-<name>.txt;
# prints requests per second.
wrk_run() {
    wrk -t2 -c64 -d"$2"s --latency "http://127.0.0.1:$PORT$1" >"$T/wrk-$3.txt" 2>&1
    awk '/^Requests\/sec:/ { print $2 }' "$T/wrk-$3.txt"
}
wrk_run /items/500 2 warm >/dev/null
wrk_run /items 2 warm >/dev/null
RUNS_ITEM=()
RUNS_LIST=()
for i in 1 2 3; do
    r=$(wrk_run /items/500 15 item$i); RUNS_ITEM+=("${r:-0}")
    r=$(wrk_run /items 15 list$i); RUNS_LIST+=("${r:-0}")
    log "run $i: /items/500 ${RUNS_ITEM[-1]} req/s, /items ${RUNS_LIST[-1]} req/s"
done
# Socket errors (connect, read, write, timeout) and non-2xx of the six runs.
ERRORS=$(cat "$T"/wrk-item?.txt "$T"/wrk-list?.txt | awk '
/Socket errors/ { gsub(",", ""); s += $4 + $6 + $8 + $10 }
/Non-2xx/ { s += $NF }
END { print s + 0 }')

# 4. peak memory, stop.
if ! kill -0 "$PID" 2>/dev/null; then log "the server died"; head -n 5 "$T/err" >&2; exit 1; fi
PEAK_KB=$(awk '/^VmHWM:/ { print $2 }' "/proc/$PID/status")
kill "$PID" 2>/dev/null; wait "$PID" 2>/dev/null; PID=

python3 - "$LANG_" "$BUILDLINE" "$BUILD_S" "$BINARY_BYTES" "$PEAK_KB" "$PACKAGES" "$ERRORS" \
    "${RUNS_ITEM[*]}" "${RUNS_LIST[*]}" <<'EOF'
import json, statistics, sys
lang, build, build_s, size, peak, pk, errors, item, lst = sys.argv[1:]
item = [float(x) for x in item.split()]
lst = [float(x) for x in lst.split()]
print(json.dumps({
    "lang": lang, "build": build,
    "rps_item": statistics.median(item), "rps_list": statistics.median(lst),
    "runs_item": item, "runs_list": lst, "errors": int(errors),
    "peak_rss_kb": int(peak), "binary_bytes": int(size),
    "build_s": float(build_s), "packages": int(pk),
}))
EOF
