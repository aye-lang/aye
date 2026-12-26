#!/bin/sh
# Compile the programs of the showcase page (public/showcase/) to the .wasm
# files that it loads. The files are committed, so that a deploy needs no
# clang for wasm32: run this after a change to site/demos, then check.mjs.
# Needs a built compiler: `cargo build --release` (or AYE=<path>).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
aye=${AYE:-$here/../../target/release/aye}
out=$here/../public/showcase
build() { # name, mode, output, more flags
    dir=$1 mode=$2 file=$3
    shift 3
    (cd "$here/$dir" && "$aye" build --target wasm32-freestanding --mode "$mode" "$@" -o "$out/$file" main.aye)
    chmod 644 "$out/$file"
}
pids=
build tunnel fast tunnel.wasm --cflags -msimd128 & pids="$pids $!"
build digits fast digits.wasm --cflags -msimd128 & pids="$pids $!"
build photo fast photo.wasm & pids="$pids $!"
build stale debug stale-debug.wasm & pids="$pids $!"
build stale fast stale-fast.wasm & pids="$pids $!"
for pid in $pids; do wait "$pid"; done
ls -l "$out"/*.wasm
