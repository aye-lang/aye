import fcntl
import importlib.metadata as metadata
import json
import os
from pathlib import Path
import re
import shutil
import signal
import statistics
import subprocess
import sys
import sysconfig
import tempfile
import time
import venv

from accuracy import accuracy
from check import HERE, prepare_data

NUMPY = "2.3.5"
TORCH = "2.15.0"
SCRIPT_ROWS = ("numpy1", "numpyN", "pytorch1", "pytorchN")


def linked_libraries(paths):
    result = set()
    for path in paths:
        if sys.platform == "darwin":
            output = subprocess.check_output(["otool", "-L", path], text=True)
            libs = [line.strip().split(" (")[0] for line in output.splitlines() if line[:1].isspace()]
            result.update(Path(lib).name for lib in libs if Path(lib).name != "libSystem.B.dylib")
        else:
            output = subprocess.run(["ldd", path], text=True, capture_output=True)
            if output.returncode and "not a dynamic executable" not in output.stderr + output.stdout:
                raise ValueError(f"ldd failed for {path}: {output.stderr}")
            for line in output.stdout.splitlines():
                if "=> not found" in line:
                    raise ValueError(f"missing shared library: {line.strip()}")
                name = Path(line.strip().split(" ", 1)[0]).name
                if name.startswith("lib") and not re.match(r"lib(c|m|pthread|dl|rt|util|resolv)\.so\.", name):
                    result.add(name)
    return sorted(result)


def runtime_bytes():
    files = {Path(sys.executable).resolve()}
    library = sysconfig.get_config_var("LDLIBRARY")
    if library:
        files.add(Path(sysconfig.get_config_var("LIBDIR")) / library)
    if sys.platform == "darwin":
        files.add(Path(sys.base_prefix) / "Python")
    for root, directories, names in os.walk(sysconfig.get_path("stdlib")):
        directories[:] = [d for d in directories
                          if d not in ("site-packages", "dist-packages", "__pycache__")
                          and not d.startswith("config-")]
        files.update(Path(root, name) for name in names)
    return sum(p.stat().st_size for p in {f.resolve() for f in files} if p.is_file())


def python_info(flavor):
    import numpy
    try:
        from packaging.requirements import Requirement
    except ImportError:
        from pip._vendor.packaging.requirements import Requirement

    if numpy.__version__ != NUMPY:
        raise ValueError(f"expected NumPy {NUMPY}, found {numpy.__version__}")
    names = ["numpy"]
    extensions = {Path(sys.executable).resolve()}
    numpy.ones((2, 2)) @ numpy.ones((2, 2))
    if flavor == "pytorch":
        import torch

        if torch.__version__.split("+")[0] != TORCH or torch.version.cuda or torch.version.hip:
            raise ValueError(f"expected PyTorch {TORCH} CPU, found {torch.__version__}")
        torch.ones(2, 2) @ torch.ones(2, 2)
        names.append("torch")
    for module_name, module in tuple(sys.modules.items()):
        path = getattr(module, "__file__", None)
        if module_name.split(".", 1)[0] in names and path and path.endswith((".so", ".dylib")):
            extensions.add(Path(path))
    sizes = {}
    versions = {}
    pending = [(name, "") for name in names]
    visited = set()
    while pending:
        name, extra = pending.pop()
        if (name, extra) in visited:
            continue
        visited.add((name, extra))
        package = metadata.distribution(name)
        key = package.metadata["Name"]
        if key not in sizes:
            files = {Path(file.locate()).resolve() for file in package.files}
            sizes[key] = sum(file.stat().st_size for file in files if file.is_file())
            versions[key] = package.version
        for spec in package.requires or ():
            dep = Requirement(spec)
            if dep.marker is None or dep.marker.evaluate({"extra": extra}):
                pending.extend((dep.name, flag) for flag in dep.extras or {""})
    return dict(package_bytes=sizes, python_runtime_bytes=runtime_bytes(),
                versions=versions, python=sys.version.split()[0],
                libs=linked_libraries(extensions))


def reference_python(flavor):
    if override := os.environ.get("AYE_TRAIN_PYTHON"):
        return Path(shutil.which(override) or override).absolute()
    root = HERE.parents[2] / "target" / "bench-train"
    root.mkdir(parents=True, exist_ok=True)
    folder = root / flavor
    python = folder / "bin" / "python"
    with (root / f"{flavor}.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not python.exists():
            venv.create(folder, with_pip=True)
        pip = [python, "-m", "pip", "install", "--disable-pip-version-check"]
        subprocess.run([*pip, f"numpy=={NUMPY}"], check=True, stdout=sys.stderr)
        if flavor == "pytorch":
            subprocess.run([*pip, "--index-url", "https://download.pytorch.org/whl/cpu",
                            f"torch=={TORCH}"], check=True, stdout=sys.stderr)
    return python


def sample(command, work, env):
    def expired(signum, frame):
        raise TimeoutError("training exceeded 60 seconds")

    started = time.monotonic()
    child = subprocess.Popen(command, cwd=work, env=env, stdout=sys.stderr)
    previous = signal.signal(signal.SIGALRM, expired)
    try:
        signal.setitimer(signal.ITIMER_REAL, 60)
        _, status, usage = os.wait4(child.pid, 0)
        wall = time.monotonic() - started
        child.returncode = os.waitstatus_to_exitcode(status)
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)
        if child.returncode is None:
            child.kill()
            child.wait()
    if child.returncode:
        raise subprocess.CalledProcessError(child.returncode, command)
    rss_kib = usage.ru_maxrss / 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return dict(wall_s=round(wall, 6), cpu_s=round(usage.ru_utime + usage.ru_stime, 6),
                peak_rss_kb=round(rss_kib))


def measure(lang, native):
    cores = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else (os.cpu_count() or 1)
    env = os.environ.copy()
    with tempfile.TemporaryDirectory(prefix="aye-train-bench-") as temp:
        work = Path(temp)
        if lang in SCRIPT_ROWS:
            flavor = "pytorch" if lang.startswith("pytorch") else "numpy"
            threads = 1 if lang.endswith("1") else cores
            for name in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS", "VECLIB_MAXIMUM_THREADS"):
                env[name] = str(threads)
            python = reference_python(flavor)
            info = json.loads(subprocess.check_output([python, __file__, "--python-info", flavor], env=env))
            name = "torch" if flavor == "pytorch" else "numpy"
            command = [python, HERE / "reference" / f"{name}_train.py"]
            stripped = work / "interpreter"
            subprocess.run(["strip", "-o", stripped, python.resolve()], check=True)
            row = dict(build="interpreted", build_s=0, binary_bytes=stripped.stat().st_size,
                       install_bytes=sum(info["package_bytes"].values()) + info["python_runtime_bytes"], threads=threads,
                       packages=len(info["versions"]), **info)
        else:
            binary, build, seconds, size, count = native
            command = [Path(binary).resolve()]
            row = dict(build=build, build_s=float(seconds), binary_bytes=int(size),
                       packages=int(count), libs=linked_libraries(command))
        train, test, expected = prepare_data(work)
        runs = []
        for index in range(3):
            out = work / f"predictions-{index}"
            run = sample([*command, train, test, out], work, env)
            run["accuracy"] = accuracy(out, expected)
            if run["accuracy"] < 0.80:
                raise ValueError(f"accuracy {run['accuracy']:.4f} is below 0.80")
            runs.append(run)
        fields = {k: statistics.median(r[k] for r in runs) for k in ("wall_s", "cpu_s", "accuracy")}
        return dict(task="train", lang=lang, system=sys.platform, cores=cores, **row, **fields,
                    peak_rss_kb=max(r["peak_rss_kb"] for r in runs), runs=runs)


if __name__ == "__main__":
    try:
        if sys.argv[1] == "--python-info":
            print(json.dumps(python_info(sys.argv[2])))
        else:
            print(json.dumps(measure(sys.argv[1], sys.argv[2:])))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f"train benchmark: {error}")
