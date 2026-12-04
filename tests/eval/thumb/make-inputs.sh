#!/bin/sh
# make-inputs.sh <dir>: writes the inputs of the `thumb` task and their
# references into <dir> (decision 8 of docs/decisions.md, "The image
# package (P5)"), with the `vips` command line only, so the repository
# carries no photographs and one libvips makes both.
#
# Good inputs: noise fields (perlin: smooth gradients, worley: hard cell
# edges, gaussnoise: grain) joined into RGB and saved by libjpeg/libspng:
#   photo.jpg     4000x3000 baseline 4:2:0 Q88
#   prog.jpg      the same picture, progressive Q85
#   portrait.jpg  3000x4000 4:4:4 Q92 (other seeds)
#   gray.jpg      1600x1200 one component
#   odd.jpg       1001x777 with restart markers (sides not multiples of 8)
#   turned.jpg    1600x1200 stored, EXIF orientation 6: shown 1200x1600
#   wide.jpg      1000x501 baseline 4:2:0: to 256 it is 256x128, but a
#                 decode at 1/2 is 500x251, whose fit is 256x129
#   shot.png      2560x1600 RGBA (alpha from a worley field)
#   small.png     120x90 RGB (enlarged)
#   gray.png      640x480 gray
# Bad inputs: cut.jpg (photo.jpg cut in half), junk.png (a PNG signature,
# then bytes of photo.jpg's scan), bad.webp (out of scope); none.jpg is
# never written (a missing file).
#
# References: ref/<name>-<maxside>.png, the input shown upright (EXIF)
# and resized by `vips resize --kernel lanczos3` to the exact size of
# decision 7, premultiplied when it has alpha. The size of each is in
# ref/sizes.txt: `<name> <maxside> <width> <height> <bands of the input>`.
# Every step has fixed seeds and no metadata is kept: two runs give the
# same bytes.
set -eu
if [ $# -ne 1 ]; then
    echo "usage: make-inputs.sh <dir>" >&2
    exit 2
fi
D=$1
mkdir -p "$D/ref"
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT

# field <out.v> <width> <height> <seed>: one uchar band of smooth
# gradients (perlin) or cells (worley), by the seed's parity.
field() {
    if [ $(($4 % 2)) -eq 0 ]; then
        vips perlin "$1" "$2" "$3" --cell-size 512 --uchar --seed "$4"
    else
        vips worley "$W/w.v" "$2" "$3" --cell-size 384 --seed "$4"
        vips linear "$W/w.v" "$1" 0.8 0 --uchar
    fi
}

# picture <out.v> <width> <height> <seed> <bands 1|3>: the fields joined,
# plus grain, as uchar.
picture() {
    field "$W/a.v" "$2" "$3" "$4"
    if [ "$5" -eq 3 ]; then
        field "$W/b.v" "$2" "$3" $(($4 + 1))
        field "$W/c.v" "$2" "$3" $(($4 + 2))
        vips bandjoin "$W/a.v $W/b.v $W/c.v" "$W/rgb.v"
    else
        cp "$W/a.v" "$W/rgb.v"
    fi
    vips gaussnoise "$W/n.v" "$2" "$3" --mean 0 --sigma 6 --seed $(($4 + 3))
    vips add "$W/rgb.v" "$W/n.v" "$W/sum.v"
    vips cast "$W/sum.v" "$1" uchar
    if [ "$5" -eq 3 ]; then
        vips copy "$1" "$W/srgb.v" --interpretation srgb
    else
        vips copy "$1" "$W/srgb.v" --interpretation b-w
    fi
    mv "$W/srgb.v" "$1"
}

picture "$W/photo.v" 4000 3000 10 3
vips jpegsave "$W/photo.v" "$D/photo.jpg" --Q 88 --subsample-mode on --keep none
vips jpegsave "$W/photo.v" "$D/prog.jpg" --Q 85 --interlace --keep none
picture "$W/portrait.v" 3000 4000 20 3
vips jpegsave "$W/portrait.v" "$D/portrait.jpg" --Q 92 --subsample-mode off --keep none
picture "$W/gray.v" 1600 1200 30 1
vips jpegsave "$W/gray.v" "$D/gray.jpg" --Q 88 --keep none
picture "$W/odd.v" 1001 777 40 3
vips jpegsave "$W/odd.v" "$D/odd.jpg" --Q 88 --restart-interval 4 --keep none
picture "$W/turned.v" 1600 1200 50 3
vips jpegsave "$W/turned.v" "$W/turned.jpg" --Q 88 --keep none
# APP1 right after SOI: Exif, a big-endian TIFF header and one IFD entry,
# Orientation (0x0112) SHORT 6.
{
    head -c 2 "$W/turned.jpg"
    printf '\377\341\000\042Exif\000\000MM\000\052\000\000\000\010'
    printf '\000\001\001\022\000\003\000\000\000\001\000\006\000\000\000\000\000\000'
    tail -c +3 "$W/turned.jpg"
} >"$D/turned.jpg"
picture "$W/wide.v" 1000 501 90 3
vips jpegsave "$W/wide.v" "$D/wide.jpg" --Q 88 --subsample-mode on --keep none
picture "$W/shot.v" 2560 1600 60 3
vips worley "$W/w.v" 2560 1600 --cell-size 256 --seed 64
vips linear "$W/w.v" "$W/alpha.v" 1.2 0 --uchar
vips bandjoin "$W/shot.v $W/alpha.v" "$W/shota.v"
vips pngsave "$W/shota.v" "$D/shot.png" --keep none
picture "$W/small.v" 120 90 70 3
vips pngsave "$W/small.v" "$D/small.png" --keep none
picture "$W/grayp.v" 640 480 80 1
vips pngsave "$W/grayp.v" "$D/gray.png" --keep none

size=$(wc -c <"$D/photo.jpg")
head -c $((size / 2)) "$D/photo.jpg" >"$D/cut.jpg"
{
    printf '\211PNG\r\n\032\n'
    tail -c +100001 "$D/photo.jpg" | head -c 4096
} >"$D/junk.png"
vips webpsave "$D/small.png" "$D/bad.webp" --keep none

# The size of decision 7: the longer side is `max`, the other
# round(other * max / longer) half up, at least 1.
fit() {
    w=$1 h=$2 m=$3
    if [ "$w" -ge "$h" ]; then
        fw=$m fh=$(((2 * h * m + w) / (2 * w)))
    else
        fh=$m fw=$(((2 * w * m + h) / (2 * h)))
    fi
    [ "$fw" -ge 1 ] || fw=1
    [ "$fh" -ge 1 ] || fh=1
}

: >"$D/ref/sizes.txt"
# reference <name> <max>
reference() {
    vips autorot "$D/$1" "$W/up.v"
    w=$(vipsheader -f width "$W/up.v")
    h=$(vipsheader -f height "$W/up.v")
    bands=$(vipsheader -f bands "$W/up.v")
    fit "$w" "$h" "$2"
    hs=$(awk -v a="$fw" -v b="$w" 'BEGIN { printf "%.17g", a / b }')
    vs=$(awk -v a="$fh" -v b="$h" 'BEGIN { printf "%.17g", a / b }')
    if [ "$bands" -eq 2 ] || [ "$bands" -eq 4 ]; then
        vips premultiply "$W/up.v" "$W/pre.v"
        vips resize "$W/pre.v" "$W/res.v" "$hs" --vscale "$vs" --kernel lanczos3
        vips unpremultiply "$W/res.v" "$W/un.v"
        vips cast "$W/un.v" "$W/ref.v" uchar
    else
        vips resize "$W/up.v" "$W/ref.v" "$hs" --vscale "$vs" --kernel lanczos3
    fi
    rw=$(vipsheader -f width "$W/ref.v")
    rh=$(vipsheader -f height "$W/ref.v")
    if [ "$rw" -ne "$fw" ] || [ "$rh" -ne "$fh" ]; then
        echo "make-inputs.sh: $1 to $2: vips resize gave ${rw}x$rh, not ${fw}x$fh" >&2
        exit 1
    fi
    vips pngsave "$W/ref.v" "$D/ref/$1-$2.png" --keep none
    echo "$1 $2 $fw $fh $bands" >>"$D/ref/sizes.txt"
}

for name in photo.jpg prog.jpg portrait.jpg gray.jpg odd.jpg turned.jpg wide.jpg shot.png small.png gray.png; do
    reference "$name" 256
done
reference small.png 512
