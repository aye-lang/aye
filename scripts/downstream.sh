#!/bin/sh
# Downstream check (P8.3): builds and tests the dweller browser
# (github.com/aye-lang/dweller) with this checkout's compiler. Run it after
# a merge that touches src/ or std/, once `cargo build --release` is done.
#
#     sh scripts/downstream.sh [libtest arguments]
#
# Fetches target/downstream/dweller (git init in place when it has no valid
# .git, e.g. when CI caches restored only parts of it) and force-checks out
# the rev in tests/downstream/DWELLER_REV, then runs inside it, with
# AYE=<this checkout>/target/release/aye (override with AYE):
#
#     $AYE check browser
#     $AYE test browser
#     cargo test --release --test browser -- [libtest arguments]
#
# CI passes filters to run the browser tests in three jobs.
# The output goes to target/downstream.log. Exit status 0 only when all
# three pass. Needs network. To move the pin, edit DWELLER_REV (docs/plans/dweller.md).
set -eu
cd "$(dirname "$0")/.."
root=$(pwd)
rev=$(tr -d ' \n' < tests/downstream/DWELLER_REV)
dir=$root/target/downstream/dweller
log=$root/target/downstream.log
AYE=${AYE:-$root/target/release/aye}
export AYE

if [ ! -x "$AYE" ]; then
    echo "downstream: $AYE not found; run cargo build --release first" >&2
    exit 1
fi

mkdir -p "$root/target/downstream"
: > "$log"

fetch() {
    if ! git --git-dir="$dir/.git" rev-parse --git-dir > /dev/null 2>&1; then
        rm -rf "$dir/.git"
        git init --quiet "$dir" || return 1
        git --git-dir="$dir/.git" remote add origin https://github.com/aye-lang/dweller || return 1
    fi
    git --git-dir="$dir/.git" fetch --quiet origin || return 1
    git --git-dir="$dir/.git" --work-tree="$dir" checkout --quiet --force --detach "$rev"
}

step() {
    echo "== $*" >> "$log"
    if (cd "$dir" && "$@") >> "$log" 2>&1; then
        echo "downstream: ok   $*"
    else
        echo "downstream: FAIL $* (see $log)" >&2
        tail -n 30 "$log" >&2
        exit 1
    fi
}

echo "== fetch aye-lang/dweller $rev" >> "$log"
if ! fetch >> "$log" 2>&1; then
    echo "downstream: FAIL clone or checkout of aye-lang/dweller $rev (see $log)" >&2
    tail -n 30 "$log" >&2
    exit 1
fi
echo "downstream: dweller $(git -C "$dir" rev-parse --short HEAD), compiler $AYE"

step "$AYE" check browser
step "$AYE" test browser
step cargo test --release --test browser -- "$@"
echo "downstream: all passed"
