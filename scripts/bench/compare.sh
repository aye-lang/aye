#!/bin/bash
# compare.sh [rest_json|thumb] <lang> <dir>: measure one program of a task
# of tests/eval/ written in <lang> (aye, go, rust or zig). The task is
# rest_json when not given. <dir> is a work directory as
# tests/eval/build.sh takes it; for aye it may also be the .aye file itself
# (rest_json). Method and caveats: docs/aye-compare.md.
#
# rest_json, a service:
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
#
# thumb, a command `prog IN OUT 256` (decision 9 of docs/decisions.md,
# "The image package (P5)"); <lang> may also be `vips` with <dir> `-`:
# vipsthumbnail IN -s 256 -o OUT[Q=85], a tool with no build.
#   1. and 2. as above (Aye in fast mode, the others optimized; zig with
#      the task's zig.flags through EVAL_TASK, as check.sh builds it).
#   3. The inputs of tests/eval/thumb/make-inputs.sh, made once into a
#      temporary directory; the good ones (sizes.txt), each to 256.
#   4. Five timed passes over them, one program at a time: a small C
#      helper forks and execs each run and reads its wall time and peak
#      RSS (wait4's ru_maxrss), so the parent's memory does not count.
#   5. The outputs of the last pass: bytes, and the content check of
#      check.sh (size, then tests/eval/thumb/compare.sh within TOL_MEAN
#      and TOL_MAX). A failed input is marked, the line is still printed.
# stdout gets one line of JSON:
#   task, lang, build (the build line), mode (fast, optimized, or n/a for
#   the tool), wall_s (median over the five passes of the summed wall
#   time of the set), runs_wall_s (the five passes), inputs (per input:
#   wall_s median, peak_rss_kb over the passes, out_bytes, check "ok" or
#   what failed), peak_rss_jpeg_kb and peak_rss_png_kb (the maxima over
#   the .jpg and .png inputs), out_bytes_jpeg and out_bytes_png (summed),
#   passed and failed (inputs), binary_bytes (stripped), libs (shared
#   libraries from ldd beyond glibc's), build_s, packages, cores (nproc).
# Needs vips, vipsheader, python3, strip, ldd, cc and the toolchain.
set -u
if [ "${1:-}" = catalog_site ]; then
    shift
    exec python3 "$(dirname "$0")/../../tests/eval/catalog_site/measure.py" "$@"
fi
TASK=rest_json
case ${1:-} in rest_json|thumb|train) TASK=$1; shift ;; esac
if [ $# -ne 2 ]; then
    echo "usage: compare.sh [rest_json|thumb|train] <aye|go|rust|zig> <dir>   or   compare.sh thumb vips -   or   compare.sh train <numpy1|numpyN|pytorch1|pytorchN> -" >&2; exit 2
fi
LANG_=$1
if [ "$TASK" = train ]; then
    case $LANG_ in
        numpy1|numpyN|pytorch1|pytorchN)
            [ "$2" = - ] || { echo "a Python reference takes '-' for its source" >&2; exit 2; }
            exec python3 "$(dirname "$0")/../../tests/eval/train/measure.py" "$LANG_"
            ;;
    esac
fi
case $TASK:$LANG_ in *:aye|*:go|*:rust|*:zig|thumb:vips) ;; *) echo "compare.sh: unknown language $LANG_ for $TASK" >&2; exit 2 ;; esac
case $TASK in
    thumb) TOOLS="vips vipsheader python3 strip ldd cc" ;;
    train) TOOLS="python3 strip" ;;
    rest_json) TOOLS="wrk curl python3 strip" ;;
esac
[ "$LANG_" = vips ] && TOOLS="$TOOLS vipsthumbnail"
for tool in $TOOLS; do
    command -v "$tool" >/dev/null || { echo "compare.sh: $tool not found" >&2; exit 2; }
done
BUILD=$(cd "$(dirname "$0")/../../tests/eval" && pwd)/build.sh
TASK_DIR=$(cd "$(dirname "$0")/../../tests/eval/$TASK" && pwd)
T=$(mktemp -d)
PID=
trap '[ -n "$PID" ] && kill "$PID" 2>/dev/null; rm -rf "$T"' EXIT
log() { echo "compare.sh: $*" >&2; }

clock_seconds() {
    if [ "$TASK" = train ]; then python3 -c 'import time; print(time.monotonic())'
    else date +%s.%N
    fi
}

if [ "$LANG_" = vips ]; then
    D=-
elif [ "$LANG_" = aye ] && [ -f "$2" ]; then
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
vips) BUILDLINE="vipsthumbnail IN -s 256 -o OUT[Q=85] (a tool, no build)" ;;
esac
case $LANG_ in aye) MODE=fast ;; vips) MODE="n/a (a tool)" ;; *) MODE=optimized ;; esac
if [ "$TASK" != rest_json ]; then
    # build.sh adds the task's zig.flags (the C libraries) for zig.
    export EVAL_TASK=$TASK_DIR
    if [ "$LANG_" = zig ] && [ -f "$TASK_DIR/zig.flags" ]; then
        BUILDLINE="$BUILDLINE $(cat "$TASK_DIR/zig.flags")"
    fi
fi
log "$LANG_: $BUILDLINE"

# 1. packages: fetch, then count what the build uses.
case $LANG_ in
vips)
    PACKAGES=0
    ;;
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
    if [ "$TASK" = train ]; then
        (cd "$D" && GOCACHE="$T/metadata-cache" go list -deps -f '{{with .Module}}{{if not .Main}}{{.Path}}{{end}}{{end}}' .) >"$T/modules" || exit 1
        PACKAGES=$(sed '/^$/d' "$T/modules" | sort -u | wc -l)
    else
        PACKAGES=$(cd "$D" && go list -m all 2>/dev/null | tail -n +2 | wc -l)
    fi
    ;;
rust)
    HOST=$(rustc -vV | sed -n 's/^host: //p')
    FETCH_ARGS=()
    if [ "$TASK" = train ]; then FETCH_ARGS=(--target "$HOST"); fi
    (cd "$D" && cargo fetch "${FETCH_ARGS[@]}") >"$T/fetch.log" 2>&1 || { log "cargo fetch failed"; tail -n 20 "$T/fetch.log" >&2; exit 1; }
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
if [ "$LANG_" = vips ]; then
    cp "$(command -v vipsthumbnail)" "$T/prog" || exit 1
    BUILD_S=0
else
start=$(clock_seconds)
bash "$BUILD" "$LANG_" "$D" "$T/prog" fast >"$T/build.log" 2>&1 || {
    log "build failed"; tail -n 20 "$T/build.log" >&2; exit 1
}
end=$(clock_seconds)
BUILD_S=$(python3 -c "print(round($end - $start, 2))")
fi
if [ "$TASK:$LANG_" = train:aye ]; then
    PACKAGES=$(python3 - "$D/aye.lock" <<'PYTHON'
from pathlib import Path
import sys
import tomllib

lock = Path(sys.argv[1])
entries = tomllib.loads(lock.read_text())["deps"] if lock.exists() else {}
print(len({entry["sha256"] for entry in entries.values()}))
PYTHON
    ) || exit 1
fi
strip -o "$T/prog.stripped" "$T/prog" || { log "strip failed"; exit 1; }
BINARY_BYTES=$(wc -c < "$T/prog.stripped")
log "built in ${BUILD_S}s, stripped binary $BINARY_BYTES bytes, $PACKAGES third-party packages"

if [ "$TASK" = train ]; then
    python3 "$TASK_DIR/measure.py" "$LANG_" "$T/prog" "$BUILDLINE" "$BUILD_S" "$BINARY_BYTES" "$PACKAGES"
    exit $?
fi

if [ "$TASK" = thumb ]; then
    # Shared libraries beyond glibc's (libc, libm, libpthread, libdl, librt,
    # libutil, libresolv, the loader and the vDSO); none for a static one.
    LIBS=$(ldd "$T/prog" 2>/dev/null | awk '$1 ~ /^lib/ { print $1 }' |
        grep -vE '^lib(c|m|pthread|dl|rt|util|resolv)\.so' | sort -u | tr '\n' ' ')
    # 3. inputs, once.
    sh "$TASK_DIR/make-inputs.sh" "$T/in" >"$T/inputs.log" 2>&1 || {
        log "make-inputs.sh failed"; tail -n 20 "$T/inputs.log" >&2; exit 1
    }
    # The run helper: fork, exec, wait4; prints `<exit> <wall s> <maxrss kB>`.
    cat >"$T/runone.c" <<'EOF'
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
static pid_t child;
static void on_alarm(int sig) { (void)sig; kill(child, SIGKILL); }
/* runone <seconds> <stderr file> <prog> <args...> */
int main(int argc, char **argv) {
    if (argc < 4) return 2;
    struct timespec a, b;
    clock_gettime(CLOCK_MONOTONIC, &a);
    child = fork();
    if (child < 0) return 2;
    if (child == 0) {
        int err = open(argv[2], O_WRONLY | O_CREAT | O_TRUNC, 0644);
        int null = open("/dev/null", O_RDWR);
        if (err < 0 || null < 0) _exit(126);
        dup2(null, 0); dup2(null, 1); dup2(err, 2);
        execv(argv[3], argv + 3);
        _exit(127);
    }
    signal(SIGALRM, on_alarm);
    alarm((unsigned)atoi(argv[1]));
    int st; struct rusage ru;
    while (wait4(child, &st, 0, &ru) < 0)
        if (errno != EINTR) return 2;
    clock_gettime(CLOCK_MONOTONIC, &b);
    int code = WIFEXITED(st) ? WEXITSTATUS(st) : 128 + WTERMSIG(st);
    printf("%d %.6f %ld\n", code, (b.tv_sec - a.tv_sec) + (b.tv_nsec - a.tv_nsec) / 1e9, ru.ru_maxrss);
    return 0;
}
EOF
    cc -O2 -o "$T/runone" "$T/runone.c" || { log "cannot build the run helper"; exit 1; }
    # 4. and 5.
    python3 - "$T" "$TASK_DIR" "$LANG_" "$BUILDLINE" "$MODE" "$BUILD_S" "$BINARY_BYTES" \
        "$PACKAGES" "$LIBS" "$(nproc)" <<'EOF'
import json, os, re, statistics, subprocess, sys
T, task_dir, lang, build, mode, build_s, size, pk, libs, cores = sys.argv[1:]
prog = os.path.join(T, "prog")
with open(os.path.join(task_dir, "check.sh")) as f:
    tol = dict(re.findall(r"^(TOL_MEAN|TOL_MAX)=(\S+)$", f.read(), re.M))
tol_mean, tol_max = float(tol["TOL_MEAN"]), float(tol["TOL_MAX"])
with open(os.path.join(T, "in", "ref", "sizes.txt")) as f:
    cases = [l.split() for l in f if l.split()[1:2] == ["256"]]
names = [c[0] for c in cases]
out_dir = os.path.join(T, "out")
os.makedirs(out_dir)

def out_of(name):
    return os.path.join(out_dir, name.rsplit(".", 1)[0]
                        + (".png" if name.endswith(".png") else ".jpg"))

def run(name):
    inp, out = os.path.join(T, "in", name), out_of(name)
    if os.path.exists(out):
        os.remove(out)
    if lang == "vips":
        argv = [prog, inp, "-s", "256", "-o", out if out.endswith(".png") else out + "[Q=85]"]
    else:
        argv = [prog, inp, out, "256"]
    r = subprocess.run([os.path.join(T, "runone"), "60", os.path.join(T, "err")] + argv,
                       capture_output=True, text=True)
    code, wall, rss = r.stdout.split()
    return int(code), float(wall), int(rss)

walls = {n: [] for n in names}
rss = {n: 0 for n in names}
codes = {n: 0 for n in names}
passes = []
for p in range(5):
    total = 0.0
    for n in names:
        code, wall, kb = run(n)
        walls[n].append(wall)
        rss[n] = max(rss[n], kb)
        codes[n] = codes[n] or code
        total += wall
    passes.append(round(total, 4))
    print(f"compare.sh: pass {p + 1}: {total:.3f} s", file=sys.stderr)

def vh(field, path):
    return subprocess.run(["vipsheader", "-f", field, path], capture_output=True,
                          text=True, check=True).stdout.strip()

def check(case):
    """The content check of check.sh on the last pass's output."""
    name, _, w, h, in_bands = case
    out = out_of(name)
    if codes[name]:
        return f"exit {codes[name]}"
    if not os.path.exists(out):
        return "no OUT"
    try:
        gw, gh, gb = int(vh("width", out)), int(vh("height", out)), int(vh("bands", out))
    except subprocess.CalledProcessError:
        return "OUT is not an image vips reads"
    if (gw, gh) != (int(w), int(h)):
        return f"size {gw}x{gh} (want {w}x{h})"
    cmp_out = out
    if gb in (2, 4) and int(in_bands) != 4:
        # An added alpha band (check.sh wants it all 255) is left out.
        cmp_out = os.path.join(T, "flat.v")
        subprocess.run(["vips", "extract_band", out, cmp_out, "0", "--n", str(gb - 1)],
                       check=True, capture_output=True)
    r = subprocess.run(["sh", os.path.join(task_dir, "compare.sh"), cmp_out,
                        os.path.join(T, "in", "ref", f"{name}-256.png")],
                       capture_output=True, text=True)
    if r.returncode != 0:
        return "content not comparable: " + (r.stderr.strip().splitlines() or ["?"])[0]
    mean, mx = (float(x) for x in r.stdout.split())
    if mean <= tol_mean and mx <= tol_max:
        return "ok"
    return f"content mean {mean} max {mx} (want at most {tol_mean} and {tol_max})"

inputs = {}
for case in cases:
    n = case[0]
    out = out_of(n)
    inputs[n] = {
        "wall_s": round(statistics.median(walls[n]), 4),
        "peak_rss_kb": rss[n],
        "out_bytes": os.path.getsize(out) if os.path.exists(out) else 0,
        "check": check(case),
    }
    print(f"compare.sh: {n}: {inputs[n]}", file=sys.stderr)
jpeg = [n for n in names if not n.endswith(".png")]
png = [n for n in names if n.endswith(".png")]
failed = [n for n in names if inputs[n]["check"] != "ok"]
print(json.dumps({
    "task": "thumb", "lang": lang, "build": build, "mode": mode,
    "wall_s": round(statistics.median(passes), 4), "runs_wall_s": passes,
    "inputs": inputs,
    "peak_rss_jpeg_kb": max(rss[n] for n in jpeg),
    "peak_rss_png_kb": max(rss[n] for n in png),
    "out_bytes_jpeg": sum(inputs[n]["out_bytes"] for n in jpeg),
    "out_bytes_png": sum(inputs[n]["out_bytes"] for n in png),
    "passed": len(names) - len(failed), "failed": failed,
    "binary_bytes": int(size), "libs": libs.split(),
    "build_s": float(build_s), "packages": int(pk), "cores": int(cores),
}))
EOF
    exit $?
fi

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
