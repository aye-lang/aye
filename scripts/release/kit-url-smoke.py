import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
from urllib.request import urlopen


def main(compiler, release):
    aye = Path(compiler).resolve()
    version = subprocess.check_output([aye, "--version"], text=True).split()[1]
    with urlopen(f"{release}/SHA256SUMS", timeout=30) as sums:
        entries = (line.split() for line in sums.read().decode().splitlines())
        checksums = {name.lstrip("*"): sha for sha, name in entries}
    packages = {}
    for package in ("image", "tensor"):
        name = f"aye-kit-{package}-{version}.tar.gz"
        packages[package] = {"url": f"{release}/{name}", "sha256": checksums[name]}
    with tempfile.TemporaryDirectory() as temp:
        app = Path(temp)
        manifest = "".join(
            f'{name} = {{ url = "{entry["url"]}" }}\n' for name, entry in packages.items()
        )
        (app / "aye.toml").write_text('name = "consumer"\n[deps]\n' + manifest)
        (app / "main.aye").write_text("""import image
import tensor

pub fn main() {
    let size = image.fit(image.Size { width: 8, height: 4 }, 4)
    var rng = tensor.Rng.init(7)
    let sample = rng.uniform(0.0, 1.0)
    @println(size.width == 4 && size.height == 2 && sample >= 0.0 && sample < 1.0)
}
""")
        env = {**os.environ, "AYE_CACHE": str(app / "cache")}
        subprocess.run([aye, "check"], cwd=app, env=env, check=True)
        if tomllib.loads((app / "aye.lock").read_text())["deps"] != packages:
            raise SystemExit("aye.lock does not match the package URLs and published checksums")
        output = subprocess.check_output([aye, "run"], cwd=app, env=env, text=True)
        if output.strip() != "true":
            raise SystemExit(f"unexpected package output: {output}")
    print("URL packages: image and tensor ran with matching locked hashes")


if __name__ == "__main__":
    main(*sys.argv[1:])
