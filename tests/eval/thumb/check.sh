#!/bin/sh
# check.sh <dir> [lang]: judges a `thumb` program (decisions 7 and 8 of
# docs/decisions.md, "The image package (P5)"). Builds <dir> with
# ../build.sh (lang aye, go, rust or zig; default aye), makes the inputs
# and references with make-inputs.sh in a temporary directory, and runs
# `prog IN OUT MAXSIDE` on each:
#   good inputs, to 256 (small.png also to 512): exit 0; the width and
#     height of decision 7 exactly; the bands (alpha kept for shot.png; a
#     gray input may give gray or RGB; an added alpha band must be all
#     255); the content against the lanczos3 reference: mean absolute
#     difference at most 3.0 and largest at most 16 (compare.sh).
#   bad inputs (cut.jpg, junk.png, none.jpg missing, bad.webp): exit 1,
#     something on stderr, no OUT, no exit by a signal.
# Each failure prints one line `FAIL <input> <maxside>: <measure> ...`.
#
# `check.sh - vips` runs `vipsthumbnail IN -s MAXSIDE -o OUT[Q=85]`
# instead, to show that the tolerance accepts the incumbent. Only the
# good inputs are judged in that mode: libvips decodes a truncated JPEG
# (cut.jpg) with a warning and exits 0, so it cannot pass the bad-input
# rule. For each bad input it prints, without judging, what vipsthumbnail
# did (`info ...`).
# Exit 0 when every judged case passes.
set -u
if [ $# -lt 1 ] || [ $# -gt 2 ]; then
    echo "usage: check.sh <dir> [aye|go|rust|zig]   or   check.sh - vips" >&2
    exit 2
fi
LANG_=${2:-aye}
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
TOL_MEAN=3.0
TOL_MAX=16
# The time limit of each run: coreutils' timeout, or gtimeout (Homebrew's
# coreutils on macOS, unless linked under the plain name).
if command -v timeout >/dev/null 2>&1; then
    TIMEOUT=timeout
elif command -v gtimeout >/dev/null 2>&1; then
    TIMEOUT=gtimeout
else
    echo "FAIL setup: neither timeout nor gtimeout found (install coreutils)"
    exit 1
fi

if [ "$LANG_" != vips ]; then
    D=$(cd "$1" && pwd) || exit 2
    # EVAL_TASK: build.sh adds zig.flags (the C libraries) for zig.
    EVAL_TASK=$HERE bash "$HERE/../build.sh" "$LANG_" "$D" "$T/prog" >"$T/build.log" 2>&1 || {
        echo "FAIL build"
        tail -n 20 "$T/build.log"
        exit 1
    }
fi
sh "$HERE/make-inputs.sh" "$T/in" >"$T/inputs.log" 2>&1 || {
    echo "FAIL make-inputs.sh"
    tail -n 20 "$T/inputs.log"
    exit 1
}

# thumb <in> <out> <max>: runs the program, 60 s at most; sets rc.
thumb() {
    rm -f "$2"
    if [ "$LANG_" = vips ]; then
        case $2 in
        *.jpg | *.jpeg) o="$2[Q=85]" ;;
        *) o=$2 ;;
        esac
        "$TIMEOUT" 60 vipsthumbnail "$1" -s "$3" -o "$o" </dev/null >"$T/stdout" 2>"$T/err"
    else
        "$TIMEOUT" 60 "$T/prog" "$1" "$2" "$3" </dev/null >"$T/stdout" 2>"$T/err"
    fi
    rc=$?
}

fail=0
bad() {
    echo "FAIL $*"
    fail=1
}

# good <name> <max> <width> <height> <input bands>
good() {
    case $1 in
    *.png) out=$T/out-$2.png ;;
    *) out=$T/out-$2.jpg ;;
    esac
    thumb "$T/in/$1" "$out" "$2"
    if [ "$rc" -ne 0 ]; then
        bad "$1 $2: exit $rc (want 0): $(grep -m 1 . "$T/err")"
        return
    fi
    if [ ! -f "$out" ]; then
        bad "$1 $2: no OUT"
        return
    fi
    if ! gw=$(vipsheader -f width "$out" 2>/dev/null); then
        bad "$1 $2: OUT is not an image vips reads"
        return
    fi
    gh=$(vipsheader -f height "$out")
    if [ "$gw" -ne "$3" ] || [ "$gh" -ne "$4" ]; then
        bad "$1 $2: size ${gw}x$gh (want ${3}x$4)"
        return
    fi
    gb=$(vipsheader -f bands "$out")
    case "$5:$gb" in
    4:4 | 3:3 | 1:1 | 1:3) ;;
    3:4 | 1:2 | 1:4)
        vips extract_band "$out" "$T/alpha.v" $((gb - 1))
        # vips prints a double: 255.000000.
        amin=$(vips min "$T/alpha.v")
        if [ "${amin%%.*}" != 255 ]; then
            bad "$1 $2: bands $gb, alpha added to an opaque input"
            return
        fi
        ;;
    *)
        bad "$1 $2: bands $gb (want $5$([ "$5" -eq 4 ] && echo ', alpha kept'))"
        return
        ;;
    esac
    if [ "$gb" -eq 2 ] || [ "$gb" -eq 4 ] && [ "$5" -ne 4 ]; then
        # An opaque alpha band, checked above, is left out.
        vips extract_band "$out" "$T/flat.v" 0 --n $((gb - 1))
        cmp_out=$T/flat.v
    else
        cmp_out=$out
    fi
    if ! m=$(sh "$HERE/compare.sh" "$cmp_out" "$T/in/ref/$1-$2.png" 2>"$T/cmp.err"); then
        bad "$1 $2: content not comparable: $(head -n 1 "$T/cmp.err")"
        return
    fi
    mean=${m% *}
    max=${m#* }
    if awk -v a="$mean" -v b="$max" -v ta="$TOL_MEAN" -v tb="$TOL_MAX" \
        'BEGIN { exit !(a <= ta && b <= tb) }'; then
        echo "ok $1 $2: ${gw}x$gh, $gb bands, mean $mean max $max"
    else
        bad "$1 $2: content mean $mean max $max (want at most $TOL_MEAN and $TOL_MAX)"
    fi
}

# broken <name> <out extension>
broken() {
    out=$T/out-bad.$2
    thumb "$T/in/$1" "$out" 256
    lines=$(wc -l <"$T/err")
    [ -s "$T/err" ] && [ "$lines" -eq 0 ] && lines=1
    written=no
    [ -e "$out" ] && written=yes
    if [ "$LANG_" = vips ]; then
        echo "info $1: exit $rc, $lines lines on stderr, OUT written: $written; $(grep -m 1 . "$T/err")"
        return
    fi
    if [ "$rc" -ge 124 ]; then
        bad "$1: exit $rc (a signal or the time limit; want 1)"
    elif [ "$rc" -ne 1 ]; then
        bad "$1: exit $rc (want 1)"
    elif [ "$lines" -eq 0 ]; then
        bad "$1: nothing on stderr"
    elif [ "$written" = yes ]; then
        bad "$1: OUT written on an error"
    else
        echo "ok $1: exit 1, $(grep -m 1 . "$T/err")"
    fi
}

while read -r name max w h bands; do
    good "$name" "$max" "$w" "$h" "$bands"
done <"$T/in/ref/sizes.txt"
broken cut.jpg jpg
broken junk.png png
broken none.jpg jpg
broken bad.webp png
exit $fail
