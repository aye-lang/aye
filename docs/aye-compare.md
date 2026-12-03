# Aye against Go, Rust and Zig: the server domain (K2)

The task is `tests/eval/rest_json`: a JSON REST service that keeps its items in memory (`POST /items`,
`GET /items`, `GET /items/<id>`, JSON errors). Each language's service is written by a fresh agent
(`scripts/eval.py --lang <lang>`) and judged by the same `check.sh`. Results first (P3.S4), then the
method of the measurement and its caveats.

## Results (2026-12-03, P3.S4)

One session, one VM (4 cores), commit `def1428` of `compare-server`; model `sonnet`, Zig 0.17.1,
Go and Rust as `scripts/setup-ubuntu.sh` installs them. Each language: one command,
`python3 scripts/eval.py --lang <lang> --runs 3 --jobs 3 --timeout 480 --keep --tasks rest_json`
(at most 30 turns, no reruns), then `scripts/bench/compare.sh <lang> <workdir>` on each passing work
directory, one at a time. Per-run agent rows are in `docs/aye-eval.md` (`rest_json`, Lang column).

### Table: the agents' services (K2, server domain)

Medians over the three runs; the measurement columns are medians over the passing solutions that
`compare.sh` could measure (of each solution's own median of three wrk runs).

| Lang | Passes | Turns | Input tokens | Output tokens | Cost (USD) | Wall (s) | Req/s `/items/500` | Req/s `/items` | Peak RSS (KB) | Binary (bytes) | Build (s) | Packages |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aye | 3 of 3 | 11 | 169,836 | 3,246 | 0.17 | 31 | 324,598 | 21,078 | 8,944 | 92,800 | 1.52 | 0 |
| go | 3 of 3 | 4 | 14,803 | 1,357 | 0.03 | 31 | 144,789 | 12,284 | 19,788 | 5,852,320 | 8.94 | 0 |
| rust | 3 of 3 | 5 | 24,016 | 3,089 | 0.06 | 24 | 135,262 | 1,158 | 54,832 | 494,456 | 4.28 | 5 |
| zig | 3 of 3 | 7 | 77,141 | 6,261 | 0.14 | 62 | 4,911 (2 measured) | 1,599 (2 measured) | 32,130 | 608,728 | 23.83 | 0 |

Zig: run 3 passed `check.sh` but its server died under wrk (below), so the Zig measurement cells
are the median of two, that is their mean. Tokens: the Aye agent does not know Aye from training;
it reads `aye spec` (about 28 KB) and runs `aye check`, and that is most of its input tokens. The Go,
Rust and Zig agents write from what they know.

Per solution:

| Service | Req/s `/items/500` | Req/s `/items` | Peak RSS (KB) | Binary (bytes) | Build (s) | Packages | Errors | Runs (`/items/500`; `/items`) |
|---|---|---|---|---|---|---|---|---|
| aye run 1 | 316,780 | 96,235 | 8,964 | 92,800 | 1.76 | 0 | 0 | 316,780 / 325,242 / 302,300; 95,383 / 96,235 / 97,981 |
| aye run 2 | 338,222 | 18,506 | 8,944 | 92,800 | 1.52 | 0 | 0 | 350,976 / 338,222 / 315,421; 18,837 / 18,475 / 18,506 |
| aye run 3 | 324,598 | 21,078 | 8,920 | 88,704 | 1.46 | 0 | 0 | 293,829 / 326,592 / 324,598; 21,078 / 22,329 / 20,932 |
| go run 1 | 144,789 | 18,680 | 19,528 | 5,860,544 | 8.41 | 0 | 0 | 154,970 / 143,699 / 144,789; 17,142 / 18,680 / 19,931 |
| go run 2 | 148,397 | 12,284 | 20,960 | 5,811,360 | 8.94 | 0 | 0 | 152,389 / 135,010 / 148,397; 12,284 / 12,005 / 12,528 |
| go run 3 | 129,237 | 12,030 | 19,788 | 5,852,320 | 10.78 | 0 | 0 | 149,749 / 129,237 / 127,624; 11,570 / 12,030 / 12,343 |
| rust run 1 | 8,369 | 710 | 58,216 | 788,776 | 4.28 | 10 | 0 | 9,198 / 8,296 / 8,369; 492 / 710 / 930 |
| rust run 2 | 148,016 | 1,644 | 54,832 | 494,456 | 4.95 | 5 | 429 | 143,142 / 148,488 / 148,016; 1,666 / 1,579 / 1,644 |
| rust run 3 | 135,262 | 1,158 | 53,976 | 491,472 | 4.07 | 5 | 0 | 136,623 / 135,195 / 135,262; 1,158 / 1,154 / 1,180 |
| zig run 1 | 9,692 | 3,064 | 32,632 | 605,776 | 24.99 | 0 | 0 | 8,661 / 9,692 / 10,908; 2,756 / 3,064 / 3,272 |
| zig run 2 | 131 | 134 | 31,628 | 611,680 | 22.67 | 0 | 177 | 127 / 131 / 136; 134 / 133 / 140 |
| zig run 3 | – | – | – | – | – | – | – | server died under wrk |

Errors: socket errors plus non-2xx responses over the six wrk runs (`compare.sh` does not split
them). Packages of Rust: run 1 used `tiny_http` and `serde_json` (10 packages with their
dependencies); runs 2 and 3 wrote HTTP on `std::net` with `serde_json` (5).

### Table: the reference solutions (written by hand, not by an evaluated agent)

`tests/eval/rest_json/solution.aye`, `solution.go/`, `solution.rust/` (axum, tokio, serde) and
`solution.zig/`, written by hand in P3.S1 and P3.S2 and measured again in this session with the same
`compare.sh`. They show what each language gives with a deliberate design; they are not agent output
and are not part of K2's table above.

| Service | Req/s `/items/500` | Req/s `/items` | Peak RSS (KB) | Binary (bytes) | Build (s) | Packages | Errors | Runs (`/items/500`; `/items`) |
|---|---|---|---|---|---|---|---|---|
| aye reference | 299,086 | 17,043 | 8,836 | 88,704 | 1.68 | 0 | 0 | 299,086 / 317,817 / 253,231; 20,843 / 17,043 / 16,899 |
| go reference | 134,859 | 19,872 | 18,568 | 5,860,576 | 9.82 | 0 | 0 | 134,859 / 133,480 / 144,956; 19,961 / 19,872 / 18,416 |
| rust reference | 169,248 | 9,297 | 10,944 | 1,451,496 | 13.36 | 48 | 0 | 180,268 / 167,885 / 169,248; 9,306 / 9,297 / 9,079 |
| zig reference | 190,551 | 10,609 | 20,476 | 634,248 | 21.18 | 0 | 0 | 188,217 / 211,379 / 190,551; 10,609 / 10,823 / 10,290 |

### Why runs failed

No eval run failed: 12 of 12 passed `check.sh`. One solution failed the measurement, and two
others are far below their language's reference; the transcripts and the code say why.

- **Zig, did the agents write for an older Zig?** No, they wrote around the version they did not
  know. Each Zig agent ran `zig version` (0.17.1) and `zig env` first, then tried to read
  `/opt/zig/lib/std/Thread.zig` and was refused (`--restricted` keeps the file tools in the work
  directory: that is the one refused call of each Zig run). Without the 0.17.1 standard library to
  read, all three avoided its networking and I/O API and wrote on raw Linux syscalls
  (`std.os.linux` socket, accept, read, write), `std.Thread.spawn` per connection, an atomic
  spinlock, and the port read from `/proc/self/cmdline`. Run 1 says so: "rather than the newer
  `std.Io` networking API. I couldn't read the 0.17.1 std sources, so this was the lower-risk route";
  run 3: "because I couldn't look at this Zig version's standard library". (The reference takes the
  port from 0.17's `init.minimal.args`.) Only run 1 hit compile errors: `catch found = false` (not
  valid Zig in any version) and `linux.accept` called with four arguments (the shape of `accept4`)
  where 0.17.1's takes three; one edit fixed both. The price of this route is the 62 s wall time and
  5 times Go's input tokens, and the programs below.
- **Zig run 3: the server died under wrk.** Exit status 141, SIGPIPE: it writes responses with
  `linux.write` without `MSG_NOSIGNAL` and does not ignore SIGPIPE, so a write to a connection wrk
  has closed kills the process. Reproduced here with a ReleaseSafe build: exit 141 after a 3 s wrk
  run. `check.sh` never closes a connection mid-response, so it passes. Run 2 sends with
  `MSG_NOSIGNAL` (`0x4000`) and survives.
- **Zig runs 1 and 2: 9,692 and 131 req/s on `/items/500`.** All three Zig agents allocate with
  `std.heap.page_allocator` (a syscall per allocation and free). Replacing that one line with
  `std.heap.smp_allocator` in run 2's code took `/items/500` from 122 to 147,617 req/s (a 5 s wrk
  run outside `compare.sh`, ReleaseFast); `/items` stayed at 154 req/s, and its cause is not
  established here (a candidate: the spinlock is held while 1,000 items are encoded, with 64
  threads spinning on 4 cores).
- **Rust: `/items` at 710 to 1,644 req/s, against the reference's 9,297.** Run 2 builds a
  `serde_json::Value` per item on every `GET /items`; run 1's `tiny_http` is also slow on
  `/items/500` (8,369). Run 2's 429 errors are not split by `compare.sh` into socket errors and
  non-2xx. Not investigated further.
- **Aye run 1** met E0006 four times: it wrote `return error.OutOfMemory` (Zig's syntax), tried
  `sed` (refused: only `aye` commands), and fixed it with an edit that declares
  `error Fail { OutOfMemory, Usage }`. Its `/items` is 96,235 req/s because it stores each item
  as finished JSON text, so the list is a concatenation; runs 2 and 3 encode on every request
  (18,506 and 21,078).

### What the data shows, and what it does not

Three runs per language is a small sample: one more run can move a median, and the pass rate (12 of
12) says nothing about where the languages differ on this task.

Where Aye is ahead, on the agents' services:

- **Requests per second on `/items/500`**: 324,598, against 144,789 for Go (2.2 times), 135,262 for
  Rust (2.4 times) and 4,911 for Zig. The references agree in direction: Aye 299,086, Zig 190,551,
  Rust 169,248, Go 134,859.
- **Peak memory**: 8,944 KB, against 19,788 (Go), 32,130 (Zig) and 54,832 (Rust). References:
  8,836 against 10,944 (Rust), 18,568 (Go), 20,476 (Zig).
- **Binary size**: 92,800 bytes, against 494,456 (Rust, 5.3 times), 608,728 (Zig, 6.6 times) and
  5,852,320 (Go, 63 times).
- **Clean build**: 1.52 s, against 4.28 (Rust), 8.94 (Go) and 23.83 (Zig). With the reference's 48
  crates Rust takes 13.36 s.
- **Distance from the reference**: the Aye and Go agents' services are at or above their
  references (Aye 324,598 against 299,086 on `/items/500`; Go 144,789 against 134,859). The Rust
  agents' are 8 times below theirs on `/items` (1,158 against 9,297); the Zig agents' 39 times below
  on `/items/500` (4,911 against 190,551) and 7 times on `/items` (1,599 against 10,609), for the
  reasons above. That says the Aye agent got a fast service from `std.http` and `std.json` without
  a design choice of its own, on this one task.

Where Aye is behind:

- **Agent cost**: median 169,836 input tokens and $0.17 per run, against 14,803 and $0.03 for Go
  (11 times the tokens, about 6 times the cost), 24,016 and $0.06 for Rust, 77,141 and $0.14 for Zig.
  Turns: 11 against 4 (Go), 5 (Rust), 7 (Zig). The cause is that the agent learns Aye from
  `aye spec` in each run; the others learned their language in training.
- **Wall time** is not behind Go (31 s and 31 s) but is behind Rust (24 s).
- **`/items` (encoding 1,000 items)**: on the references, Go is ahead, 19,872 against Aye's 17,043.
  Among the agents' services Aye's median (21,078) is ahead of Go's (12,284), but one Go run reached
  18,680 and Aye's lead there depends on the design each agent chose.

What it does not show: one small in-memory service on one VM with the client on the same cores
(see Caveats); one model; nothing about larger programs, maintenance, or code that changes existing
Aye code. The Rust and Zig agent numbers measure the programs those agents wrote (allocator, JSON
values, SIGPIPE), not what the languages can do, which the reference table shows.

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
