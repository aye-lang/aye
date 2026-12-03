#!/usr/bin/env python3
"""Writes photo_300x200.png, the photo-like picture of the encodePng tests.

Run once with Pillow: python3 kit/image/testdata/encode/make_photo.py.
`photo_image` is dweller's (browser/tests/image/make_fixtures.py at
b3f80e4), unchanged; only the size and the file name are new here.
"""

import os
import random

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))


def photo_image(w, h, seed=5):
    """A smooth color image with some edges and noise, like a photo."""
    rnd = random.Random(seed)
    im = Image.new("RGB", (w, h))
    px = im.load()
    for y in range(h):
        for x in range(w):
            r = int(255 * x / max(1, w - 1))
            g = int(255 * y / max(1, h - 1))
            b = int(128 + 100 * ((x - w / 2) * (y - h / 2)) / (w * h / 4 + 1))
            if (x - w * 0.6) ** 2 + (y - h * 0.4) ** 2 < (min(w, h) * 0.25) ** 2:
                r, g, b = 230, 40, 30
            n = rnd.randint(-6, 6)
            px[x, y] = tuple(max(0, min(255, v + n)) for v in (r, g, b))
    return im


if __name__ == "__main__":
    photo_image(300, 200).save(os.path.join(HERE, "photo_300x200.png"))
