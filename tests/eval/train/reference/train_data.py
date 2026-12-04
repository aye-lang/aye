import os
from pathlib import Path
import sys
import tempfile

import numpy as np


def read_data(path, labeled):
    with open(path, encoding="ascii") as source:
        rows, features, classes = map(int, source.readline().split())
        if min(rows, features, classes) < 1 or max(rows, features, classes) > 2**32 - 1:
            raise ValueError("invalid dimensions")
        if rows * features > os.fstat(source.fileno()).st_size:
            raise ValueError("not enough data for the declared dimensions")

        labels = np.empty(rows, dtype=np.int64) if labeled else None

        def lines():
            for row in range(rows):
                line = source.readline()
                if not line.strip():
                    raise ValueError(f"missing data at row {row + 1}")
                if labeled:
                    token, line = line.split(maxsplit=1)
                    number = int(token)
                    if not 0 <= number < classes:
                        raise ValueError("label outside the class range")
                    labels[row] = number
                yield line
            if source.readline():
                raise ValueError("extra rows after the data")

        matrix = np.loadtxt(lines(), dtype=np.float32, comments=None, ndmin=2)
        if matrix.shape != (rows, features) or not np.isfinite(matrix).all():
            raise ValueError("invalid matrix")
    return matrix, labels, classes


def run(predict):
    try:
        train, test, out = sys.argv[1:]
        features, labels, classes = read_data(train, True)
        samples, _, test_classes = read_data(test, False)
        if samples.shape[1] != features.shape[1] or classes != test_classes:
            raise ValueError("test dimensions differ from training")
        guesses = predict(features, labels, samples, classes)
        result = tempfile.NamedTemporaryFile(
            mode="w", dir=Path(out).parent, delete=False, encoding="ascii"
        )
        temp = Path(result.name)
        try:
            with result:
                np.savetxt(result, guesses, fmt="%d")
            temp.replace(out)
        finally:
            temp.unlink(missing_ok=True)
    except (OSError, ValueError, MemoryError, RuntimeError) as error:
        print(f"train: {error}", file=sys.stderr)
        return 1
    return 0
