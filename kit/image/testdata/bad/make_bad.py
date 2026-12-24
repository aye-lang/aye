#!/usr/bin/env python3
"""Writes the hand-made files of kit/image/testdata/bad/ (P5.S7).

Run from this directory: `python3 make_bad.py`. It reads two good
fixtures of kit/image/testdata/ (`jpeg_gray_q90.jpg`, 40x30 gray
baseline, and `gif_two_colors.gif`, 7x5 with a global table of two
colors) and builds its PNGs from scratch with zlib. The files from
dweller's fuzz corpus (`bomb_*`, `wpt_*`) are copied, not made here.
What each file must give is in `manifest.txt`; the files are committed,
so the script is for reference and for making a new case.
"""

import struct
import zlib


def put(name, data):
    with open(name, "wb") as f:
        f.write(data)


# PNG ----------------------------------------------------------------------

SIG = b"\x89PNG\r\n\x1a\n"


def chunk(kind, body):
    crc = zlib.crc32(kind + body) & 0xFFFFFFFF
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", crc)


def ihdr(w, h, depth=8, color=6):
    return chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, depth, color, 0, 0, 0))


def rgba_rows(w, h):
    # Filter byte 0, then w RGBA pixels: a small gradient.
    out = b""
    for y in range(h):
        out += b"\x00" + bytes((x * 60 + y * 7) & 255 for x in range(w * 4))
    return out


def png(w, h, rows, depth=8, color=6):
    return SIG + ihdr(w, h, depth, color) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


good_png = png(4, 3, rgba_rows(4, 3))
put("png_trunc_signature.png", good_png[:8])
put("png_trunc_ihdr.png", good_png[:8 + 8 + 6])
idat_at = good_png.index(b"IDAT")
put("png_trunc_idat.png", good_png[: idat_at + 4 + 6])
put("png_zero_width.png", png(0, 3, b""))
put("png_zero_height.png", png(4, 0, b""))
put("png_side_16385.png", SIG + ihdr(16385, 1) + chunk(b"IDAT", zlib.compress(b"\x00" * (1 + 16385 * 4))) + chunk(b"IEND", b""))
put("png_pixels_overflow.png", SIG + ihdr(0xFFFFFFFF, 0xFFFFFFFF) + chunk(b"IDAT", zlib.compress(b"\x00" * 64)) + chunk(b"IEND", b""))
put("png_idat_long.png", png(4, 3, rgba_rows(4, 4)))
put("png_idat_short.png", png(4, 3, rgba_rows(4, 2)))
put("png_bad_depth.png", png(4, 3, rgba_rows(4, 3), depth=4, color=2))
put("png_trailing.png", good_png + b"trailing garbage after IEND " * 4)

# JPEG ---------------------------------------------------------------------

with open("../jpeg_gray_q90.jpg", "rb") as f:
    jpg = f.read()
SOF = jpg.index(b"\xff\xc0")
DHT = jpg.index(b"\xff\xc4")
SOS = jpg.index(b"\xff\xda")


def jpeg_size(w, h):
    d = bytearray(jpg)
    struct.pack_into(">HH", d, SOF + 5, h, w)
    return bytes(d)


put("jpeg_trunc_soi.jpg", jpg[:2])
put("jpeg_trunc_dqt.jpg", jpg[: jpg.index(b"\xff\xdb") + 30])
put("jpeg_trunc_sof.jpg", jpg[: SOF + 7])
put("jpeg_trunc_scan.jpg", jpg[: SOS + 2 + 8 + 60])
put("jpeg_zero_width.jpg", jpeg_size(0, 30))
put("jpeg_zero_height.jpg", jpeg_size(40, 0))
put("jpeg_side_16385.jpg", jpeg_size(16385, 30))
put("jpeg_side_65535.jpg", jpeg_size(65535, 65535))
put("jpeg_huge_tiny_body.jpg", jpeg_size(16384, 16384))
# The first DHT (the DC table) with three codes of one bit: two is the most
# one bit can tell apart, so the counts are not a prefix code.
d = bytearray(jpg)
d[DHT + 5] = 3
d[DHT + 6] = 0
put("jpeg_bad_huffman.jpg", bytes(d))
put("jpeg_trailing.jpg", jpg + b"trailing garbage after EOI " * 4)

# GIF ----------------------------------------------------------------------

with open("../gif_two_colors.gif", "rb") as f:
    gif = f.read()
IMG = gif.index(b"\x2c\x00\x00\x00\x00")
LZW = IMG + 10  # after the image descriptor, no local table


def gif_size(w, h):
    d = bytearray(gif)
    struct.pack_into("<HH", d, 6, w, h)
    return bytes(d)


def gif_lzw_size(n):
    d = bytearray(gif)
    d[LZW] = n
    return bytes(d)


put("gif_trunc_signature.gif", gif[:6])
put("gif_trunc_screen.gif", gif[:10])
put("gif_trunc_table.gif", gif[:16])
put("gif_trunc_lzw.gif", gif[: LZW + 4])
put("gif_zero_width.gif", gif_size(0, 5))
put("gif_side_16385.gif", gif_size(16385, 5))
put("gif_side_65535.gif", gif_size(65535, 65535))
put("gif_lzw_size_0.gif", gif_lzw_size(0))
put("gif_lzw_size_12.gif", gif_lzw_size(12))
put("gif_trailing.gif", gif + b"trailing garbage after the trailer " * 4)
