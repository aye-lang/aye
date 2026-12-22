#!/bin/sh
# Runs one part of the test suite in a CI job (.github/workflows/ci.yml).
#
#     sh scripts/ci/test.sh golden 2/6    one shard of the goldens
#     sh scripts/ci/test.sh framework     one test target
#     sh scripts/ci/test.sh rest          everything but the test targets
#                                         in OWN_JOB, which have their own jobs
set -eu
case $1 in
golden)
    AYE_GOLDEN_SHARD=$2 exec cargo test --release --test golden
    ;;
rest)
    targets=$(cargo metadata --no-deps --format-version 1 |
        jq -r '.packages[].targets[] | select(.kind == ["test"]) | .name')
    set -- --lib --bins
    for t in $targets; do
        case " $OWN_JOB " in *" $t "*) ;; *) set -- "$@" --test "$t" ;; esac
    done
    cargo test --release "$@"
    cargo test --release --doc
    ;;
*)
    exec cargo test --release --test "$1"
    ;;
esac
