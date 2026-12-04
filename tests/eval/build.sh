#!/bin/bash
# build.sh <lang> <dir> <out> [fast]: builds the program in work
# directory <dir> into the one executable <out>, with the toolchain of
# <lang> from PATH.
#   aye   aye build <dir>/main.aye          (fast: --mode fast)
#   go    go build, in <dir> (a module: go.mod; fast: the same)
#   rust  cargo build --release, in <dir> (Cargo.toml; the package's one
#         binary; fast: the same)
#   zig   zig build-exe -O ReleaseSafe <dir>/main.zig  (fast: ReleaseFast),
#         then the task's extra flags: the words of $EVAL_TASK/zig.flags
#         when EVAL_TASK (a tests/eval/<task> directory) is set and has one
#         (thumb's links the C libraries: -lc -lturbojpeg -lpng16 -lz)
# cargo builds into a temporary target directory (CARGO_TARGET_DIR, removed
# after), so <dir> is left as it was. The build's output goes to stdout
# and stderr; the exit status is the build's.
set -u
if [ $# -ne 3 ] && { [ $# -ne 4 ] || [ "$4" != fast ]; }; then
    echo "usage: build.sh <aye|go|rust|zig> <dir> <out> [fast]" >&2; exit 2
fi
fast=${4:-}
lang=$1
D=$(cd "$2" && pwd) || exit 2
out=$3
case $out in /*) ;; *) out=$PWD/$out ;; esac
case $lang in
aye)
    if [ -n "$fast" ]; then
        aye build --mode fast "$D/main.aye" -o "$out"
    else
        aye build "$D/main.aye" -o "$out"
    fi
    ;;
go)
    (cd "$D" && go build -o "$out" .)
    ;;
rust)
    CARGO_TARGET_DIR=$(mktemp -d) || exit 1
    export CARGO_TARGET_DIR
    trap 'rm -rf "$CARGO_TARGET_DIR"' EXIT
    (cd "$D" && cargo build --release) || exit 1
    name=$(cd "$D" && cargo metadata --no-deps --format-version 1 2>/dev/null | python3 -c '
import json, sys
bins = [t["name"] for p in json.load(sys.stdin)["packages"]
        for t in p["targets"] if "bin" in t["kind"]]
print(bins[0] if len(bins) == 1 else "")')
    if [ -z "$name" ]; then
        echo "build.sh: Cargo.toml must have exactly one binary" >&2; exit 1
    fi
    cp "$CARGO_TARGET_DIR/release/$name" "$out"
    ;;
zig)
    if [ -n "$fast" ]; then opt=ReleaseFast; else opt=ReleaseSafe; fi
    flags=
    if [ -n "${EVAL_TASK:-}" ] && [ -f "$EVAL_TASK/zig.flags" ]; then
        flags=$(cat "$EVAL_TASK/zig.flags") || exit 1
    fi
    # $flags unquoted: one word per flag.
    zig build-exe -O "$opt" "$D/main.zig" $flags -femit-bin="$out"
    ;;
*)
    echo "build.sh: unknown language $lang (aye, go, rust, zig)" >&2; exit 2
    ;;
esac
