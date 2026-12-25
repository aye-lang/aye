import argparse
import hashlib
from operator import mul
from pathlib import Path
import random

FEATURES = 32
HIDDEN = 24
CLASSES = 10
SEED = 7


def generate(directory):
    directory.mkdir(parents=True, exist_ok=True)
    rng = random.Random(SEED)
    hidden_weights = [[rng.randrange(-128, 129) for _ in range(FEATURES)] for _ in range(HIDDEN)]
    output_weights = [[rng.randrange(-128, 129) for _ in range(HIDDEN)] for _ in range(CLASSES)]

    def features():
        return [rng.randrange(-1000, 1001) for _ in range(FEATURES)]

    def scores(row):
        hidden = [max(0, sum(map(mul, row, weights))) for weights in hidden_weights]
        return [sum(map(mul, hidden, weights)) for weights in output_weights]

    calibration = [scores(features()) for _ in range(4096)]
    biases = [0] * CLASSES
    for _ in range(5):
        for label in range(CLASSES):
            margins = sorted(max(s + b for i, (s, b) in enumerate(zip(row, biases)) if i != label)
                             - row[label] for row in calibration)
            biases[label] = margins[len(margins) // CLASSES]

    text = [f"{n / 1000:.3f}" for n in range(-1000, 1001)]
    with (directory / "test-labels.txt").open("w", encoding="ascii", newline="\n") as answers:
        for name, size in (("train", 50000), ("test", 10000)):
            with (directory / f"{name}.txt").open("w", encoding="ascii", newline="\n") as out:
                out.write(f"{size} {FEATURES} {CLASSES}\n")
                for _ in range(size):
                    row = features()
                    values = [s + b for s, b in zip(scores(row), biases)]
                    label = values.index(max(values))
                    if name == "train":
                        out.write(f"{label} ")
                    else:
                        answers.write(f"{label}\n")
                    out.write(" ".join(text[n + 1000] for n in row) + "\n")
    for name in ("train.txt", "test.txt", "test-labels.txt"):
        with (directory / name).open("rb") as f:
            digest = hashlib.sha256()
            while chunk := f.read(65536):
                digest.update(chunk)
            print(digest.hexdigest(), name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    generate(parser.parse_args().directory)
