#!/bin/sh
# compare.sh <out> <ref>: prints `<mean> <max>`, the mean and the largest
# absolute difference of the two images (decision 8 of docs/decisions.md,
# "The image package (P5)"), after both are brought to sRGB (a gray image
# becomes three equal bands), premultiplied by their alpha if they have
# one, and shrunk by 8 with a linear kernel, so the filter of the
# program under test does not count, only what it shows. Exit 1 if vips
# cannot read either image or their bands differ.
set -u
if [ $# -ne 2 ]; then
    echo "usage: compare.sh <out> <ref>" >&2
    exit 2
fi
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT

# norm <in> <out.v>
norm() {
    vips colourspace "$1" "$W/s.v" srgb || return 1
    b=$(vipsheader -f bands "$W/s.v") || return 1
    if [ "$b" -eq 4 ]; then
        vips premultiply "$W/s.v" "$W/p.v" || return 1
    else
        vips cast "$W/s.v" "$W/p.v" float || return 1
    fi
    vips resize "$W/p.v" "$2" 0.125 --kernel linear || return 1
}

norm "$1" "$W/a.v" || exit 1
norm "$2" "$W/b.v" || exit 1
if [ "$(vipsheader -f bands "$W/a.v")" -ne "$(vipsheader -f bands "$W/b.v")" ]; then
    echo "compare.sh: the bands differ" >&2
    exit 1
fi
vips subtract "$W/a.v" "$W/b.v" "$W/d.v" || exit 1
vips abs "$W/d.v" "$W/e.v" || exit 1
mean=$(vips avg "$W/e.v") || exit 1
max=$(vips max "$W/e.v") || exit 1
printf '%.2f %.1f\n' "$mean" "$max"
