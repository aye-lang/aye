# Aye against Go, Rust and Zig: the server domain (K2)

The task is `tests/eval/rest_json`: a JSON REST service that keeps its items in memory (`POST /items`,
`GET /items`, `GET /items/<id>`, JSON errors). Each language's service is written by a fresh agent
(`scripts/eval.py --lang <lang>`) and judged by the same `check.sh`; this page will hold the table of
those runs (P3.S4). This section is the method of the measurement.

## Method

One command measures one built service:

```
scripts/bench/compare.sh <aye|go|rust|zig> <dir>
```

`<dir>` is a work directory as `tests/eval/build.sh` takes it (`main.aye`, a Go module, a Cargo
package, `main.zig`); for Aye it may also be the `.aye` file. Progress goes to stderr and one line of
JSON to stdout. Steps:

1. **Packages.** Third-party packages are fetched first (`cargo fetch`, `go mod download`), so the
   timed build does not download. `packages` counts what the build uses, transitively: for Rust the
   packages `cargo metadata --filter-platform <host>` resolves, minus the package itself; for Go the
   modules of `go list -m all` other than the main one; for Aye the `url` entries of `aye.toml`; for
   Zig the `url` entries of `build.zig.zon`. The standard library is never counted.
2. **Build.** One clean, optimized build through `tests/eval/build.sh <lang> <dir> <out> fast`,
   timed by the wall clock (`build_s`):

   | lang | build line (`build` in the JSON) |
   |---|---|
   | aye | `aye build --mode fast main.aye` |
   | go | `go build` (default flags) |
   | rust | `cargo build --release` |
   | zig | `zig build-exe -O ReleaseFast main.zig` |

   Clean means every compiler cache starts empty: a fresh `GOCACHE` (so Go also compiles the parts
   of its standard library the program uses), a fresh `CARGO_TARGET_DIR` (so every crate is
   compiled), fresh Zig global and local caches (so `compiler_rt` and the standard library are
   compiled); `aye` keeps no build cache (it emits C and runs clang each time). This is the cost of a
   first build on a machine with the toolchain and the downloaded packages, not of an edit-rebuild.
   `binary_bytes` is the size of the executable after `strip`.
3. **Load.** The server starts on a free port on 127.0.0.1; 1,000 items are added with `POST /items`
   over one keep-alive connection, and the script checks `GET /items/500` and that `GET /items`
   has 1,000 items.
4. **Measure.** `wrk -t2 -c64 -d15s --latency` (keep-alive, the settings of `docs/aye-bench.md` with
   15 s instead of 10 s) on `GET /items/500` (one small object) and on `GET /items` (all 1,000
   items, about 30 KB of JSON), after a 2 s warm-up of each. Three rounds, each one run of both,
   alternating. `rps_item` and `rps_list` are the medians of the three runs; `runs_item` and
   `runs_list` are the runs; `errors` is socket errors plus non-2xx responses over the six runs.
5. **Memory.** `peak_rss_kb` is `VmHWM` of the server from `/proc/<pid>/status`, read after the
   last run: the peak resident set over the load and all wrk runs.

The JSON line has `lang`, `build`, `rps_item`, `rps_list`, `runs_item`, `runs_list`, `errors`,
`peak_rss_kb`, `binary_bytes`, `build_s` and `packages`. Tools: `wrk` 4.1.0 (Ubuntu package),
installed by `scripts/setup-ubuntu.sh` with the toolchains (Go from apt or the image, Rust from
rustup, Zig 0.17.1 pinned there).

## Caveats

- **One VM.** Every number comes from one cloud VM (4 cores, Firecracker, Ubuntu 24.04) in one
  session. Other sessions get other CPUs and other neighbours: `docs/aye-bench.md` saw Go's hello
  server at 68k on one VM and 126k on another. Compare rows measured in one session only.
- **The client shares the cores.** `wrk` runs on the same 4 cores as the server, unpinned, so a
  server that uses every core competes with its own load generator. Absolute requests per second
  are lower than a separate load machine would give; the ratio between languages is what the table
  is for, and even that depends on how each runtime schedules threads against `wrk`.
- **An in-memory service.** No disk, no database, no TLS, loopback networking, tiny requests. The
  numbers say how fast each language parses HTTP, looks up an item and writes JSON, not how a real
  service with I/O behaves. `GET /items` is mostly JSON encoding of 1,000 items.
- **One program per language.** A row measures the program an agent wrote (or the reference), not
  the language at its best: another design (a different crate, a hand-written encoder) moves the
  number. Packages are allowed for Go and Rust because that is how those services are written, and
  the `packages` column shows it.
- **Build time is a first build.** Clean caches favour a language whose toolchain ships precompiled
  libraries (Rust's standard library) over one that compiles its standard library on first use (Go,
  Zig); an incremental rebuild is not measured.
- **Three runs.** Medians of three 15 s runs; the runs are in the JSON so the spread is visible.
