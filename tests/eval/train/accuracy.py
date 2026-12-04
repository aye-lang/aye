import argparse
import sys
from pathlib import Path


def read_labels(path, rows):
    with path.open(encoding="ascii") as stream:
        labels = []
        for row in range(rows):
            token = stream.readline(16).rstrip("\n")
            if len(token) != 1 or token not in "0123456789":
                raise ValueError(f"expected a label 0..9 on line {row + 1}")
            labels.append(int(token))
        if stream.read(1):
            raise ValueError(f"expected exactly {rows} labels")
    return labels


def accuracy(predictions, expected):
    actual = read_labels(predictions, len(expected))
    return sum(p == y for p, y in zip(actual, expected)) / len(expected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("predictions", type=Path)
    parser.add_argument("labels", type=Path)
    args = parser.parse_args()
    try:
        score = accuracy(args.predictions, read_labels(args.labels, 10000))
    except (ValueError, OSError) as exc:
        sys.exit(f"FAIL accuracy: {exc}")
    if score < 0.80:
        sys.exit(f"FAIL accuracy: {score:.4f} < 0.8000")
    print(f"accuracy {score:.4f}")
