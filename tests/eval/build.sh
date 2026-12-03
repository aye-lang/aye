#!/bin/bash
# build.sh <lang> <dir> <out>: builds the program in work directory <dir>
# into the one executable <out>, with the toolchain of <lang> from PATH.
#   aye   aye build <dir>/main.aye
#   go    go build, in <dir> (a module: go.mod)
#   rust  cargo build --release, in <dir> (Cargo.toml; the binary of the
#         package, or the only one in target/release)
#   zig   zig build-exe -O ReleaseSafe <dir>/main.zig
# The build's output goes to stdout and stderr; the exit status is the
# build's.
set -u
if [ $# -ne 3 ]; then
    echo "usage: build.sh <aye|go|rust|zig> <dir> <out>" >&2; exit 2
fi
lang=$1
D=$(cd "$2" && pwd) || exit 2
out=$3
case $out in /*) ;; *) out=$PWD/$out ;; esac
case $lang in
aye)
    aye build "$D/main.aye" -o "$out"
    ;;
go)
    (cd "$D" && go build -o "$out" .)
    ;;
rust)
    (cd "$D" && cargo build --release) || exit 1
    name=$(cd "$D" && cargo metadata --no-deps --format-version 1 2>/dev/null | python3 -c '
import json, sys
bins = [t["name"] for p in json.load(sys.stdin)["packages"]
        for t in p["targets"] if "bin" in t["kind"]]
print(bins[0] if len(bins) == 1 else "")')
    if [ -z "$name" ]; then
        echo "build.sh: Cargo.toml must have exactly one binary" >&2; exit 1
    fi
    dir=$(cd "$D" && cargo metadata --no-deps --format-version 1 | python3 -c '
import json, sys; print(json.load(sys.stdin)["target_directory"])')
    cp "$dir/release/$name" "$out"
    ;;
zig)
    zig build-exe -O ReleaseSafe "$D/main.zig" -femit-bin="$out"
    ;;
*)
    echo "build.sh: unknown language $lang (aye, go, rust, zig)" >&2; exit 2
    ;;
esac
