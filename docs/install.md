# Installing Aye

## One command

On macOS or Linux (arm64 or x86_64):

```sh
curl -fsSL https://ayelang.dev/install.sh | sh
```

[`install.sh`](../site/public/install.sh) (POSIX sh) picks the tarball
for your OS and CPU from the latest release below, checks it against
`SHA256SUMS`, unpacks it into `~/.aye/aye-<version>-<target>/` with
`~/.aye/bin/aye` and `~/.aye/lib/aye` linked to it, and prints the
`PATH` line to add to your shell profile (it edits no profile and never
uses sudo). It warns, with the command, when clang is missing. Run it
again to upgrade; it removes the previous release. Settings:
`AYE_VERSION=v0.1.0` installs that release, `AYE_HOME=<dir>` installs
somewhere other than `~/.aye`. `.github/workflows/install.yml` runs it on
Ubuntu 24.04 and macOS 15 for every release and every change to it.

## From a release

Each release on [GitHub](https://github.com/aye-lang/aye/releases) has a
tarball per platform and a `SHA256SUMS` file:

| Platform | Tarball |
|---|---|
| macOS, Apple silicon | `aye-<version>-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `aye-<version>-x86_64-apple-darwin.tar.gz` |
| Linux x86_64 (glibc 2.39+, e.g. Ubuntu 24.04) | `aye-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 (glibc 2.39+) | `aye-<version>-aarch64-unknown-linux-gnu.tar.gz` |

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
tar -xzf aye-<version>-<target>.tar.gz
export PATH="$PWD/aye-<version>-<target>/bin:$PATH"
aye --version
```

The tarball unpacks to one directory that works wherever it is put:

```
aye-<version>-<target>/
  bin/aye          the compiler
  lib/aye/std/     std's sources (to read; `aye lsp` jumps into them)
  lib/aye/kit/      image and tensor packages and kit examples
  lib/aye/framework/   web framework, build tools and examples
  README.md  CHANGELOG.md  LICENSE-MIT  LICENSE-APACHE  INSTALL.txt  docs/install.md
```

std is embedded in `bin/aye` and the C runtime is emitted into each
program's C, so `bin/aye` alone compiles programs; `lib/aye/std` is there
for reading and for the language server's go-to-definition.

On an older Linux (glibc before 2.39) build from source (below).

## Kit packages by URL

To share the same package version across machines, add a URL dependency on the
release asset `aye-kit-image-<version>.tar.gz` or
`aye-kit-tensor-<version>.tar.gz`. For example,
replace both occurrences of `VERSION` below with the kit release number.

```toml
[deps]
image = { url = "https://github.com/aye-lang/aye/releases/download/vVERSION/aye-kit-image-VERSION.tar.gz" }
```

Run `aye check` and compare the SHA-256 in `aye.lock` with the package's
line in the release's `SHA256SUMS`. Commit `aye.toml` and `aye.lock`.

## Kit examples

The first kit release includes four runnable examples. With the
one-line installer, set `lib="${AYE_HOME:-$HOME/.aye}/lib/aye"`.
For a manually unpacked tarball, use its `lib/aye` directory.

| Domain | Command |
|---|---|
| SQLite JSON API | `aye run "$lib/kit/examples/sqlite-value" -- settings.sqlite 8080` |
| Website | `aye run "$lib/framework/examples/hello" -- --port 8080` |
| Image | `aye run "$lib/kit/examples/thumb" -- input.png output.png 128` |
| CPU training | `aye run --mode fast "$lib/kit/examples/train" -- train.txt test.txt predictions.txt` |

Run the servers one at a time on the same port. The API accepts
`GET /value` and `PUT /value` with a JSON object such as `{"value":42}`.
The image example takes the maximum output side in pixels. The training
files start with `rows features classes`. Each training row contains its
integer label followed by the space-separated features. Test rows contain
just the features. Predictions are written one label per line.

Use a package from a project by adding its installed path under
`[deps]` in `aye.toml`, for example
`image = { path = "/absolute/path/to/lib/aye/kit/image" }`.
From that project, run `aye doc --signatures image`.
To use the framework's generator, run `aye run framework/build --
"/absolute/path/to/app"` from `"$lib"`.

SQLite requires the SQLite headers and library. JPEG output requires
libjpeg-turbo. On Ubuntu install `libclang-dev libsqlite3-dev
libturbojpeg0-dev pkg-config`. On macOS the Command Line Tools provide
SQLite and libclang. Install `jpeg-turbo` and `pkg-config` with Homebrew
for JPEG output.

## clang is required

`aye build`, `run` and `test` compile the C they emit with `clang`, which
must be on `PATH` (`aye check`, `fmt`, `doc` and `spec` do not need it):

| System | Install |
|---|---|
| macOS | `xcode-select --install` (Apple clang from the Command Line Tools) |
| Ubuntu, Debian | `sudo apt install clang` |
| Fedora | `sudo dnf install clang` |
| Arch | `sudo pacman -S clang` |

`@cimport` also needs libclang, which comes with the Command Line Tools on
macOS and with the `clang` (or `libclang-dev`) package on Linux. The
WebAssembly targets need a WASI toolchain; see the README.

## Check it

```sh
cat > hello.aye <<'AYE'
pub fn main() {
    @println("hello")
}
AYE
aye run hello.aye     # hello
```

## From source

With Rust (cargo, edition 2024: Rust 1.85 or newer) and clang:

```sh
git clone https://github.com/aye-lang/aye
cd aye
cargo build --release
./target/release/aye --version
```

`aye --version` prints `aye <version> (<commit> <date>)`; a build outside a
git checkout prints `aye <version>`.

## Making a release

Maintainers: set the version in `Cargo.toml`, add its section to
`CHANGELOG.md`, merge, then push an annotated tag `v<version>` from main.
`.github/workflows/release.yml` builds the four tarballs on their own
runners, smoke-tests each unpacked (`scripts/release/smoke.sh`), and
publishes the release. To check a tarball by hand on Linux or macOS:

```sh
cargo build --release
sh scripts/release/package.sh x86_64-unknown-linux-gnu target/release/aye dist
sh scripts/release/smoke.sh dist/aye-*-x86_64-unknown-linux-gnu.tar.gz
```
