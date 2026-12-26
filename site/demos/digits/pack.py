#!/usr/bin/env python3
"""Make pen.bin, the handwriting that the reader learns from and is tested on.

    curl -O https://archive.ics.uci.edu/static/public/81/pen+based+recognition+of+handwritten+digits.zip
    unzip -d pen 'pen+based+recognition+of+handwritten+digits.zip'
    gzip -d pen/pendigits-orig.tra.Z pen/pendigits-orig.tes.Z
    python3 pack.py pen

The source is "Pen-Based Recognition of Handwritten Digits" by E. Alpaydin
and F. Alimoglu, UCI Machine Learning Repository, 1996,
https://doi.org/10.24432/C5MG6K, CC BY 4.0. What changes: 4,000 of the 7,494
digits by 30 people and 960 of the 3,498 by 14 others are kept, each is moved
and scaled to a box of 200 x 200, and points that a straight line can stand
for are left out.

For each digit: its label, its number of pairs, and the pairs, x and y from 0
to 200 with y down, a byte each. The pair 255, 255 lifts the pen.
"""
import collections
import math
import os
import random
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def read(path):
    """(label, person, strokes) of each digit in a UNIPEN file."""
    digits = []
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line.startswith(".SEGMENT DIGIT"):
                digits.append([int(re.search(r'"(\d)"', line).group(1)), None, []])
            elif line.startswith(".COMMENT") and digits:
                digits[-1][1] = int(line.split()[2])
            elif line.startswith(".PEN_DOWN"):
                digits[-1][2].append([])
            elif digits and digits[-1][2] and re.match(r"-?\d", line):
                x, y = line.split()[:2]
                digits[-1][2][-1].append((int(x), -int(y)))
    return digits


def thin(points, most=4.0):
    """Leaves out the points nearer than `most` to a line through the others."""
    if len(points) < 3:
        return points
    (ax, ay), (bx, by) = points[0], points[-1]
    dx, dy = bx - ax, by - ay
    long = math.hypot(dx, dy)

    def off(p):
        if long == 0:
            return math.hypot(p[0] - ax, p[1] - ay)
        return abs(dx * (p[1] - ay) - dy * (p[0] - ax)) / long

    far = max(range(len(points)), key=lambda i: off(points[i]))
    if off(points[far]) <= most:
        return [points[0], points[-1]]
    return thin(points[: far + 1], most)[:-1] + thin(points[far:], most)


def pack(label, strokes):
    strokes = [s for s in strokes if s]
    xs = [x for s in strokes for x, _ in s]
    ys = [y for s in strokes for _, y in s]
    size = max(max(xs) - min(xs), max(ys) - min(ys), 1)
    pairs = []
    for stroke in strokes:
        if pairs:
            pairs.append((255, 255))
        placed = [((x - min(xs)) / size * 200, (y - min(ys)) / size * 200) for x, y in stroke]
        last = None
        for x, y in thin(placed):
            p = (round(x), round(y))
            if p != last:
                pairs.append(p)
            last = p
    return bytes([label, len(pairs)]) + bytes(c for p in pairs for c in p)


def choose(digits, count, rng):
    """`count` digits, as many from each person as from the next, mixed."""
    people = collections.defaultdict(list)
    for digit in digits:
        people[digit[1]].append(digit)
    for some in people.values():
        rng.shuffle(some)
    turns = [some[i] for i in range(max(map(len, people.values()))) for _, some in sorted(people.items()) if i < len(some)]
    chosen = turns[:count]
    rng.shuffle(chosen)
    print(f"{count} digits by {len({person for _, person, _ in chosen})} people")
    return b"".join(pack(label, strokes) for label, _, strokes in chosen)


def main():
    source = sys.argv[1]
    rng = random.Random(7)
    data = choose(read(os.path.join(source, "pendigits-orig.tra")), 4000, rng)
    data += choose(read(os.path.join(source, "pendigits-orig.tes")), 960, rng)
    with open(os.path.join(HERE, "pen.bin"), "wb") as f:
        f.write(data)
    print(f"pen.bin: {len(data):,} bytes")


if __name__ == "__main__":
    main()
