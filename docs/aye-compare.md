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
a fresh agent and judged by `tests/eval/thumb/check.sh`. Two rounds of results follow the method: the
first (P5.S11) and the second (P5.S11c, after the kit changed in P5.S11b).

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
   2560x1600 RGBA, `small.png` 120x90 (enlarged), `gray.png`, and from the second round on `wide.jpg`
   1000x501 (added in P5.S11b). The bad inputs and `small.png` to 512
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

### First round: results (2026-12-04, P5.S11)

Twelve agent runs, three per language, each once and none rerun:
`python3 scripts/eval.py --lang <lang> --runs 3 --jobs 3 --timeout 480 --keep --tasks thumb` for
`aye`, `go`, `rust` and `zig` (model `sonnet`, at most 30 turns; their rows are in
`docs/aye-eval.md`; transcripts `target/eval/20261204-025023/` aye, `-025126/` go, `-025233/`
rust, `-025442/` zig, not in git). Then, in the same session, one at a time with nothing else
running: `scripts/bench/compare.sh thumb <lang> <dir>` on each of the twelve work directories (all
twelve build), `compare.sh thumb vips -`, and the four reference solutions. Aye compiler and kit:
`kit-image` at `c810175`. The 12 runs cost 1.75 USD; a probe before them (can a Zig agent read
`/usr/include`?) cost 0.02 USD and changed `tests/eval/thumb/readable.zig` (commit `c810175`).

#### Table: the agents' programs (K2, media domain)

Passes: runs that pass the whole of `check.sh` (14 cases). Good inputs: runs whose nine good inputs
at 256 all pass (by `check.sh` in the eval, and again by `compare.sh` on its own outputs); a run
that fails only the rule that a truncated JPEG is an error is counted here, and its speed and memory
are valid. Turns, input tokens and cost: medians of the three runs. The other columns: medians over
the runs whose good inputs pass (here all twelve) of `compare.sh`'s numbers; wall is the median of
five passes over the nine inputs, peaks in KB, output bytes of the nine outputs summed per format.

| Lang | Passes | Good inputs | Turns | Input tokens | Cost (USD) | Wall of the set (s) | JPEG peak (KB) | PNG peak (KB) | Stripped (bytes) | Libraries beyond libc | Build (s) | Packages | JPEG out (bytes) | PNG out (bytes) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aye | 3 of 3 | 3 of 3 | 10 | 187,341 | 0.16 | 1.302 | 123,292 | 62,808 | 96,672 | libturbojpeg | 1.69 | 0 | 49,115 | 230,684 |
| go | 3 of 3 | 3 of 3 | 5 | 47,533 | 0.09 | 2.354 | 135,568 | 60,176 | 2,115,736 | none | 4.32 | 3 | 50,127 | 173,342 |
| rust | 2 of 3 | 3 of 3 | 6 | 44,489 | 0.07 | 1.013 | 101,648 | 56,100 | 1,065,984 | libgcc_s | 15.17 | 20 | 72,089 | 238,674 |
| zig | 3 of 3 | 3 of 3 | 13 | 119,078 | 0.25 | 1.016 | 87,080 | 39,744 | 21,896 | libpng16, libturbojpeg, libz | 4.30 | 0 | 50,471 | 167,600 |
| libvips | n/a (a tool) | 9 of 9 inputs | n/a (a tool) | n/a (a tool) | n/a (a tool) | 0.686 | 77,292 | 46,788 | 23,896 (+ libvips 3,228 KiB) | 103 (libvips and its dependencies) | n/a (a tool) | n/a (a tool) | 50,947 | 276,302 |

Per program (wall: median of the five passes, then the five; every program passed 9 of 9 good
inputs in `compare.sh`):

| Program | Wall (s) | JPEG peak (KB) | PNG peak (KB) | Stripped (bytes) | Libraries beyond libc | Build (s) | Packages | JPEG out | PNG out | Good inputs | Passes (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| aye run 1 | 1.302 | 123,292 | 62,808 | 100,776 | libturbojpeg | 1.69 | 0 | 49,115 | 230,684 | 9 of 9 | 1.436 / 1.302 / 1.237 / 1.366 / 1.300 |
| aye run 2 | 0.724 | 39,640 | 62,788 | 92,576 | libturbojpeg | 1.81 | 0 | 48,987 | 230,684 | 9 of 9 | 0.749 / 0.724 / 0.724 / 0.694 / 0.731 |
| aye run 3 | 1.463 | 123,336 | 62,812 | 96,672 | libturbojpeg | 1.48 | 0 | 49,115 | 230,684 | 9 of 9 | 1.471 / 1.301 / 1.532 / 1.394 / 1.463 |
| go run 1 | 1.846 | 118,220 | 49,712 | 2,115,736 | none | 4.74 | 3 | 50,050 | 170,306 | 9 of 9 | 1.845 / 1.967 / 1.831 / 1.846 / 1.937 |
| go run 2 | 2.417 | 135,568 | 60,176 | 2,033,720 | none | 4.32 | 0 | 50,321 | 173,342 | 9 of 9 | 2.542 / 2.425 / 2.417 / 2.369 / 2.402 |
| go run 3 | 2.354 | 141,172 | 65,012 | 2,119,800 | none | 4.21 | 3 | 50,127 | 182,005 | 9 of 9 | 2.442 / 2.318 / 2.437 / 2.323 / 2.354 |
| rust run 1 | 0.989 | 101,512 | 56,088 | 1,065,984 | libgcc_s | 14.44 | 20 | 72,089 | 238,674 | 9 of 9 | 0.949 / 0.996 / 0.989 / 1.039 / 0.974 |
| rust run 2 | 1.298 | 124,440 | 72,124 | 1,018,992 | libgcc_s | 15.17 | 20 | 72,089 | 238,674 | 9 of 9 | 1.298 / 1.334 / 1.270 / 1.286 / 1.304 |
| rust run 3 | 1.013 | 101,648 | 56,100 | 1,070,120 | libgcc_s | 15.82 | 20 | 72,089 | 238,674 | 9 of 9 | 1.032 / 1.003 / 1.130 / 0.991 / 1.013 |
| zig run 1 | 1.016 | 87,080 | 39,564 | 18,744 | libpng16, libturbojpeg, libz | 4.8 | 0 | 50,470 | 167,601 | 9 of 9 | 1.016 / 1.063 / 1.118 / 1.002 / 0.988 |
| zig run 2 | 0.947 | 75,316 | 39,992 | 24,808 | libpng16, libturbojpeg, libz | 4.08 | 0 | 50,478 | 167,511 | 9 of 9 | 0.947 / 0.904 / 0.968 / 0.905 / 0.953 |
| zig run 3 | 1.074 | 89,216 | 39,744 | 21,896 | libpng16, libturbojpeg, libz | 4.3 | 0 | 50,471 | 167,600 | 9 of 9 | 0.974 / 1.100 / 1.074 / 1.088 / 1.043 |
| libvips (`vipsthumbnail`) | 0.686 | 77,292 | 46,788 | 23,896 | 103 (libvips and its dependencies) | 0.0 | 0 | 50,947 | 276,302 | 9 of 9 | 0.685 / 0.686 / 0.684 / 0.689 / 0.744 |

#### Table: the reference solutions (written by hand, not by an evaluated agent)

The four `tests/eval/thumb/solution.<lang>` of P5.S8 and P5.S9, measured in the same session.

| Program | Wall (s) | JPEG peak (KB) | PNG peak (KB) | Stripped (bytes) | Libraries beyond libc | Build (s) | Packages | JPEG out | PNG out | Good inputs | Passes (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| aye reference | 0.727 | 39,680 | 62,804 | 96,672 | libturbojpeg | 1.66 | 0 | 48,987 | 230,684 | 9 of 9 | 0.743 / 0.724 / 0.727 / 0.703 / 0.732 |
| go reference | 2.045 | 118,192 | 49,840 | 2,120,472 | none | 4.75 | 2 | 49,624 | 176,046 | 9 of 9 | 2.110 / 1.954 / 2.062 / 1.986 / 2.045 |
| rust reference | 1.117 | 89,880 | 40,164 | 1,090,792 | libgcc_s | 13.98 | 20 | 71,026 | 178,123 | 9 of 9 | 1.091 / 1.091 / 1.117 / 1.149 / 1.143 |
| zig reference | 0.499 | 41,100 | 40,260 | 531,656 | libpng16, libturbojpeg, libz | 16.65 | 0 | 49,949 | 153,589 | 9 of 9 | 0.553 / 0.493 / 0.489 / 0.499 / 0.499 |

#### Decision 6's expected peak against the measured one

Decision 6 expected the Aye program to peak at about 10 MB on the baseline JPEGs, 41 MB on the
progressive one and 63 MB on the 2560x1600 PNG, with `decodeScaled`. Measured (KB):

| Aye program | decode call | `photo.jpg` (baseline) | `portrait.jpg` (baseline 4:4:4) | `prog.jpg` (progressive) | `shot.png` |
|---|---|---|---|---|---|
| expected (decision 6) | `decodeScaled` | about 10,000 | about 10,000 | about 41,000 | about 63,000 |
| reference | `decodeScaled` | 8,976 | 14,392 | 39,680 | 62,804 |
| agent run 2 | `decodeScaled` | 8,972 | 14,392 | 39,640 | 62,788 |
| agent run 1 | `decode` | 104,496 | 123,292 | 103,620 | 62,808 |
| agent run 3 | `decode` | 104,504 | 123,336 | 103,668 | 62,812 |

The expectation holds where the low-memory path is taken (`portrait.jpg`, 4:4:4, is 14 MB, not
10). One Aye agent of three took it. With `decode`, the JPEG peak is 11.6 times higher on
`photo.jpg` and 2.6 times higher on `prog.jpg`. The PNG peak is the same whichever call: the PNG is
decoded whole in both.

#### What the numbers show

- **Correct programs: all languages wrote one.** Aye 3 of 3, Go 3 of 3, Zig 3 of 3, Rust 2 of 3.
  All twelve runs pass the nine good inputs. The one failure is Rust run 3's `cut.jpg`: the
  `image` crate decodes a truncated JPEG with no error.
- **Aye is behind Rust and Zig on speed, because two of three Aye agents called `decode`.** Median
  wall of the set: Aye 1.302 s, Rust 1.013 s, Zig 1.016 s. Aye is 28% slower than both, and 45%
  faster than Go (2.354 s). The Aye run that called `decodeScaled` (run 2) took 0.724 s: the fastest
  agent program, 24% below the fastest Zig run (0.947 s), and 6% from `vipsthumbnail` (0.686 s;
  noise). Runs 1 and 3 (`decode`) took 1.302 s and 1.463 s.
- **Aye's JPEG peak is the second largest, for the same reason.** Medians: Go 135,568 KB, Aye
  123,292, Rust 101,648, Zig 87,080, libvips 77,292. Run 2's 39,640 KB is the smallest JPEG peak of
  all sixteen programs, below the Zig reference's 41,100 and half of libvips's. No Zig agent used
  TurboJPEG's scaled decode, which the Zig reference uses (agents 75,316 to 89,216 KB, reference
  41,100). Go's `image/jpeg` and Rust's `image` have no scaled decode.
- **Aye's PNG peak is the largest in every Aye run: 62,808 KB.** Zig's is 39,744 (Aye +58%) and
  libvips's 46,788 (+34%). Rust's 56,100 (+12%) and Go's 60,176 (+4%) are within noise. It is the
  kit's whole-image `decodePng` (decision 6 expected 63 MB). The agent cannot avoid it.
- **Aye writes 33% to 38% more PNG bytes than Go and Zig.** Aye 230,684 against Zig 167,600 and Go
  173,342. It is dweller's fixed-Huffman encoder, the same in all three runs and in the reference.
  The Rust agents wrote more (238,674): they wrote the gray input as color (`gray.png` 71,413 bytes,
  23,994 in the Rust reference). libvips wrote the most (276,302). JPEG bytes are about 50 KB for
  every program except Rust's (72,089, +47%: the `image` crate's encoder at quality 85).
- **Aye's binary is small and builds fastest.** It is 96,672 bytes stripped, linking only
  libturbojpeg, and builds in 1.69 s. The Zig agents' programs are smaller (21,896): every codec is
  in the three C libraries they link. Go's are 2.1 MB, Rust's 1.07 MB with 20 crates; Rust builds in
  15.17 s, Go and Zig in about 4.3 s.
- **An Aye run costs twice a Go or Rust run, and less than a Zig run.** Medians: Aye 0.16 USD, 10
  turns, 187,341 input tokens; Go 0.09 USD, 5 turns, 47,533; Rust 0.07, 6, 44,489; Zig 0.25, 13,
  119,078. Aye's input tokens are four times Go's: every Aye run read `aye spec` and two to four
  `aye doc` or `aye spec` pages before writing (P3.S7's finding, unchanged).
- **The EXIF fix of cdd8d7e worked.** None of the three Aye runs wrote EXIF code; all passed
  `turned.jpg`. The P5.S9b pilot, before the fix, wrote 110 lines of EXIF code and failed. Go and
  Zig agents wrote EXIF parsing by hand in all six runs and got it right; Rust used the crate's
  `orientation()` and `apply_orientation`.

#### What they do not show

- **Whether one Aye agent in three taking `decodeScaled` is the rate.** Three runs cannot say. The
  Aye row's speed and JPEG memory turn on this one choice (0.724 s and 39,640 KB against 1.3 s and
  123 MB). With three runs the median is the `decode` program.
- **Differences under about 10%; on this VM, even under 20% within one Aye run.** P5.S10 measured 5%
  to 8.5% between passes. Here the spread of the five passes ((max-min)/min) was 16.1% and 17.8% for
  Aye runs 1 and 3, 13% to 14% for two Zig runs, Rust run 3 and the Zig reference, and 5% to 9.5%
  for the rest. So 28% (Aye against Rust and Zig) is a lead; Aye's PNG peak against Go's (4%) and
  Rust's (12%) is not called one. Memory and bytes vary far less than time (bytes are exact).
- **Picture quality beyond the check.** Every output is within `check.sh`'s tolerance of the
  lanczos3 reference. No program was compared on sharpness or ringing. The kit's filter is a
  triangle; the Zig and Go-2 agents wrote Lanczos-3 by hand; Go 1 and 3 used `x/image/draw`'s
  CatmullRom; Rust used `image`'s Lanczos3.
- **That the agents tested their programs.** No agent had a sample image (the prompt gives none,
  and none had a tool to make one). Each ran only the missing-file example, or nothing. A failure
  that only shows on a picture is found by the check alone.
- **Larger or other inputs.** Nine inputs at 256. `fit` on a `decodeScaled` image can differ from
  `fit` on the full size by one pixel. For example, 1000x501 to 256 gives 256x128 at full size and
  256x129 after a 1/2 decode, because the kit rounds a scaled side up. The Aye reference and run 2 do
  this. No input of the check hits it (4000x3000, 3000x4000, 1001x777 and the turned 3000x4000 give
  the same size both ways). Aye run 3 avoided `decodeScaled` for exactly this reason (below).

#### Runs that failed a case

- **rust run 3:** `FAIL cut.jpg: exit 0 (want 1)` (the other 13 cases ok). The program decodes with
  `image` 0.25.10's `ImageReader`, which returns the truncated JPEG with the lost part gray and no
  error. Runs 1 and 2 (and the reference) check for the EOI marker (`FF D9`) before decoding; run 3
  did not. Its closing message claims "a ... truncated ... input prints one line on stderr": it
  assumed the crate rejects truncation. It ran no image to see otherwise.

#### The three Aye runs, from their transcripts

| | run 1 | run 2 | run 3 |
|---|---|---|---|
| Result | pass, 9 turns, 0.16 USD | pass, 10 turns, 0.15 USD | pass, 14 turns, 0.16 USD |
| Shell commands, in order | `aye spec`; `aye doc --signatures image`; `aye spec std.fs`; `aye doc --signatures std.os std.text std.path`; `cat > main.aye <<EOF` (refused: only `aye` commands); `aye check main.aye` (ok); `aye run main.aye -- missing.jpg out.jpg 256` (exit 1, as wanted) | `aye spec`; `aye doc --signatures image`; `aye doc --signatures std.fs std.os std.mem`; `aye doc --signatures std.heap std.text`; `aye check main.aye` (ok); `aye run main.aye -- missing.jpg out.jpg 256` | `aye spec`; `aye doc --signatures image`; `aye spec std.fs`; `aye spec std.os`; `aye doc --signatures std.text`; `aye check main.aye` (E0045, E0006); `aye check main.aye` (ok); `aye check main.aye` (ok); `aye run main.aye -- missing.jpg out.jpg 256` |
| Program | 110 lines | 164 lines | 129 lines |
| Kit functions | `decode`, `fit`, `resize`, `convert` (twice), `encodeJpeg`, `encodePng` | `sniff`, `decodeScaled`, `fit`, `resize`, `convert`, `encodeJpeg`, `encodePng` | `sniff`, `decode`, `fit`, `resize`, `convert`, `encodeJpeg`, `encodePng` |
| `decode` or `decodeScaled` | `decode` | `decodeScaled(alloc, data, side)` | `decode` (it first wrote `decodeScaled`, then changed it in its last edit) |
| Own EXIF handling | none | none | none (its summary: "the `image` library, which applies EXIF orientation") |
| Alpha | scans every 4th byte of the Rgba pixels; opaque: `convert` to Rgb | the same | the same (`hasAlpha`, checking `layout` first) |
| Compiler errors | none | none | E0045 `var line: [256]u8 = [_]u8{0, ..}` (Zig's `[_]` in a repeat literal, which needs its length; the unused line was deleted); E0006 `defer if conv \|*cv\| { cv.deinit(alloc) }` (a pointer capture `\|*v\|`, which Aye does not have; rewritten without the optional) |
| Guessed wrong about the kit | nothing seen | nothing seen | nothing wrong. It dropped `decodeScaled` because "the rounded size comes from the original dimensions", which is right (above): the API has no way to get the full size before the scaled decode. |

All three read `aye doc --signatures image` as their second command. None read the kit's source.

#### The three Zig runs: how they got their C declarations

The probe before the runs found that a `Read(//usr/include/turbojpeg.h)` rule is refused under
`--restricted`. `readable.zig` now lists `/usr/include`, added with `--add-dir` (commit `c810175`).
All three agents then read the headers with Grep, which counts as a std read.

- **run 1** (13 turns, 2 std reads): it first wrote `@cImport` (not in Zig 0.17.1: "invalid builtin
  function"), with one Grep of `turbojpeg.h` before. After the error it ran one Grep of `png.h` (the
  `png_image` struct and its four functions) and wrote 20 `extern` declarations. Two header reads;
  the turbojpeg declarations follow its one Grep. It passed.
- **run 2** (7 turns, 3 std reads): one Grep of `turbojpeg.h`, one of `png.h`, one of
  `std/start.zig`, then `extern` declarations from the start; it built the first time. Two header
  reads. It passed.
- **run 3** (14 turns, 6 std reads): three reads of the std (`process.zig`, `process/Args.zig`),
  one Grep of `png.h`, then `@cImport`, which failed. Then one Grep and one Read of `png.h`'s
  `png_image` struct and 21 `extern` declarations. It wrote the turbojpeg ones from memory (no
  read of `turbojpeg.h`). Three header reads. It passed.

No failure comes from the declarations: all three pass every case. Two of three first tried
`@cImport`, which cost one build each. The footer does not say Zig 0.17 has none.

#### Caveats

- Three runs per language. One choice (`decodeScaled` or not) moves Aye's row by 1.8 times in
  time and 3 times in JPEG memory.
- One VM, 4 shared cores. The passes of one program varied by up to 17.8% here (above).
- The task asks for EXIF orientation. The kit and Rust's `image` crate do it for the caller (the
  crate with two calls). The Go and Zig programs parse EXIF by hand (all six did).
- The rule that a truncated JPEG is an error is stricter than the Rust `image` crate and libvips:
  both decode a truncated JPEG and fill the rest. `compare.sh` runs only the good inputs, so the
  libvips row is not judged on it. A run that fails only this rule is in the "good inputs" column.
- The Aye program links libturbojpeg dynamically, for JPEG encode only. JPEG and PNG decode, resize
  and PNG encode are the kit's Aye code. The Zig programs link libturbojpeg, libpng and zlib for all
  four codecs; Go's and Rust's are their own code, linked statically.
- libvips's size: `vipsthumbnail` is 23,896 bytes. The library is the `libvips42t64` package,
  3,228 KiB installed (8.15.1, `dpkg-query`), with 103 shared libraries in its `ldd`.
- **One Aye pilot run came before these runs and is not counted.** In P5.S9b (`5c1b223`) one Aye
  run failed `turned.jpg`: the doc line of `decode` did not say that EXIF is applied, so it turned
  the picture a second time. The doc line was then corrected (`cdd8d7e`), and the three measured
  runs are after that correction.
- The probe and fix of `readable.zig` (`c810175`) came before the Zig runs. No Zig run was made
  without it.
- `--lang rust` first stopped with "no std source ... (rustup component add rust-src)": this
  container's rustup predates the setup, which adds rust-src only when it installs rustup. It was
  added before the Rust runs. No agent had started.

### Second round (after P5.S11b)

**What changed between the rounds, and why.** The first round found that two of three Aye agents
called the heavy `decode` (1.3 s and 123 MB on the JPEGs, against 0.72 s and 40 MB with
`decodeScaled`), and that the light path had an off-by-one the API could not avoid: `fit` of a
`decodeScaled` image can be one pixel off `fit` of the full size, and the kit gave no way to read
the full size first. P5.S11b (commit `9be90a9`) then added two functions to the kit,
`dimensions(data)` (the full size from the header, no allocation) and `thumbnail(alloc, data,
max_side)` (the scaled decode, the exact size and the tightest of Gray, Rgb and Rgba in one call),
and rewrote the first doc lines of `decode` ("For a thumbnail use `thumbnail`, far lighter") and
`decodeScaled` ("the result is not the full size ... or call `thumbnail`, which does both"). It
added a tenth good input to the check, `wide.jpg` 1000x501 (256x128 at full size, 256x129 after a
1/2 decode), which the old Aye reference failed; and `scripts/setup-ubuntu.sh` now adds rust-src to
a rustup that was already there. The same model (`sonnet`, at most 30 turns), the same prompts and
the same method were used: the same four `eval.py` commands, then `compare.sh` on every work
directory, on the four references and on `vips`, in one session, one at a time. The first round's
programs could not be checked against `wide.jpg`: their work directories are gone. So the rounds
differ by one input for every language (check: 15 cases, not 14; `compare.sh`: 10 good inputs, not
9), as well as by the kit for Aye.

#### Results (2026-12-04, P5.S11c)

Twelve agent runs, three per language, each once and none rerun (transcripts
`target/eval/20261204-035905/` aye, `-035956/` go, `-040102/` rust, `-040300/` zig, not in git;
rows in `docs/aye-eval.md`). Then `compare.sh thumb` on the twelve work directories (all twelve
build), on the four references and `compare.sh thumb vips -`, one at a time, nothing else running;
none failed. Aye compiler and kit: `kit-image` at `9be90a9`. The 12 runs cost 2.02 USD (aye 0.45,
go 0.29, rust 0.39, zig 0.89).

One thing went wrong before the runs and was fixed by hand: `sudo sh scripts/setup-ubuntu.sh` did
not see the container's `/root/.cargo/bin` rustup (sudo's PATH lacks it), so it installed a second
rustup under `/usr/local` with rust-src and left the shell's rustup without it. `rustup component add
rust-src` was run before any agent started.

#### Table: the agents' programs (K2, media domain, second round)

Columns as in the first round; now 15 cases in `check.sh` and ten good inputs. Medians over the
runs whose good inputs pass (all twelve again).

| Lang | Passes | Good inputs | Turns | Input tokens | Cost (USD) | Wall of the set (s) | JPEG peak (KB) | PNG peak (KB) | Stripped (bytes) | Libraries beyond libc | Build (s) | Packages | JPEG out (bytes) | PNG out (bytes) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aye | 3 of 3 | 3 of 3 | 12 | 211,076 | 0.15 | 0.759 | 39,644 | 62,608 | 96,672 | libturbojpeg | 1.85 | 0 | 52,508 | 213,310 |
| go | 3 of 3 | 3 of 3 | 5 | 47,622 | 0.09 | 1.990 | 140,980 | 65,076 | 2,119,800 | none | 4.46 | 3 | 54,296 | 182,836 |
| rust | 2 of 3 | 3 of 3 | 6 | 47,458 | 0.11 | 1.327 | 195,764 | 104,340 | 1,097,728 | libgcc_s | 14.74 | 20 | 77,767 | 225,680 |
| zig | 3 of 3 | 3 of 3 | 18 | 218,152 | 0.32 | 0.747 | 86,912 | 39,512 | 15,016 | libpng16, libturbojpeg, libz | 4.35 | 0 | 53,110 | 153,654 |
| libvips | n/a (a tool) | 10 of 10 inputs | n/a (a tool) | n/a (a tool) | n/a (a tool) | 0.728 | 76,304 | 46,780 | 23,896 (+ libvips 3,228 KiB) | 103 (libvips and its dependencies) | n/a (a tool) | n/a (a tool) | 55,375 | 276,302 |

Per program (wall: median of the five passes, then the five; every program passed 10 of 10 good
inputs in `compare.sh`):

| Program | Wall (s) | JPEG peak (KB) | PNG peak (KB) | Stripped (bytes) | Libraries beyond libc | Build (s) | Packages | JPEG out | PNG out | Good inputs | Passes (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| aye run 1 | 0.759 | 39,644 | 62,576 | 96,664 | libturbojpeg | 1.74 | 0 | 52,508 | 213,310 | 10 of 10 | 0.764 / 0.771 / 0.716 / 0.725 / 0.759 |
| aye run 2 | 0.749 | 39,748 | 62,608 | 96,672 | libturbojpeg | 1.85 | 0 | 52,508 | 213,310 | 10 of 10 | 0.760 / 0.736 / 0.711 / 0.749 / 0.757 |
| aye run 3 | 0.782 | 39,644 | 62,696 | 96,672 | libturbojpeg | 1.89 | 0 | 52,508 | 213,310 | 10 of 10 | 0.789 / 0.813 / 0.782 / 0.741 / 0.755 |
| go run 1 | 2.427 | 141,124 | 65,068 | 2,107,576 | none | 4.34 | 3 | 54,296 | 170,306 | 10 of 10 | 2.362 / 2.447 / 2.427 / 2.365 / 2.445 |
| go run 2 | 1.865 | 140,724 | 65,076 | 2,119,896 | none | 4.46 | 3 | 54,296 | 182,836 | 10 of 10 | 1.824 / 1.859 / 1.865 / 1.881 / 1.893 |
| go run 3 | 1.990 | 140,980 | 65,332 | 2,119,800 | none | 4.68 | 3 | 54,296 | 182,836 | 10 of 10 | 1.990 / 1.869 / 2.026 / 1.974 / 2.021 |
| rust run 1 | 1.327 | 195,764 | 136,692 | 1,129,304 | libgcc_s | 14.74 | 20 | 77,767 | 225,680 | 10 of 10 | 1.337 / 1.405 / 1.327 / 1.305 / 1.289 |
| rust run 2 | 1.390 | 254,300 | 104,340 | 1,097,728 | libgcc_s | 6.51 | 19 | 55,008 | 174,719 | 10 of 10 | 1.401 / 1.390 / 1.409 / 1.364 / 1.373 |
| rust run 3 | 1.021 | 89,528 | 49,484 | 1,058,344 | libgcc_s | 15.22 | 20 | 77,767 | 238,674 | 10 of 10 | 1.032 / 1.079 / 1.010 / 1.007 / 1.021 |
| zig run 1 | 0.747 | 86,884 | 39,336 | 14,968 | libpng16, libturbojpeg, libz | 4.35 | 0 | 53,110 | 153,654 | 10 of 10 | 0.724 / 0.722 / 0.747 / 0.785 / 0.794 |
| zig run 2 | 0.725 | 87,020 | 39,776 | 15,016 | libpng16, libturbojpeg, libz | 4.4 | 0 | 53,110 | 153,647 | 10 of 10 | 0.725 / 0.719 / 0.750 / 0.715 / 0.729 |
| zig run 3 | 0.973 | 86,912 | 39,512 | 25,592 | libpng16, libturbojpeg, libz | 4.24 | 0 | 54,698 | 167,601 | 10 of 10 | 0.968 / 0.973 / 1.029 / 1.095 / 0.973 |
| libvips (`vipsthumbnail`) | 0.728 | 76,304 | 46,780 | 23,896 | 103 (libvips and its dependencies) | 0.0 | 0 | 55,375 | 276,302 | 10 of 10 | 0.758 / 0.694 / 0.749 / 0.716 / 0.728 |

#### Table: the reference solutions, second round (written by hand, not by an evaluated agent)

The four `tests/eval/thumb/solution.<lang>` at `9be90a9` (the Aye one calls `thumbnail` since
P5.S11b; the others are unchanged), measured in the same session.

| Program | Wall (s) | JPEG peak (KB) | PNG peak (KB) | Stripped (bytes) | Libraries beyond libc | Build (s) | Packages | JPEG out | PNG out | Good inputs | Passes (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| aye reference | 0.736 | 39,640 | 62,588 | 96,672 | libturbojpeg | 1.64 | 0 | 52,508 | 213,310 | 10 of 10 | 0.736 / 0.735 / 0.731 / 0.772 / 0.738 |
| go reference | 1.811 | 118,284 | 50,032 | 2,120,472 | none | 4.61 | 2 | 53,775 | 176,046 | 10 of 10 | 1.794 / 1.876 / 1.811 / 1.788 / 1.940 |
| rust reference | 1.076 | 89,848 | 40,224 | 1,090,792 | libgcc_s | 14.88 | 20 | 76,704 | 178,123 | 10 of 10 | 1.079 / 1.090 / 1.076 / 1.056 / 1.042 |
| zig reference | 0.467 | 41,084 | 40,260 | 531,656 | libpng16, libturbojpeg, libz | 16.64 | 0 | 54,232 | 153,589 | 10 of 10 | 0.460 / 0.467 / 0.479 / 0.464 / 0.472 |

**2026-12-04, P5.S12b, Aye reference on arm64 macOS.** The time for
the ten-image set went from **0.5853 s to 0.5051 s** with the reduced
JPEG IDCT. The median for `photo.jpg` fell from 96.5 to 74.7 ms and
for `portrait.jpg` from 145.1 to 108.0 ms. Each build passed 10 of 10
output checks. The five set times before the change were 2.3059,
0.5815, 0.6043, 0.5844 and 0.5853 s. Afterward they were 2.3921,
0.4871, 0.4841, 0.5412 and 0.5051 s. Both measured programs were the
handwritten Aye reference. The workload, order and output checks were
those of `compare.sh thumb aye`, using libvips 8.18.3. The scratch
driver used the macOS clock, file-size query, dynamic-library list and
RSS units. The Linux reference time in the table above is from the
P5.S11c session.

#### First round against second

Medians per language, from the two tables of agents' programs (first round: nine good inputs, 14
cases; second: ten and 15).

| Lang | Whole-check passes | Good-input passes | Cost (USD) | Wall of the set (s) | JPEG peak (KB) | PNG peak (KB) |
|---|---|---|---|---|---|---|
| aye | 3 of 3 -> 3 of 3 | 3 of 3 -> 3 of 3 | 0.16 -> 0.15 | 1.302 -> 0.759 | 123,292 -> 39,644 | 62,808 -> 62,608 |
| go | 3 of 3 -> 3 of 3 | 3 of 3 -> 3 of 3 | 0.09 -> 0.09 | 2.354 -> 1.990 | 135,568 -> 140,980 | 60,176 -> 65,076 |
| rust | 2 of 3 -> 2 of 3 | 3 of 3 -> 3 of 3 | 0.07 -> 0.11 | 1.013 -> 1.327 | 101,648 -> 195,764 | 56,100 -> 104,340 |
| zig | 3 of 3 -> 3 of 3 | 3 of 3 -> 3 of 3 | 0.25 -> 0.32 | 1.016 -> 0.747 | 87,080 -> 86,912 | 39,744 -> 39,512 |
| libvips | n/a (a tool) | 9 of 9 -> 10 of 10 inputs | n/a (a tool) | 0.686 -> 0.728 | 77,292 -> 76,304 | 46,788 -> 46,780 |

**The noise rule.** The largest spread between the five passes of one program in this session was
13.2% ((max-min)/min, Zig run 3: 0.968 to 1.095 s); the Aye runs spread 6.9% to 9.7%, libvips 9.2%.
Nothing inside 13.2% is called a lead here. Peaks moved by less than 0.3% between the three Aye runs, and libvips's by 1.3% (JPEG) and 0.02%
(PNG) between the rounds; output bytes are exact.

What moved:

- **Aye's time fell by 42% and its JPEG peak by 68%: all three agents took `thumbnail`.** Wall of
  the set 1.302 -> 0.759 s, JPEG peak 123,292 -> 39,644 KB (3.1 times less). The three programs
  are within 4.4% of each other (0.749 to 0.782 s) and within 6.3% of the Aye reference (0.736 s),
  both inside the noise, and their peaks
  and output bytes are the reference's to the byte (52,508 JPEG, 213,310 PNG). The first round's
  spread between Aye runs (0.724 to 1.463 s, 2.0 times) is gone. `wide.jpg` adds 0.009 s to Aye's
  set, so the drop is the kit, not the input.
- **Aye now ties Zig and libvips on time.** Aye 0.759 s, Zig 0.747 s (Aye +1.6%), libvips 0.728 s
  (+4.3%): both inside 13.2%, so neither is a lead. Aye leads Rust (1.327 s, Aye 43% less) and Go
  (1.990 s, 62% less).
- **Aye's JPEG peak is the smallest median of all.** 39,644 KB against libvips 76,304 (Aye 48%
  less), Zig 86,912 (54% less), Go 140,980 and Rust 195,764. Only the Zig reference is as low
  (41,084, TurboJPEG's scaled decode); no Zig agent used that, in either round.
- **Aye's PNG bytes fell by 7.5%**: 230,684 -> 213,310, all of it `gray.png` (49,274 -> 31,900
  bytes, now one band because `thumbnail` returns Gray). JPEG bytes rose 49,115 -> 52,508: from
  the first round's `decodeScaled` programs (run 2 and the reference, 48,987), plus the tenth input
  (`wide.jpg`, 4,024 bytes), less `gray.jpg` now one component (3,614 -> 3,111), is 52,508 exactly.
- **The Zig row got faster by 26%** (1.016 -> 0.747 s) with no change to Zig's side: Zig runs 1 and
  2 wrote a triangle filter (weight `1 - d`, support one source step), cheaper than the first
  round's Lanczos-3; run 3 wrote Lanczos-3 and took 0.973 s, the first round's speed. This is the
  agents' choice, not the check.
- **The Rust row got slower and larger** (1.013 -> 1.327 s, JPEG peak 101,648 -> 195,764 KB, PNG
  56,100 -> 104,340 KB): run 1 resized in f32 images (`Rgb32FImage`, `Rgba32FImage`), run 2 decoded with
  `jpeg_decoder` and resized with its own loops; run 3 (`image` with 8-bit pixels, 1.021 s and
  89,528 KB) is near the first round's runs 1 and 3 (0.989 and 1.013 s). Agents' choices again.
- **Go:** 2.354 -> 1.990 s (-15%, just past the noise rule; Go's three programs range 1.865 to 2.427
  s in this round, 1.846 to 2.417 in the first), peaks +4% and +8%. Not a change to call.
- **libvips** 0.686 -> 0.728 s: `wide.jpg` costs it 0.038 s (its start-up), the rest is noise.
- **Cost.** Aye 0.16 -> 0.15 USD, 10 -> 12 turns, 187,341 -> 211,076 input tokens; still 1.7 times
  Go (0.09) and 1.4 times Rust (0.11), half of Zig (0.32).

What did not move, and where Aye is still behind first:

- **PNG peak: Aye 62,608 KB, above Zig and libvips** (Zig 39,512, Aye +58%; libvips 46,780, +34%;
  Go 65,076, Aye -4%, inside noise; Rust's median 104,340 is run 2's, and run 3's is 49,484). It is `shot.png`
  decoded whole by the kit's `decodePng` (decision 6 expected 63 MB). P5.S11b did not touch it.
- **PNG bytes: Aye 213,310, 39% more than Zig's 153,654** and 17% more than Go's 182,836
  (`shot.png` alone: dweller's fixed-Huffman deflate). P5.S11b did not touch the encoder.
- **Time against the Zig reference: Aye's 0.736 s is 58% slower than its 0.467 s.** Per input
  (median of five passes): `photo.jpg` 0.110 s against 0.032, `portrait.jpg` 0.167 against 0.043,
  `prog.jpg` 0.180 against 0.108; `shot.png` is level (0.190 against 0.201). The gap is the kit's
  JPEG decode at reduced scale against libjpeg-turbo's (SIMD IDCT, its own 1/8 scaling). libvips is
  faster than Aye on the same three JPEGs (0.072, 0.085, 0.150 s) and loses it back on start-up
  (0.034 to 0.040 s on each small input, against Aye's 0.009 to 0.021).
- **Agent cost**: Aye's input tokens are 4.4 times Go's (211,076 against 47,622): every Aye run
  again read `aye spec` and two or three `aye doc` / `aye spec` pages before writing (P3.S7).

#### Runs that failed a case

- **rust run 3:** `FAIL cut.jpg: exit 0 (want 1)`, the other 14 cases ok. As in the first round's
  run 3: it decodes with `image`'s `ImageReader`, which fills a truncated JPEG and returns no
  error, and it does not look for the EOI marker (run 1 does: `tail.windows(2).any(|w| w == [0xFF,
  0xD9])`; run 2 decodes with `jpeg_decoder` and passes the case). Its summary says "a malformed or
  truncated file ... each print one line on stderr": it assumed the crate rejects truncation and had
  no image to see otherwise.

No other run failed a case. **`wide.jpg` passed in all three runs of every language** (Aye mean
difference 0.39, Go 0.48, Rust 0.28 to 0.75, Zig 0.36; all 256x128).

#### The three Aye runs, from their transcripts

| | run 1 | run 2 | run 3 |
|---|---|---|---|
| Result | pass, 13 turns, 0.16 USD | pass, 12 turns, 0.15 USD | pass, 11 turns, 0.14 USD |
| Shell commands, in order | `aye spec`; `aye doc --signatures image`; `aye doc --signatures std.fs std.os std.text std.path`; `aye spec deps`; `aye check main.aye` (ok); `aye run main.aye -- missing.jpg out.jpg 256` (exit 1, and "leak: 64 bytes allocated here were never freed" at `std/os/os.aye:18:25`); `aye doc --full std.os` (exit 2, "unexpected argument `--full`"); `aye doc --signatures --full std.os`; `aye run main.aye -- missing.jpg out.jpg 256` (exit 1, no leak) | `aye spec`; `aye doc --signatures image`; `aye spec std.fs`; `aye spec std.os`; `aye doc --signatures std.text`; `aye check main.aye` (E0037); `aye check main.aye` (ok); `aye run main.aye -- missing.jpg out.jpg 256` | `aye spec`; `aye doc --signatures image`; `aye doc --signatures std.fs std.os std.text std.path`; `aye doc --signatures std.heap std.mem`; `aye check main.aye` (before the file existed: "no such file"); `aye check main.aye` (ok); `aye run main.aye -- missing.jpg out.jpg 256` |
| Program | 108 lines | 95 lines | 95 lines |
| Kit functions | `sniff`, `thumbnail`, `encodeJpeg`, `encodePng` | `sniff`, `thumbnail`, `encodeJpeg`, `encodePng` | `thumbnail`, `encodeJpeg`, `encodePng` |
| `thumbnail`, `decode` or `decodeScaled` | `thumbnail` | `thumbnail` | `thumbnail` |
| Own EXIF handling | none | none | none |
| Alpha | none: no scan, no `convert` (its summary: "`thumbnail` keeps RGBA only when the source has real transparency", so `encodeJpeg` refuses it) | none | none |
| Compiler errors | none | E0037 `""[0..0] as []mut u8` (an empty mutable slice as the start value of a variable set in two branches; it moved the two encodes into a function returning `ImageError![]mut u8`) | none |
| Guessed wrong or unclear | Nothing about the kit. It did not free `os.args`'s slice; the debug leak report caught it. It tried `--full` without `--signatures`. | Nothing about the kit. It did not know how to write an empty `[]mut u8` (run 1 wrote `[]mut u8{}`, which compiles). | Nothing about the kit. It first wrote `import std.image` and changed it to `import image` before its first check. |

All three read `aye doc --signatures image` as their second command and called `thumbnail`; none
called `decode`, `decodeScaled`, `dimensions`, `fit`, `resize` or `convert`. None read the
kit's source. The programs are 95 to 108 lines against 110 to 164 in the first round: the alpha
scan and `convert` are gone. Runs 1 and 2 call `sniff` to refuse GIF (the task names JPEG and
PNG); run 3 does not, and would write a thumbnail of a GIF (no case of the check has one).
There is no next finding about the kit's API from these three: the doc lines were followed as
written.

#### Caveats

The first round's caveats hold (above, "First round", Caveats); they are not repeated. Added:

- Two rounds, three runs each. Each round's Aye row is three programs, and in this round the three
  are one program in effect (the same `thumbnail` call, the same bytes out).
- The second round's Aye row measures a kit changed in answer to the first. The check changed
  between the rounds too (`wide.jpg`), for every language; the first round's programs were not run
  on it.
- The Zig and Rust rows moved by 26% and 31% between rounds with nothing changed on their side: the
  agents chose different filters and pixel types. A row of three runs is a sample of choices, and
  the rows of other languages are no steadier than Aye's was.
- The setup's rust-src line did not reach this container's rustup (above); it was added by hand
  before the runs.

## Website domain — catalog_site

The task renders a static field guide from UTF-8 tab-separated rows. Every
index link opens a page with its own title, heading, description and link
back. The Aye reference uses the HTML writer from `framework/web`, the Go
reference uses `html/template`, and the Rust and Zig references escape
text as they write it. All four receive the same input and use the same
checker. It parses HTML and compares text and link destinations, allowing
differences in markup and entity spelling.

### Reference programs, 2026-12-04

On arm64 macOS (Darwin 25.5.0), each run wrote 1,001 files to a fresh
directory on the same filesystem. For each compiled program the table
gives median wall time and the largest child-process peak RSS over three
runs. Validation reads every page after the timed process has exited.
Stripped bytes exclude shared libraries. Build time includes one optimized
build using the repository toolchain settings, a fresh Go or Zig cache,
and a fresh Cargo target directory. Filesystem cache and other workloads
on the host were uncontrolled.

| Handwritten reference | Render (s) | Peak RSS (KiB) | Stripped bytes | Build (s) |
|---|---:|---:|---:|---:|
| Aye (`d8dad55d` compiler) | 0.0856 | 6,256 | 34,088 | 1.197 |
| Go 1.26.2 | 0.1089 | 8,928 | 4,983,096 | 2.483 |
| Rust 1.97.1 | 0.0889 | 2,000 | 358,296 | 0.283 |

On this workload the Rust reference used 4,256 KiB less peak memory and
built 0.914 s faster than Aye. The Aye reference produced the smallest
binary of the three. The pinned Zig 0.17.1 toolchain was unavailable on
this host. Agent pass rates, turns, costs and performance measurements
await fresh runs on a host with an authenticated Claude CLI.

On Linux the same day (Actions run 47294127093, GitHub's `ubuntu-24.04`
x86-64 runner with 4 cores), Zig included:

| Handwritten reference | Render (s) | Stripped bytes | Build (s) |
|---|---:|---:|---:|
| Aye | 0.0150 | 31,096 | 0.371 |
| Go | 0.0195 | 4,302,072 | 4.770 |
| Rust | 0.0122 | 350,552 | 0.197 |
| Zig | 0.0117 | 560,312 | 15.541 |

Aye took 23% longer than Rust and 28% longer than Zig, and again has the
smallest binary. That run's peak memory is left out: the script then
started each program from Python, and on Linux a process keeps the peak of
the one that exec'd it, so all four rows were Python's own 16 MB. Since
2026-12-24 `tests/eval/timed.py` starts them from a small C program. With
it, on a 4-core Linux VM, the Aye reference peaks at 8,464 KiB and the Rust
one at 2,380 KiB.

To reproduce, build the release compiler and put `target/release` on
`PATH`. Run the reference gate, then a single batch per language with the
same model. In each kept directory that passes, run the measurement
command. Keep agent results separate from the reference programs above.

```sh
python3 scripts/eval.py --self-test --tasks catalog_site
for lang in aye go rust zig; do
    python3 scripts/eval.py --lang "$lang" --tasks catalog_site --runs 3 --jobs 3 --timeout 480 --keep
done
scripts/bench/compare.sh catalog_site <lang> <kept-work-directory>
```

## Backpropagation on the CPU

`tests/eval/train` builds a classifier from 50,000 labeled training examples
and checks 10,000 held-out predictions. The checker regenerates the corpus,
verifies the SHA-256 of each input, and removes the answer file before
starting the program. Each input row has 32 features. Passing requires
8,000 correct labels within 60 seconds, plus correct handling of four
malformed inputs. A trained linear model scored 64.54%, reversing the
gradient scored 10.75%, and shifting the training labels scored 10.04%.

### Handwritten references, 2026-12-04

On this 10-core arm64 Mac, Rust took 1.209 seconds and one-thread NumPy
took 1.354 seconds against Aye's 2.817 seconds. Rust also used less
memory than Aye, 12,272 versus 17,104 KiB. Aye had the smallest stripped
native executable of the three measured, 51,056 bytes, and scored
92.37% against Rust's 91.50%. Linux, with Zig and PyTorch, is below.

| Reference | Accuracy | Wall s | CPU s | Peak RSS KiB | Stripped bytes | Build s | Third-party packages |
|---|---:|---:|---:|---:|---:|---:|---:|
| Aye, tensor | 92.37% | 2.817 | 2.815 | 17,104 | 51,056 | 0.43 | 0 |
| Go, gonum | 91.76% | 14.311 | 16.372 | 49,600 | 2,655,024 | 3.20 | 1 |
| Rust, ndarray | 91.50% | 1.209 | 1.207 | 12,272 | 443,456 | 7.62 | 15 |
| NumPy, 1 thread | 92.59% | 1.354 | 1.349 | 49,568 | 152,096 | interpreted | 1 |
| NumPy, 10 threads requested | 92.59% | 1.360 | 1.355 | 49,232 | 152,096 | interpreted | 1 |

Run `scripts/bench/compare.sh train <lang> <source-directory>` for a
native program. Use `numpy1`, `numpyN`, `pytorch1` or `pytorchN` with
`-` for the Python references. Each invocation makes the data once, times
three processes from startup through writing predictions, and checks
accuracy after each exit. Wall and CPU times are medians. RSS is the
largest peak of the three child processes. CPU time includes user and
system time. Build time covers one optimized build with dependencies
available locally. For Aye the package count is the number of distinct
archive hashes in the resolved `aye.lock`, including transitive URL
dependencies. The three Aye wall times were 6.119, 2.811 and
2.817 seconds.

NumPy's binary column is the stripped Python interpreter. NumPy 2.3.5
and its Python runtime occupied 112,383,700 bytes. This build also uses
the system Accelerate framework. Go uses gonum's float64 matrices.
The other three references in the table use float32. Go and Rust compiled
against local copies of their pinned gonum 0.16.0 and ndarray 0.16.1
sources. Go and Rust linked libresolv and libiconv respectively in
addition to the system runtime. Agent success rates, turns and costs
require the separate restricted Sonnet runs.

### The same references on Linux, 2026-12-04

On GitHub's `ubuntu-24.04` x86-64 runner with 4 cores (Actions run
47294127093), Aye's 3.788 seconds were 2.6 times Rust's and 2.1 times those
of Zig, which calls the system's OpenBLAS, and of one-thread NumPy. Go and
PyTorch were slower than Aye.

| Reference | Accuracy | Wall s | CPU s | Stripped bytes | Build s | Third-party packages |
|---|---:|---:|---:|---:|---:|---:|
| Aye, tensor | 92.37% | 3.788 | 3.788 | 51,624 | 0.62 | 0 |
| Go, gonum | 91.76% | 8.624 | 11.697 | 1,882,744 | 4.85 | 1 |
| Rust, ndarray | 91.49% | 1.451 | 1.450 | 483,608 | 4.48 | 15 |
| Zig, OpenBLAS | 92.62% | 1.823 | 2.121 | 550,648 | 14.97 | 0 |
| NumPy, 1 thread | 92.68% | 1.840 | 1.840 | 8,020,928 | interpreted | 1 |
| NumPy, 4 threads | 92.68% | 2.330 | 9.029 | 8,020,928 | interpreted | 1 |
| PyTorch 2.15.0 CPU, 1 thread | 92.27% | 5.133 | 5.132 | 8,020,928 | interpreted | 11 |
| PyTorch 2.15.0 CPU, 4 threads | 92.27% | 5.243 | 8.931 | 8,020,928 | interpreted | 11 |

The binary column of the last four is the Python interpreter. With their
packages and the Python runtime NumPy takes 100,318,297 bytes and PyTorch
1,016,925,314. Peak memory is left out for the reason given under
`catalog_site`. With the corrected script, on a 4-core Linux VM, the Aye
reference peaks at 14,760 KiB and the Rust one at 12,292 KiB.

### Aye reference profile

A scratch fast build on the same Mac timed both input reads, the three
matrix kernels including backward transposition, and Adam. Of 2,823 ms
median in the training program, matrix multiplication took 1,897 ms
(67%), Adam 311 ms and input reads 64 ms. The residual, including other
operations, batching, prediction and output, was 542 ms. These medians
come from three processes and are rounded independently.

The softmax/loss loop took 28.8 ms with `std.math.exp` and 21.0 ms with
C `expf` from `math.h`. Changing the precision also changed held-out
accuracy from 92.37% to 92.35%. In a separate translated x86_64 macOS
build under Rosetta, the default target took 3.681 s and
`-march=x86-64-v3` took 6.938 s, both at 92.37%. The native x86-64 time is
in the Linux table above. The agent-generated programs are still needed for
the OpenBLAS decision in P6.S13.

The tensor package contains 39 explicit casts across 888 source lines, or
4.39 per 100 lines. The handwritten Aye training reference contains 16 in
202 lines, or 7.92 per 100. Counting only nonblank, noncomment lines gives
5.74 and 8.33 per 100 respectively. The package count excludes test files.
