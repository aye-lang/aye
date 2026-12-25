import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from accuracy import accuracy, read_labels

HERE = Path(__file__).resolve().parent
DIGESTS = """170c61ffc188a24f260c588bfac803f9013a4c8b704733a182fcb0ba31084af8 train.txt
b9a2cbadef131cac90c9ea1ee95acb9d786501e5b05bb2a8035d8ff00db257ba test.txt
dbc0184c3c76464f46656258adf604874e2846a6e470b3a7c62fdda0c6ef4278 test-labels.txt"""


def prepare_data(work):
    data = work / "data"
    hashes = subprocess.check_output([sys.executable, HERE / "gen.py", data], text=True)
    if hashes.strip() != DIGESTS:
        raise ValueError("generator: corpus SHA-256 differs")
    train, test, labels = [data / name for name in ("train.txt", "test.txt", "test-labels.txt")]
    expected = read_labels(labels, 10000)
    labels.unlink()
    return train, test, expected


def check(command, work):
    train, test, expected = prepare_data(work)
    data = train.parent
    out = work / "predictions"
    args = [*command, train, test, out]
    good = subprocess.run(args, cwd=work, timeout=60, capture_output=True)
    if good.returncode:
        raise ValueError(f"program: exit {good.returncode}: {good.stderr[-300:]!r}")
    try:
        score = accuracy(out, expected)
    except (OSError, ValueError) as exc:
        raise ValueError(f"accuracy: {exc}") from exc
    if score < 0.80:
        raise ValueError(f"accuracy: {score:.4f} < 0.8000")
    print(f"accuracy {score:.4f}")
    out.unlink()

    broken = data / "bad.txt"
    with train.open("rb") as f:
        truncated = f.read(train.stat().st_size // 2)
    for case, content, bad_test in [
        ("truncated training file", truncated, False),
        ("bad feature", b"1 32 10\n0 " + b"0 " * 31 + b"x\n", False),
        ("missing test row", b"2 32 10\n" + b"0 " * 31 + b"0\n", True),
        ("missing file", None, False),
    ]:
        if content is None:
            broken.unlink(missing_ok=True)
        else:
            broken.write_bytes(content)
        invalid = [*command, train if bad_test else broken, broken if bad_test else test, out]
        result = subprocess.run(invalid, cwd=work, timeout=60, capture_output=True)
        if (result.returncode != 1 or len(result.stderr.strip().splitlines()) != 1 or out.exists() or out.is_symlink()):
            raise ValueError(f"{case}: expected exit 1, stderr and no OUT; got exit {result.returncode}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source")
    parser.add_argument("lang", nargs="?", choices=("aye", "go", "rust", "zig", "pytorch", "numpy"), default="aye")
    args = parser.parse_args()
    # Exit 2: no program to judge (scripts/eval.py), not a wrong one.
    if args.lang not in ("pytorch", "numpy") and not os.path.isdir(args.source):
        parser.error(f"no directory {args.source!r}")
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        if args.lang in ("pytorch", "numpy"):
            if args.source != "-":
                parser.error("a Python reference takes '-' for the source")
            venv_python = HERE.parents[2] / "target/bench-train" / args.lang / "bin/python"
            python = os.environ.get("AYE_TRAIN_PYTHON", str(venv_python) if venv_python.exists() else sys.executable)
            module = "torch" if args.lang == "pytorch" else "numpy"
            available = subprocess.run([python, "-c", "import importlib.util, sys; "
                                        f"sys.exit(int(importlib.util.find_spec('{module}') is None))"])
            if available.returncode:
                if args.lang == "pytorch":
                    print("skipped: PyTorch CPU reference unavailable")
                    return
                raise ValueError("setup: NumPy unavailable")
            command = [python, HERE / "reference" / f"{'torch' if module == 'torch' else 'numpy'}_train.py"]
        else:
            program = work / "train"
            subprocess.run(["bash", HERE.parent / "build.sh", args.lang, Path(args.source).resolve(),
                            program, "fast"], check=True, env=dict(os.environ, EVAL_TASK=str(HERE)))
            command = [program]
        check(command, work)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        sys.exit(f"FAIL {exc}")
