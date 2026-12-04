# Aye against Go, Rust and Zig: the server domain (K2)

The task is `tests/eval/rest_json`: a JSON REST service that keeps its items in memory (`POST /items`,
`GET /items`, `GET /items/<id>`, JSON errors). Each language's service is written by a fresh agent
(`scripts/eval.py --lang <lang>`) and judged by the same `check.sh`. Results first (Aye from P3.S4;
Go, Rust and Zig from P3.S6, where their agents may read their standard library), then the method of
the measurement and its caveats.

## Results (2026-12-03, P3.S4 and P3.S6)

Two sessions on two VMs (4 cores each); model `sonnet`, Zig 0.17.1, Go 1.24.7 and Rust stable as
`scripts/setup-ubuntu.sh` installs them. Each language: one command,
`python3 scripts/eval.py --lang <lang> --runs 3 --jobs 3 --timeout 480 --keep --tasks rest_json`
(at most 30 turns, no reruns), then `scripts/bench/compare.sh <lang> <workdir>` on each passing work
directory, one at a time. Per-run agent rows are in `docs/aye-eval.md` (`rest_json`, Lang column).

- **Aye**: P3.S4, commit `def1428` of `compare-server`.
- **Go, Rust, Zig**: P3.S6, commit `eb653b9` plus the `scripts/eval.py` change of `compare-std-access`.
  The agent may now read its toolchain's standard library source, as on a developer's machine: the
  directory that `go env GOROOT`, `rustc --print sysroot` (with the `rust-src` component) or
  `zig env` (`std_dir`) names is added with `--add-dir`, Read, Grep and Glob may reach it, Edit and
  Write are denied there, and the system prompt names the directory. In P3.S4 `--restricted` kept
  the file tools in the work directory and Grep and Glob were not given. Aye is unchanged: its
  standard library is reached through `aye doc`.

### Table: the agents' services (K2, server domain)

Medians over the three runs; the measurement columns are medians over the passing solutions that
`compare.sh` could measure (of each solution's own median of three wrk runs). Std reads: the Read,
Grep and Glob calls each run made inside its standard library (`std_reads` in the run's
`results.json`).

| Lang | Passes | Turns | Input tokens | Output tokens | Cost (USD) | Wall (s) | Req/s `/items/500` | Req/s `/items` | Peak RSS (KB) | Binary (bytes) | Build (s) | Packages | Std reads (runs 1, 2, 3) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aye | 3 of 3 | 11 | 169,836 | 3,246 | 0.17 | 31 | 324,598 | 21,078 | 8,944 | 92,800 | 1.52 | 0 | – (`aye doc`) |
| go | 3 of 3 | 4 | 27,617 | 1,515 | 0.03 | 12 | 126,382 | 10,629 | 20,952 | 5,810,976 | 12.02 | 0 | 0, 0, 0 |
| rust | 3 of 3 | 5 | 28,994 | 2,903 | 0.06 | 25 | 138,367 | 1,292 | 53,916 | 493,408 | 4.48 | 5 | 0, 0, 0 |
| zig | 3 of 3 | 18 | 118,573 | 5,955 | 0.14 | 68 | 159,592 | 5,968 | 25,144 | 629,984 | 27.37 | 0 | 8, 14, 16 |

The same three rows in P3.S4 (2026-12-03, standard library not readable), in the columns above:

- go (P3.S4, 2026-12-03): 3 of 3 | 4 | 14,803 | 1,357 | 0.03 | 31 | 144,789 | 12,284 | 19,788 | 5,852,320 | 8.94 | 0 | refused: none tried
- rust (P3.S4, 2026-12-03): 3 of 3 | 5 | 24,016 | 3,089 | 0.06 | 24 | 135,262 | 1,158 | 54,832 | 494,456 | 4.28 | 5 | refused: none tried
- zig (P3.S4, 2026-12-03): 3 of 3 | 7 | 77,141 | 6,261 | 0.14 | 62 | 4,911 (2 measured) | 1,599 (2 measured) | 32,130 | 608,728 | 23.83 | 0 | refused: 1 per run

The Aye row and the other three were measured on different VMs. To place them, this session also
measured two references again (table below): the Aye reference gave 269,152 req/s on `/items/500`
here against 299,086 in P3.S4 (0.90 times) and 12,963 on `/items` against 17,043 (0.76 times); the Go
reference 134,774 against 134,859 (1.00) and 16,826 against 19,872 (0.85). So this VM is no faster
than P3.S4's, and the drop of the Go agents' `/items` (12,284 to 10,629) is within what the VM
moves. Tokens: the Aye agent does not know Aye from training; it reads `aye spec` (about 28 KB) and
runs `aye check`, and that is most of its input tokens. The Go and Rust agents still write from what
they know (no standard library read in six runs); the Zig agents now read theirs.

Per solution (Go, Rust and Zig: P3.S6; Aye: P3.S4):

| Service | Req/s `/items/500` | Req/s `/items` | Peak RSS (KB) | Binary (bytes) | Build (s) | Packages | Errors | Runs (`/items/500`; `/items`) |
|---|---|---|---|---|---|---|---|---|
| aye run 1 | 316,780 | 96,235 | 8,964 | 92,800 | 1.76 | 0 | 0 | 316,780 / 325,242 / 302,300; 95,383 / 96,235 / 97,981 |
| aye run 2 | 338,222 | 18,506 | 8,944 | 92,800 | 1.52 | 0 | 0 | 350,976 / 338,222 / 315,421; 18,837 / 18,475 / 18,506 |
| aye run 3 | 324,598 | 21,078 | 8,920 | 88,704 | 1.46 | 0 | 0 | 293,829 / 326,592 / 324,598; 21,078 / 22,329 / 20,932 |
| go run 1 | 126,714 | 10,629 | 20,004 | 5,810,976 | 12.02 | 0 | 0 | 124,674 / 127,479 / 126,714; 10,167 / 10,629 / 10,975 |
| go run 2 | 126,382 | 10,831 | 21,032 | 5,851,936 | 11.85 | 0 | 0 | 126,382 / 126,972 / 116,533; 10,831 / 11,115 / 10,546 |
| go run 3 | 120,217 | 10,312 | 20,952 | 5,810,976 | 12.42 | 0 | 0 | 120,217 / 120,952 / 119,051; 10,312 / 10,544 / 10,057 |
| rust run 1 | 138,367 | 1,292 | 53,916 | 493,408 | 4.64 | 5 | 0 | 150,492 / 138,367 / 136,476; 1,301 / 1,278 / 1,292 |
| rust run 2 | 133,254 | 979 | 54,376 | 494,336 | 4.48 | 5 | 0 | 131,885 / 140,364 / 133,254; 991 / 969 / 979 |
| rust run 3 | 155,008 | 1,417 | 53,408 | 493,368 | 4.38 | 5 | 0 | 150,186 / 155,343 / 155,008; 1,417 / 1,383 / 1,422 |
| zig run 1 | 159,990 | 10,605 | 18,980 | 629,984 | 27.54 | 0 | 0 | 166,332 / 155,681 / 159,990; 10,581 / 10,605 / 10,719 |
| zig run 2 | 144,545 | 5,968 | 235,288 | 638,488 | 26.81 | 0 | 0 | 140,686 / 147,109 / 144,545; 5,968 / 6,361 / 5,901 |
| zig run 3 | 159,592 | 5,204 | 25,144 | 623,760 | 27.37 | 0 | 0 | 159,592 / 155,691 / 165,707; 5,185 / 5,396 / 5,204 |

Errors: socket errors plus non-2xx responses over the six wrk runs (`compare.sh` does not split
them). Packages of Rust: all three runs wrote HTTP on `std::net` with `serde_json` (5 packages with
its dependencies).

### Table: the reference solutions (written by hand, not by an evaluated agent)

`tests/eval/rest_json/solution.aye`, `solution.go/`, `solution.rust/` (axum, tokio, serde) and
`solution.zig/`, written by hand in P3.S1 and P3.S2 and measured with the same `compare.sh` in P3.S4;
the Aye and Go references were measured again in P3.S6 to compare the two VMs. They show what each
language gives with a deliberate design; they are not agent output and are not part of K2's table
above.

| Service | Req/s `/items/500` | Req/s `/items` | Peak RSS (KB) | Binary (bytes) | Build (s) | Packages | Errors | Runs (`/items/500`; `/items`) |
|---|---|---|---|---|---|---|---|---|
| aye reference | 299,086 | 17,043 | 8,836 | 88,704 | 1.68 | 0 | 0 | 299,086 / 317,817 / 253,231; 20,843 / 17,043 / 16,899 |
| go reference | 134,859 | 19,872 | 18,568 | 5,860,576 | 9.82 | 0 | 0 | 134,859 / 133,480 / 144,956; 19,961 / 19,872 / 18,416 |
| rust reference | 169,248 | 9,297 | 10,944 | 1,451,496 | 13.36 | 48 | 0 | 180,268 / 167,885 / 169,248; 9,306 / 9,297 / 9,079 |
| zig reference | 190,551 | 10,609 | 20,476 | 634,248 | 21.18 | 0 | 0 | 188,217 / 211,379 / 190,551; 10,609 / 10,823 / 10,290 |
| aye reference (P3.S6 VM) | 269,152 | 12,963 | 8,560 | 88,704 | 1.84 | 0 | 0 | 278,720 / 269,152 / 265,241; 12,963 / 13,415 / 12,927 |
| go reference (P3.S6 VM) | 134,774 | 16,826 | 18,232 | 5,860,416 | 10.64 | 0 | 0 | 134,774 / 132,022 / 138,668; 15,818 / 16,826 / 17,161 |

### What the readable standard library changed (P3.S6)

No eval run failed in either session: 9 of 9 passed `check.sh` in P3.S6, and all nine survived the
measurement with 0 errors.

- **Zig: the agents now use 0.17's standard library, and the services are 32 times faster.** Each
  Zig agent ran `zig version`, then searched and read `std/Io/net.zig`, `std/Io.zig`,
  `std/process.zig` and (runs 2, 3) `std/http/Server.zig`, `std/json`, `std/Io/Reader.zig`: 8, 14
  and 16 calls, with Grep's `pub fn` searches more than whole-file reads. All three wrote on
  `std.Io` (`Io.net` listen and accept, an `Io.Group` with `concurrent` per connection, `Io.Mutex`)
  and took the port from `init.minimal.args`, the shape of the reference; runs 1 and 2 use
  `std.http.Server`, run 3 parses HTTP itself. None wrote raw syscalls, none allocates with
  `std.heap.page_allocator` (runs 1 and 2 use `init.gpa`, run 3 `smp_allocator` with an arena per
  request), and none died under wrk (P3.S4's run 3 died of SIGPIPE). `/items/500` went from 4,911
  to 159,592 req/s (the reference: 190,551), `/items` from 1,599 to 5,968 (reference 10,609), peak
  memory from 32,130 to 25,144 KB. The price is in the agent: 18 turns against 7, 118,573 input
  tokens against 77,141, 68 s against 62 s, at the same median cost ($0.14), because the
  standard-library reads replace the output tokens of hand-written syscall code (5,955 against
  6,261). Zig run 2 peaks at 235,288 KB of memory where runs 1 and 3 stay at 18,980 and 25,144; the
  cause is not established here.
- **Go and Rust: nothing in the programs changed.** Neither language's agents read their standard
  library in six runs; they wrote what they know (Go: `net/http` and `encoding/json`; Rust:
  `std::net` with `serde_json`, as two of three P3.S4 runs did). Their service numbers are within
  the VM's difference (`/items/500`: Go 126,382 against 144,789, Rust 138,367 against 135,262).
  Their input tokens rose (Go 14,803 to 27,617, Rust 24,016 to 28,994) with no standard-library
  call: each call now carries the Grep and Glob tool definitions and a longer system prompt
  (a Go run's context is about 8,400 tokens at its second call), and a Go run with one API call
  fewer took 18,163. The split is not measured further here.
- **Rust: `/items` at 979 to 1,417 req/s, against the reference's 9,297.** Unchanged from P3.S4: the
  agents build JSON per request through `serde_json` on a hand-written `std::net` server. Not
  investigated further.
- **Aye run 1 (P3.S4)** met E0006 four times: it wrote `return error.OutOfMemory` (Zig's syntax),
  tried `sed` (refused: only `aye` commands), and fixed it with an edit that declares
  `error Fail { OutOfMemory, Usage }`. Its `/items` is 96,235 req/s because it stores each item
  as finished JSON text, so the list is a concatenation; runs 2 and 3 encode on every request
  (18,506 and 21,078).

What P3.S4 found for Zig, for the record: each agent tried to read `/opt/zig/lib/std/Thread.zig` and
was refused, then wrote on raw Linux syscalls (`std.os.linux`), `std.Thread.spawn` per connection,
an atomic spinlock and `page_allocator`; run 3 died of SIGPIPE under wrk, runs 1 and 2 gave 9,692
and 131 req/s on `/items/500`.

### What the data shows, and what it does not

Three runs per language is a small sample: one more run can move a median, and the pass rate (12 of
12) says nothing about where the languages differ on this task. The Aye row comes from another VM
than the other three; by the references measured on both, P3.S6's VM is 0 to 10 percent slower on
`/items/500`, which does not change any comparison below.

Where Aye is ahead, on the agents' services:

- **Requests per second on `/items/500`**: 324,598, against 159,592 for Zig (2.0 times), 138,367 for
  Rust (2.3 times) and 126,382 for Go (2.6 times). The references agree in direction: Aye 299,086,
  Zig 190,551, Rust 169,248, Go 134,859.
- **Peak memory**: 8,944 KB, against 20,952 (Go), 25,144 (Zig) and 53,916 (Rust). References:
  8,836 against 10,944 (Rust), 18,568 (Go), 20,476 (Zig).
- **Binary size**: 92,800 bytes, against 493,408 (Rust, 5.3 times), 629,984 (Zig, 6.8 times) and
  5,810,976 (Go, 63 times).
- **Clean build**: 1.52 s, against 4.48 (Rust), 12.02 (Go) and 27.37 (Zig). With the reference's 48
  crates Rust takes 13.36 s.
- **Distance from the reference**: the Aye agents' services are at or above their reference
  (324,598 against 299,086 on `/items/500`), the Go agents' near theirs (126,382 against 134,774 on
  the same VM). With its standard library readable, the Zig agents' services came close to the
  reference on `/items/500` (159,592 against 190,551) but stay at about half on `/items` (5,968
  against 10,609); the Rust agents' stay 7 times below theirs on `/items` (1,292 against 9,297).

Where Aye is behind:

- **Agent cost**: median 169,836 input tokens and $0.17 per run, against 27,617 and $0.03 for Go
  (6 times the tokens, about 5 times the cost), 28,994 and $0.06 for Rust, 118,573 and $0.14 for
  Zig. Turns: 11 against 4 (Go), 5 (Rust) and now 18 (Zig). The cause is that the agent learns Aye
  from `aye spec` in each run; Go and Rust learned theirs in training, and Zig's agents, whose
  training predates 0.17, now pay for reading the standard library instead.
- **Wall time**: 31 s, against 12 (Go) and 25 (Rust); Zig takes 68.
- **`/items` (encoding 1,000 items)**: on the references, Go is ahead, 19,872 against Aye's 17,043
  (16,826 against 12,963 on P3.S6's VM). Among the agents' services Aye's median (21,078) is ahead
  of Go's (10,629), but Aye's lead there depends on the design each agent chose.

What it does not show: one small in-memory service on two VMs with the client on the same cores
(see Caveats); one model; nothing about larger programs, maintenance, or code that changes existing
Aye code. The Rust agent numbers measure the programs those agents wrote (JSON values per request),
not what the language can do, which the reference table shows.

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

- **Two VMs.** The Aye row comes from one cloud VM (4 cores, Firecracker, Ubuntu 24.04) in one
  session (P3.S4), the Go, Rust and Zig rows from another (P3.S6); the references measured on both
  place them. Other sessions get other CPUs and other neighbours: `docs/aye-bench.md` saw Go's hello
  server at 68k on one VM and 126k on another. Compare rows measured in one session, or placed by
  references measured in both.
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

## The media domain (K2, `thumb`)

The task is `tests/eval/thumb`: `thumb IN OUT MAXSIDE` reads a JPEG or PNG, turns a JPEG upright by
its EXIF orientation, resizes it so its longer side is MAXSIDE and writes JPEG (quality 85) or PNG
(decision 7 of `docs/decisions.md`, "The image package (P5)"). Each language's program is written by
a fresh agent and judged by `tests/eval/thumb/check.sh`. Results come with P5.S11; this section is the
method only.

### Method

One command measures one program, or the incumbent tool:

```
scripts/bench/compare.sh thumb <aye|go|rust|zig> <dir>
scripts/bench/compare.sh thumb vips -
```

The task argument comes first; without it the task is `rest_json` and the server method above holds
unchanged. Progress goes to stderr and one line of JSON to stdout. Steps:

1. **Packages and build.** As for the server (steps 1 and 2 above), with the same build lines: Aye
   in fast mode (`aye build --mode fast`), the others optimized (`go build`, `cargo build
   --release`, `zig build-exe -O ReleaseFast`); Zig's line also links the C libraries of the task's
   `zig.flags` (`-lc -lturbojpeg -lpng16 -lz`), which `tests/eval/build.sh` reads through
   `EVAL_TASK`, as `check.sh` sets it. `build` in the JSON is the build line, `mode` is `fast`,
   `optimized` or `n/a (a tool)`. `libvips` is measured as `vipsthumbnail IN -s 256 -o OUT[Q=85]`
   (what a user reaches for): no build (`build_s` 0, `packages` 0).
2. **Inputs.** `tests/eval/thumb/make-inputs.sh` writes the inputs and references once per run of
   the script into a temporary directory. Measured are the good inputs at MAXSIDE 256 (the lines of
   `ref/sizes.txt` with 256): `photo.jpg` 4000x3000, `prog.jpg` (progressive), `portrait.jpg`
   3000x4000 4:4:4, `gray.jpg`, `odd.jpg` 1001x777, `turned.jpg` (EXIF orientation 6), `shot.png`
   2560x1600 RGBA, `small.png` 120x90 (enlarged), `gray.png`. The bad inputs and `small.png` to 512
   are `check.sh`'s, not timed.
3. **Five timed passes.** Each pass runs the program once on every input, one run at a time, with
   nothing else running. A small C helper (built by the script) forks and execs each run and reads
   its wall time (monotonic clock, fork to `wait4`) and its peak resident set (`ru_maxrss` of
   `wait4`); the helper, not Python, is the parent, so the measuring process's own memory does not
   count. `wall_s` is the median over the five passes of the summed wall time of a pass, and
   `runs_wall_s` the five sums. Per input, `inputs.<name>.wall_s` is its median and
   `peak_rss_kb` its maximum over the passes; `peak_rss_jpeg_kb` and `peak_rss_png_kb` are the
   maxima over the `.jpg` and over the `.png` inputs.
4. **Outputs.** The outputs of the last pass: `out_bytes` per input and summed per format
   (`out_bytes_jpeg`, `out_bytes_png`), and `check`: `ok`, or what failed, by `check.sh`'s rules
   (exit 0, the exact size, then `tests/eval/thumb/compare.sh` against the lanczos3 reference within
   `check.sh`'s `TOL_MEAN` and `TOL_MAX`; an added opaque alpha band is left out). A program that
   fails an input still gets its line: `passed` counts the inputs that are `ok`, `failed` names the
   others, and its times still include them. A fast program that writes a wrong picture shows here.
5. **Binary.** `binary_bytes` is the executable after `strip`; `libs` the shared libraries `ldd`
   lists beyond glibc's own (`libc`, `libm`, `libpthread`, `libdl`, `librt`, `libutil`,
   `libresolv`, the loader): the Aye program links `libturbojpeg`, Zig's links `libturbojpeg`,
   `libpng16` and `libz`, Go's is static, Rust's needs `libgcc_s`. For `vips` they are those of
   `vipsthumbnail` (libvips and its dependencies); `binary_bytes` is then only the small
   `vipsthumbnail` executable, and the size of libvips is the installed size of the
   `libvips42t64` package (`dpkg-query -W -f '${Installed-Size}' libvips42t64`, in KiB).
   `cores` is `nproc` of the machine.

The JSON line has `task`, `lang`, `build`, `mode`, `wall_s`, `runs_wall_s`, `inputs`,
`peak_rss_jpeg_kb`, `peak_rss_png_kb`, `out_bytes_jpeg`, `out_bytes_png`, `passed`, `failed`,
`binary_bytes`, `libs`, `build_s`, `packages` and `cores`. Tools: `vips`, `vipsheader` and
`vipsthumbnail` from `libvips-tools` (8.15.1 on Ubuntu 24.04), `cc` for the helper, installed by
`scripts/setup-ubuntu.sh`.
