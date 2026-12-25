# Plan: the kit lane

Lane of [`docs/plan.md`](../plan.md), opened 2026-12-03. Step ids here
are `P<phase>.S<step>` (the `.S` keeps them apart from the older `P2.4`
style ids of the other lanes); commit subjects start with the id.

## Direction (user, 2026-12-03)

Aye is for **coding agents**. The product is a development kit that is
ours, very fast and light on memory, and covers four domains: **server
handlers, websites, media manipulation, backpropagation** (training on
the CPU first). The goal behind it is an ecosystem; the language only
has to be good enough for that, and "good enough" is measured, not
argued (criteria below).

Decided the same day:

- The kit's APIs and toolchain are ours. Underneath, a domain starts on a
  proven C library through `@cimport`, and a part is rewritten in Aye
  when a measurement says it pays (speed, memory, binary size, or a
  dependency that hurts).
- C++ libraries are used through their C API or a thin `extern "C"`
  shim. The language gets no C++ interop (`decisions.md`, "C++ goes
  through C").
- Method: the kit drives the language the way the browser did. What a
  domain needs and Aye lacks goes into the gap list
  (`browser/COMPILER_GAPS.md` in aye-lang/dweller, **Hit by:** kit), and
  is fixed or declined in `decisions.md`.

## Done criteria

- **K1 stranger test.** A fresh agent that knows only the `aye` command
  passes every task of `tests/eval/` in at least 2 of 3 runs, the tasks
  that change existing code included (`scripts/eval.py`, results in
  `docs/aye-eval.md` with the error codes each run met).
- **K2 comparison.** For each of the four domains, one task done by a
  fresh agent in Aye and in the incumbents (Go, Rust, Zig; plus the
  domain's own: libvips, PyTorch on CPU), with pass rate, turns, cost,
  run time, peak memory and binary size in one table, method and caveats
  beside it. Where Aye does not win on a measure users care about, the
  document says so.
- **K3 trust.** What an agent gets wrong about memory is caught before a
  program ships: a stale pointer into a grown `List` and a leak on an
  out-of-memory path each fail `aye test` or a debug run, with a message
  that names the cause.
- **K4 packages on packages.** A dependency with `[deps]` of its own
  builds (E0123 is gone); `aye.lock` pins the transitive hashes.
- **K5 four slices.** One working, measured program per domain, written
  with the kit: a JSON API with a database behind it (`std.http`), a
  website (`framework/`), an image pipeline (decode, resize, encode), a
  small network trained with reverse-mode autodiff.
- **K6 release.** A tagged release with the kit, and a written promise
  of what does not change in the core language.

## State now (2026-12-25)

v0.2.0 is out, the first release with the kit. The work of 2026-12-04 came
into `main` for it (#64): the eight open branches (#53 to #60), merged one
by one, and what that day's candidate held beyond them, which no branch had
(a patch in the git blob 0795469): E0131, the website task `catalog_site`,
the Go, Rust and Zig references of `train`, the release scripts and the
core compatibility promise.

| Criterion | Holds | Left |
|---|---|---|
| K1 | the ten tasks of 2026-12-03 and `thumb`, 3 of 3 Aye runs each | `catalog_site` and `train`: no agent run yet |
| K2 | server and media, by agents in four languages | the same for `catalog_site` and `train` (24 runs, about 4 USD); their references are measured (`docs/aye-compare.md`) |
| K3 | a leak on an out-of-memory path (`std.testing.checkAllocationFailures`); a local `items()` view used after `append` or `insert` (E0131); every other use of freed memory, where it happens and with the lines of the program that allocated and freed it, in debug mode (P8.S3) | done; what the check cannot see is in `docs/decisions.md`, "P8.S3" |
| K4 | done (#46) | |
| K5 | the four programs, which a release carries and `scripts/release/kit-smoke.sh` runs: `kit/examples/sqlite-value`, `framework/examples/hello`, and the Aye solutions of `thumb` and `train` | |
| K6 | done: v0.2.0 (the tag is on 2fe25b1) has the kit in its four archives and `image` and `tensor` as URL packages; `install.yml` installed it on Linux and macOS and ran the four programs; the promise is in the README, "Core compatibility" | |

Proposed next, in this order: P6.S12 together with the agent runs of
`catalog_site`; then P6.S13, which decides the language findings of both
packages. Also open: the two steps of "Open in `kit/image`", which the list
of 2026-12-04 had before the release.

The rest of this section was written at the hand-over of 2026-12-04. What
the cards further down do not say about the steps already done, and the
rules for the next ones, is here.

### Steps added to P5 after its cards were written

Each is a commit on `kit-image`; its commit body is its report.

- P5.S5b: `encodePng` picks a filter per row (39% to 45% fewer bytes).
- P5.S7b: the JPEG planes are freed before the EXIF turn.
- P5.S8b: the core of `aye spec` says a dependency's signatures are read
  with `aye doc --signatures <dependency>`.
- P5.S9 was split: S9a (the eval plumbing, the Go reference), S9b (the
  Rust and Zig references, Go 1.27.4 in the setup, one pilot agent run).
- P5.S9c: the first doc line of `decode` says a JPEG is turned as its
  EXIF orientation says (the pilot run failed for want of that clause);
  a Zig agent may read the C headers of a task (`readable.zig`).
- P5.S11b: `dimensions` and `thumbnail`. The first measured round
  showed that two of three Aye agents took the heavy `decode`, and that
  `fit` of a `decodeScaled` image is off by one pixel for some sizes.
  This reverses decision 5's rejection of a `thumbnail` convenience
  (P5.S12 must write that into `docs/decisions.md`). The check gained a
  tenth good input, `wide.jpg` 1000x501.
- P5.S11c: the four languages measured again on the new check, three
  runs each, by the method of the card P5.S11; `docs/aye-compare.md`
  keeps the first round word for word and adds a second round that says
  what changed between them and why; where Aye is behind comes first.

### Rules every step followed that the cards do not say

- **Tests first.** Write the tests, run them, and put in the commit body
  which failed before the code and with what message. After the code,
  break the new rule once on purpose, see a test fail, restore.
- **Expected values come from outside the code under test**: arithmetic
  by hand, or a few lines of C or Python in `/tmp`. Never the package's
  own output.
- **Every allocation fails once**: new code that allocates gets a
  `std.testing.checkAllocationFailures` test.
- **Format.** `cargo test --release --test fmt` is part of every verify
  (CI checks that every tracked `.aye` file is formatted, and
  `tests/kit.rs` with rustfmt). P9 once failed CI on this alone.
- **`tests/kit.rs` pins the public names** of each package (`IMAGE_API`,
  `TENSOR_API`): a step that adds a public line adds it there.
- **First doc lines are the API.** `aye doc --signatures <package>`
  prints only the first doc-comment line of each declaration, and that
  is all an agent reads. It must say who frees, what each error means,
  and what is or is not done for the caller. No free-standing header
  comment in a package file (item 1 below prints it into the output).
- **Evidence about the language** goes into the commit body of each
  step: `as` casts per 100 lines, the three lines hardest to write and
  why, each compiler limit named. Do not work around a limit silently
  and do not change the language for it (see "Not to change yet").
- **Measured runs** (`scripts/eval.py`, the model under test is Sonnet
  through `claude -p`, restricted mode): no reruns whatever the result;
  the same model and prompts for every language; a prompt names no API
  function and gives no hint on the algorithm; other languages may read
  their standard library and what a task's `readable.<lang>` lists. When
  the kit, the spec or the check changes because of a result, every
  language is measured again and both rounds stay in the document, with
  what changed between them. Twelve runs cost about 2 USD. A machine
  without the `claude` command cannot do these steps.
- **Numbers.** Every claim in `docs/aye-compare.md` carries its number;
  differences inside the spread between passes of one session (5% to
  18% seen on the cloud VM) are not a lead; where Aye is behind is said
  first.
- **The commit body is the report**: each verify command with its result
  line, what failed before, what was decided and why, where the card or
  the design was wrong (file and function), open questions.

### Merging

- Never push `main`. A pull request, every CI job green, squash merge.
  A pull request that changes only documents starts no CI.
- The `downstream` job (dweller built and tested with this compiler)
  runs only on pushes to `main`. For a change to `src/` or `std/`, run
  it on the branch first:
  `gh api -X POST repos/aye-lang/aye/actions/workflows/ci.yml/dispatches -f ref=<branch>`.
- After a merge, follow the CI run on `main` to its end before the next
  merge. `main` was red once because nobody looked.
- macOS jobs are often cancelled with "the job was not acquired by a
  runner": rerun the cancelled jobs (`gh run rerun <id> --failed`); a
  cancelled job is not a pass. A new push to `main` cancels the run of
  the push before it.
- Read a run's own conclusion (`gh api repos/aye-lang/aye/actions/runs/<id> --jq .conclusion`);
  the job list answers 502 at times, and an empty list is not green.
- dweller is read, never changed, by P5 and P6. Its `main` takes pull
  requests through a merge queue.

### Done since, from the list of 2026-12-04

`aye doc` prints the module comment once and first (#54); a dependency is
built without its test files (#53); `aye doc --full` (#56); fix-it lines for
`const`, `|*v|` and `[_]` (#59); a final `while true` needs no return (#58);
E0131, the first part of K3's open half.

### Not to change yet

Evidence about the language is collected by both packages and decided
once, in P5.S12 and P6.S13, on the whole list: `try` on a method chain
needs parentheses (`try (try a.f()).g()`); `std.math` is f64 only; no
truncating cast, no rotate, no checked multiply, no integer maximum
constant; a struct's methods must all be in its body; a top-level name
of one file forbids the same local name in every file of the module; no
pointer-to-integer conversion and no aligned allocation; casts at 8 to
9 per 100 lines of numeric code. A change to any of these before those
two cards is out of order.

### Open in `kit/image`

PNG decode by rows (the PNG peak was the largest of the five programs
measured, 62.8 MB against 39.7 to 60.2), and a dynamic-Huffman deflate for
`encodePng` (PNG bytes 33% to 38% above Go's and Zig's).

## Phases

| Phase | Outcome | State |
|---|---|---|
| P1 | `if` is an expression | done 2026-12-03 (#35, 889a6b7) |
| P2 | the eval measures changes to existing code, and names the errors agents meet | done 2026-12-03 (#37, 9d21481) |
| P3 | K2 for the server domain: Aye against Go, Rust and Zig | done 2026-12-03 (#38 eb653b9 the first comparison; #43 fb37231 the other languages' agents may read their std; #42 842f6b8 the cost diagnosis; #44 76d4f50 the signatures change) |
| P4 | K4: transitive dependencies | done 2026-12-04 (#46, 4ef6213): P4.S1 the design (`docs/decisions.md`, "Dependencies of dependencies (K4)"), then on branch `transitive-deps` P4.S2 1e2eb46, P4.S3 94dc8f8, P4.S4 70c590b, P4.S5 a4576d5, P4.S6 984244a, P4.S7 e50fc4f, P4.S7b c131f00, P4.S8 1683a15, P4.S9 the documents |
| P5 | media slice: the kit package `image` (decode, resize, encode; dweller's Aye decoders copied, libjpeg-turbo for JPEG encode) and K2 for the media domain | S2 to S12b done 2026-12-04 (#55), in `main` with the pull request of 2026-12-24; the design is P5.S1 (`docs/decisions.md`, "The image package (P5)"), cards below |
| P6 | backprop slice: the kit package `tensor` (dense f32 rank-2 tensors, reverse-mode autodiff on a tape, Adam, an Aye `simd` matmul kernel; no BLAS by default) and K2 for the backprop domain (`train`, against Go, Rust, Zig, PyTorch and NumPy on CPU) | S2 to S11 done 2026-12-04 (#57 to S9), in `main` with the pull request of 2026-12-24; open: S12 (the agent runs), S13, and S13b if S13 says so; the design is P6.S1 (#50 1f89eef; `docs/decisions.md`, "The tensor package (P6)"), cards below |
| P7 | K6: release | done 2026-12-25: v0.2.0 (#64 the scripts, the package archives and the promise; #67 the version and the changelog) |
| P8 | K3: trust | P8.S1 done 2026-12-04 (#48 78dbc67: std.testing.FailingAllocator and checkAllocationFailures); P8.S2 done the same day: E0131; P8.S3 done 2026-12-25: a use of freed memory panics in debug mode, and messages name the program's own line |
| P9 | fixes from an outside review (2026-12-04) | done 2026-12-04 (#49, 932e4ab): `aye test --filter` no longer hides a module that does not compile; `&&` and `\|\|` short-circuit in top-level constants; `-2^63` as a float converts to `i64`; `--json` prints JSON when a command fails before compiling |

Backlog entries that already have a reason: `std.testing.FailingAllocator`
and an `aye test` mode that fails each allocation in turn (P2.S5 had to
write its own failing allocator: K3); a function-local check for a
pointer or slice kept across a call that grows its container (K3;
decide after P2.S7's `grow_iter` runs); numeric code ergonomics (casts,
operators only on `simd`) judged on the code P5 and P6 write, not before.

Added 2026-12-03, after P3:

- Done in P4.S6 (checked in P4.S9: `aye doc --signatures std.fs std.io
  std.json` prints `std.fs` and `std.json` and an error for `std.io`,
  exit 1): `aye doc --signatures` with an unknown module among known ones prints
  the known ones and an error for the unknown one (P3.S9: an agent asked
  for `std.fs std.io std.env std.process std.string`, got only the error
  for `std.io`, and spent two more requests on what the known modules
  would have told it).
- The core of `aye spec` lists the std modules with a line each, so an
  agent names every module it needs in its first command (P3.S9: the
  agents copied the prompt's two-module example and fetched the rest in a
  second request). Needs room in the core first: 28,171 of 28,200 bytes.
- From P4.S1: an Aye error when two packages export the same C symbol
  (`pub extern fn` with a body, exported under its bare name by
  `extern_symbol` in `src/cgen.rs`). P4.S7 found it is already E0096
  from sema; what is left is the next entry.
Added 2026-12-04, from P4 (the reasons are in the commits of P4.S4 to P4.S8):

- E0096 "defined twice" names the first definition and both packages
  (`web.json`, `cli.json`): today it names only the second, at a file in
  the archive cache, so an agent cannot tell which copy clashes.
- The shown name of a cimported module: `c`, `c2` say neither the
  package nor the header (`c2.twopt` in a message), and its E0096 is
  reported at a file of the cimport cache (`pt-<hash>.aye:9:15`), not at
  an `@cimport` line the agent can open in its own tree.
- One environment variable for both caches: archives use `AYE_CACHE`,
  cimport uses `AYE_CACHE_DIR`; a test (or a user) that sets one writes
  the other to `~/.cache/aye`.
- `aye doc --html <key>`: `--html` still takes paths only, so the HTML
  docs of a dependency need its cache path.
- `aye doc --signatures <key>` lists a vendored package's directory as a
  module of the outer one (`vend.vendor.inner`), as a directory path
  lists it, though it is a package of its own.
- `aye test` at the top of a tree compiles a shared package once per
  root that reaches it (its tests run once, the compile is repeated), and
  walks a cache directory placed inside the tree (`module_roots` skips
  only dot-directories), so cached archives would become roots.
- Whether `aye test` shows a package by its `name` or by its path from
  the top when they differ (`json-0.3` against `json`): today the path;
  point 13 does not say.
- Archives are downloaded one after another (one `curl` each); a deep
  graph on a cold cache pays the sum. Not measured.
- Declined: an eval prompt example that lists a server's modules. It
  would tune the eval to one task (`rest_json`), and the other tasks would
  measure the example, not the language's own discovery.

Added 2026-12-04, from P5.S1:

- dweller adopts `kit/image` after the release (P7), as a URL dependency
  on the package's own archive (`decisions.md`, "The image package (P5)",
  points 1 and 3), and drops its copy of the decoders. Not before: a path
  dependency from dweller into a checkout of aye would tie the browser's
  build to a second working tree at an unpinned commit. Needs P7 to
  publish one archive per kit package (`aye-kit-image-<version>.tar.gz`
  with `image/` on top), since a URL dependency is an archive's top
  folder and `aye.toml` has no field for a subdirectory.
- WebP (2,957 lines in dweller's `browser/image/`) and ICO into
  `kit/image` once its API has held through P5's K2 runs.

Added 2026-12-04, from P8 and P9:

- An allocator written in Aye cannot pass the requested alignment on to
  its parent, nor see where an allocation was made (P8.S1:
  `FailingAllocator` over an arena may hand out unaligned memory, and its
  leak message names an allocation index, not a line; matters for image
  and tensor buffers).
- `std.testing` gives a test the directory of its package (P5.S2: the
  image package's tests try two fixture paths because a test cannot know
  where it runs from).
- `if` and `match` expressions with constant operands as a global's
  initializer (P9.S2: they are rejected whole today, E0089).
- An `aye test` mode that fails each allocation in turn without the test
  asking (P8.S1's commit message says what it needs from the runner and
  the C test allocator).
- CI: a job that no macOS runner picks up is cancelled and makes the run
  fail (six times on 2026-12-03 and 04, each fixed by `gh run rerun
  --failed`): rerun such jobs automatically, if it goes on.
- dweller's JPEG decode scaled at decode loses chroma resolution for
  subsampled files (found and fixed in the kit's copy in P5.S3; dweller
  gets the fix when it adopts the package).

Added 2026-12-04, from P6.S1 (the numbers are in `decisions.md`, "The
tensor package (P6)"):

- `std.heap.Arena.reset` keeps only its first chunk of
  `max(4096, size)` bytes (`aye_arena_reset` in `src/cgen.rs`), so a loop
  of large allocations goes back to the backing allocator on every
  allocation after a reset (31 per step in P6.S1's measurement). Proposed:
  a reset that keeps the capacity. The tensor package owns its step
  memory meanwhile (decision 3 of P6).
- `File.readAll` grows by doubling from 4096 bytes, so `readFile` of a
  10.5 MB file peaks at 28 MB. Proposed: read to the size `fstat` gives.
- std has no seeded random generator (only `crypto.randomBytes`); the
  tensor package has its own `Rng`. A std candidate when a second kit
  package needs one.
- Numeric code: `std.math` is f64 only and there is no `where T: Float`;
  `simd` has no load or store from a slice; builds target baseline
  x86-64 (SSE2), so `simd[8]f32` prints `-Wpsabi` warnings; cgen's
  temporaries rule out FMA. Measured by P6.S13 on the package's code
  (decision 14 of P6), not changed before.
- Convolution in `kit/tensor` (rank-4 shapes, im2col, a second K2 data
  generator): decided after P6.S12's measurement (decision 2 of P6,
  about 5 cards).

## Findings so far

- 2026-12-24, K3: seven programs read through a pointer or slice after its
  memory moved or was freed, at an index that was valid before: a local
  `items()` slice, the same slice in a struct, one used after `deinit`, a
  `*T` that a function returned, `StrMap.getPtr`, and `Builder.bytes` twice.
  E0131 refuses the first. The other six run to exit 0 in debug and in safe
  mode. AddressSanitizer (`--cflags -fsanitize=address`) reports five and
  misses a stale `[]u8` that is only printed: `@println` calls
  `printf("%.*s")`, which it does not check. So what the finding of
  2026-12-03 (P2.S4) says of a debug build is true of its program, not in
  general. Since P8.S3 (2026-12-25) debug mode reports all six at the use.
- 2026-12-25, K3: a stale pointer hides where memory is used again. The
  check found nothing in a handler that kept `req.body` until debug mode
  stopped reusing the request buffer and the first chunk of an arena, and
  until freed memory outlived its `General`: a claim about a server needs a
  test with a server.
- 2026-12-25, K3: the check found a bug in Dweller at the commit that the
  downstream check used. Cmd+Shift+K laid the page out again, and the window
  went on painting from the old layout. No test had failed: the text was read
  as `0xDD` bytes and painted. Dweller had fixed it six commits later
  (aye-lang/dweller#24), so `DWELLER_REV` moved there (c99b8727).
- 2026-12-25, found on the way to K3: a variable was read after a call later
  in the same expression, and `self.nodes[0] = self.add()` stored into the
  memory that `add` had freed (#70).
- 2026-12-24: for the same reason `@println` of a `[]u8` stops at the first
  zero byte (`"a\x00b"` prints `a`). `fwrite` prints all of it, and
  AddressSanitizer checks it. Fixed in 0.2.0 (#65).
- 2026-12-24, K2: on Linux wait4's `ru_maxrss` of a child that Python
  started is at least Python's own peak. `tests/eval/timed.py` avoids it for
  `catalog_site` and `train`. `scripts/bench/sqlite_value.py` still has it;
  its published numbers are from macOS, which is not affected.

- 2026-12-04, P5.S12: scaled JPEG decode took 93.37 of 95.46 ms on
  `photo.jpg` at side 256 on arm64 macOS. Run P5.S12b. The image
  decision records the seven gap candidates, including the f32 SIMD
  speedup and its rounding difference. The PNG memory and size work
  follows the merge.

- 2026-12-03, P2.S4: the natural stale-slice bug (`items()` kept across
  `append`) is caught in a **debug** build without a sanitizer: the
  stale slice keeps its old length, so the next new index fails the
  bounds check, and the quarantine's poison bytes turn a stale read into
  an out-of-range index. The silent case is `safe` and `fast` mode.
  `check.sh` of `grow_iter` stays a debug build: it must be deterministic.
- 2026-12-03, P2.S5: writing a failing allocator in Aye took one struct
  with `alloc` and `free`; std has none ready, and no container usable
  inside an allocator.
- 2026-12-03, P2.S1: `claude -p` runs in the cloud VM, so `scripts/eval.py`
  runs there.
- 2026-12-03, P1.S1: in the cloud VM `tests/cases/net_connect_timeout`
  fails (the sandbox refuses 10.255.255.1 at once). It is not a
  regression; CI is the gate for it.

- 2026-12-03, P1.S2: the core that `aye spec` prints is at 28,097 of
  28,200 bytes. The rule of the `if` expression went into the `match`
  split section; the core only got the pitfall line. A new core rule
  needs room first (backlog: move a long paragraph of section 6 or 7 to
  a split section).

- 2026-12-03, P2.S7: 12 of 12 runs of the four seeded tasks passed
  (Sonnet), with one compile error in all. No run kept a pointer or
  slice across an `append`, every `oom_paths` run wrote the `errdefer`,
  and no run met E0016 in the 10-file module. So at this size the rules
  that were suspected of tripping agents (stale pointers, error paths,
  module-wide names) did not; 3 runs per task is a small sample.
  Declined: a `grow_iter` variant with a memory bound that invites the
  stale slice (it would rig the task, and a debug build catches the
  bug). Backlog: an `oom_paths` variant whose result cannot be built
  from the existing `set` alone.
- 2026-12-03, P3.S4: on `rest_json` the agents' Aye services lead Go,
  Rust and Zig on requests per second, peak memory, binary size and
  build time, and are as fast as the hand-written reference, which the
  Rust and Zig agents' services are not. Aye is behind on what the agent
  costs: 11 times Go's input tokens, because every run reads `aye spec`
  (P3.S7 looks into it). The Zig agents could not read their standard
  library (the eval's `--restricted` mode), which P3.S6 corrects.

- 2026-12-03, P3.S6: with their standard library readable, the Zig
  agents wrote on 0.17's `std.Io` instead of raw syscalls, and their
  services went from 4,911 to 159,592 req/s on `/items/500` (the
  reference: 190,551), at 18 turns against 7 and 118,573 input tokens
  against 77,141, for the same median cost ($0.14). Go and Rust agents
  read no standard library in six runs. The Aye row came from another VM;
  the references measured on both place them (Aye reference 269,152
  against 299,086 on `/items/500`, Go reference 134,774 against 134,859),
  and Aye's agents stay ahead on requests per second (324,598 against
  159,592 for Zig, 138,367 for Rust, 126,382 for Go), peak memory (8,944
  KB), binary size (92,800 bytes) and build time (1.52 s).
- 2026-12-03, P3.S7 and P3.S9: the Aye agent's input tokens on
  `rest_json` were 16.3 times Go's in P3.S7 (241,982 against 14,848) and
  7.7 times after `aye doc --signatures` took several modules and cut the
  doc comments to their first line (114,282); the cost went from 0.1911
  to 0.1460 USD (5.8 to 4.5 times Go's 0.0327). The target of 100,000
  input tokens was not met: one run of three (89,367) was below it. What
  kept the median above is one discovery request too many: every agent
  copied the prompt's example, `aye doc --signatures std.http std.json`,
  word for word and fetched the other modules in a second request. What
  is left of the cost gap is mostly the spec core (28,171 bytes, about
  0.047 USD written once per run), which Go's agent does not need.
- 2026-12-03, CI: the `downstream` job (dweller against the compiler)
  runs only on pushes to `main`, not on pull requests, so a merge must be
  followed until that run ends; `workflow_dispatch` on a branch runs it
  before the merge. The cache of `target/` broke the job twice: a cache
  hit left `target/downstream/dweller` without `.git`, so the clone
  refused the directory (fixed in #40: `git init` in place), and
  rust-cache restores a hollow `.git` there (no HEAD, no config), so
  `git -C` acted on the aye repository around it (fixed in #41: every
  command gets `--git-dir` and `--work-tree`).

- 2026-12-04, P4.S7b: `@cimport` of one header from files in two
  directories never built when a prototype named a struct (two modules,
  `c` and `c2`, E0096 for each such function), on `main` too, without
  dependencies (checked again in P4.S9: 20 E0096 for `time.h`). Fixed by
  one cimported module per generated binding, flags and pkg-config flags.
- 2026-12-04, P4.S7 and P4.S8 needed no compiler change: two archives of
  one library built side by side, a mixed type error named both copies,
  and `aye test` of a tree ran each package once, against the code as it
  was. The design held there.
- 2026-12-04, CI: the `downstream` job was run on the branch with
  `workflow_dispatch` after P4.S3 (94dc8f8) and after P4.S7b (c131f00); both
  succeeded.
- 2026-12-04, P9: an outside review of the compiler at 889a6b7 (by
  another model, given to the main session as a file) reported six items.
  Four were true defects and are P9: `aye test --filter` hid a module
  that does not compile (P9.S1 d26668b), `&&` and `||` did not
  short-circuit in a global's initializer (P9.S2 da3d8a4), a float at the
  edge of an integer's range did not convert (P9.S3 c734325), and
  `--json` printed nothing when the command line failed (P9.S4 d17ce02).
  The fifth (dependencies of dependencies) had landed in #46 before the
  review was read; the sixth (a failing allocator in std) was P8.S1, in
  progress when it was read. Each of the four was confirmed by a test
  that failed before the fix.

## Cloud rules

For every card below that runs in a cloud session (a fresh clone of
aye-lang/aye on Ubuntu 24.04).

- The session ends when your turn ends: run every long command in the
  foreground with a timeout of at most 10 minutes, and split longer work
  into several commands. Never leave a background job or a server running.
- Setup: `git fetch origin`, then the card's checkout. A new branch is
  made with `git switch --create <name> --no-track origin/<base>` and
  first pushed with `git push -u origin <name>`, so its upstream is its
  own name. Run `sudo sh scripts/setup-ubuntu.sh` once when `cargo`,
  `clang` or `libclang-rt-18-dev` (the AddressSanitizer runtime) is
  missing; it takes several minutes, rerun it if a timeout cuts it. Then
  `. /etc/profile.d/aye-wasi.sh` if that file exists.
- Build: `cargo build --release > /tmp/build.log 2>&1; echo exit=$?; tail -n 5 /tmp/build.log`.
  Output of builds and tests goes to a log file; read it with
  `tail -n 30` or `grep`.
- Never `git stash`, never force-push, never push `main`. Edit only the
  files the card names.
- One step, then stop. The same verify fails twice in a row: stop. Past
  about 150 turns: commit what works and stop.
- Finish: commit with a subject that starts with `<id>: ` (or
  `<id> STOPPED: ` when you had to stop unfinished). The commit body is
  the report: each verify command with its exit code and result line,
  what you decided and why, and anything out of scope as a proposed step
  (goal and verify). Push the card's branch and confirm with
  `git ls-remote --heads origin <branch>`. The push is the deliverable.

## Cards: P1 and P2

#### P1.S2: the `if` expression in the spec and the decision log
- goal: the documents say what the compiler on branch `if-expr` does.
- serves: K1 (an agent learns the form from `aye spec`)
- checkout: `git switch if-expr`, then `git merge origin/main` (docs only on main)
- files: `docs/spec.md`, `docs/grammar.ebnf`, `docs/decisions.md`, `CHANGELOG.md`
- do:
  - `docs/spec.md`: in section 7 (Expressions), next to `match`, the
    rule in at most 12 lines with one compiled example: `if c { a } else
    if d { b } else { e }` as a value; a final `else` is required
    (E0126); each branch is one expression, or `return [value]`, `break`
    or `continue` (E0127; E0124 when every branch leaves); branch types
    as for a value-`match`; no capture form as a value (E0128: use
    `orelse` or `catch`); an `if` that starts a statement is a statement
    as before. In section 18 replace the pitfall "`if` is a statement,
    not an expression ..." with one line that says the value form exists
    and its branches hold one expression (no statements, unlike Rust).
    Check the other places that say `if` gives no value (grep `E0067`,
    "statement, not an expression", "Only these two"). The spec has a
    size limit that `tests/spec.rs` checks: stay inside it.
  - `docs/grammar.ebnf`: the expression form.
  - `docs/decisions.md`: a new entry under "Syntax": what was decided
    (the ten rules of commit 9c4cece's message), why (about 557 places in
    dweller declare `var x = 0` and assign in the next `if` or `match`,
    which forces `var` where `let` would do; Rust and Zig both have the
    form, so it is what an agent writes first: `let x = if ...` was the
    spec's own pitfall example), and why branches are one expression (one
    rule shared with `match`; blocks that give values stay limited to
    `catch` and `orelse`). Amend the M9.9 entry "A `catch` or `orelse`
    block ends with its value", which says `if` arms stay statements.
  - `CHANGELOG.md`: one entry in the file's style.
- verify: `cargo test --release --test spec` → exit 0;
  `cargo test --release --test fmt` → exit 0; `target/release/aye spec | grep -c 'else if'` ≥ 1
- push: `if-expr`

#### P1.S3: downstream check of the `if` expression
- goal: dweller builds and passes against the compiler of `if-expr`.
- serves: K5 (the browser stays the largest integration test)
- checkout: `git switch --create if-expr-s3 --no-track origin/if-expr` (commit 9c4cece or later)
- files: none
- do: read `scripts/downstream.sh` first and run its stages as separate
  commands so that none passes 10 minutes (it clones the public
  aye-lang/dweller and never writes to it). A failure that also happens
  with the compiler of `origin/main` is not this step's: say so, with
  the evidence.
- verify: every stage of `scripts/downstream.sh` exits 0.
- push: an empty commit (`git commit --allow-empty`) on `if-expr-s3`
  that carries the report; subject `P1.S3: downstream ok` or
  `P1.S3 STOPPED: ...`.

#### P1.S4: merge `if-expr`
- where: the main session (`gh pr create`, CI green on all jobs,
  `gh pr merge --squash`), after P1.S2 and P1.S3.

#### P2.S6: one branch with the harness and the four tasks
- goal: `scripts/eval.py --self-test` passes with the six old tasks and
  the four seeded ones.
- serves: K1
- checkout: `git switch --create eval-edit-tasks --no-track origin/eval-harness`,
  then merge `origin/eval-edit-web`, `origin/eval-edit-http`,
  `origin/eval-grow-iter`, `origin/eval-oom-paths` (each adds one
  directory under `tests/eval/`; no conflict is expected), then
  `git merge origin/main`.
- files: `scripts/eval.py` and `tests/eval/<task>/check.sh` only where a
  task and the harness disagree (for example how `hidden/` is found, or
  the directory `check.sh` is given); list every such change and its
  reason. Do not change what a task asks or tests.
- verify: `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye`
  → exit 0, with `start fails` and `start + solution passes` for
  `edit_web`, `edit_http`, `grow_iter`, `oom_paths`, and
  `start + trap fails` for `grow_iter` and `oom_paths`. `grow_iter` must
  report AddressSanitizer mode (install the runtime, see Cloud rules).
- push: `eval-edit-tasks`

#### P2.S7: run the four seeded tasks and write what they show
- goal: `docs/aye-eval.md` has the results of 3 runs of each seeded
  task and the findings, with the error codes each run met.
- serves: K1, K3
- depends on: P1.S4 (so `main` has the `if` expression) and P2.S6
- checkout: `git switch eval-edit-tasks`, then `git merge origin/main`
- files: `docs/aye-eval.md`
- do: one command per task, each inside 10 minutes:
  `python3 scripts/eval.py --runs 3 --jobs 3 --max-turns 50 --timeout 480 --keep --tasks <task> --aye $PWD/target/release/aye`
  for `edit_web`, `edit_http`, `grow_iter`, `oom_paths` (12 `claude -p`
  Sonnet runs in all; do not rerun a task to get a better result). Then
  add a dated "Findings" part in the document's style: per task the
  pass count, median turns, tokens and cost, and the error codes; the
  cost beside the six small tasks; for each `grow_iter` run, from its
  `.diff`, whether the change keeps a pointer or slice across an
  `append` (the trap shape) and what caught it; for each `oom_paths`
  run, which `out_of_memory_at_N` cases failed and whether the change
  has an `errdefer`; for `edit_web` and `edit_http`, how many turns went
  to reading before the first edit. State that 3 runs per task is a
  small sample. Conclusions only from the data in the table.
- verify: the table has 12 new rows with 15 fields each;
  `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye` → exit 0.
- push: `eval-edit-tasks`

#### P2.S8: merge `eval-edit-tasks`
- where: the main session (PR, CI, squash merge), after P2.S7.

## Cards: P3 (K2, server domain)

The task is `tests/eval/rest_json` (a JSON REST service kept in memory):
its `check.sh` drives the server with `curl`, so only the build line
depends on the language. The same model writes all four (`--model`
default). Go and Rust may use packages, because that is how they are
written; the table counts them. The Aye agent reads `aye spec`, the
others know their language from training: that cost shows in the tokens
column and is said beside the table. All four cards run on one branch,
`compare-server`, made in P3.S1 from `origin/main` once P2.S8 is merged.

#### P3.S1: the eval runs a task in another language (Go first)
- goal: `scripts/eval.py --lang go --tasks rest_json` runs a fresh agent
  that writes the service in Go, and judges it with the same cases.
- serves: K2
- checkout: `git switch --create compare-server --no-track origin/main`
- files: `scripts/eval.py`, `tests/eval/rest_json/` (`check.sh`, a
  language-neutral `prompt.any.md`, `solution.go/`), `tests/eval/build.sh` (new)
- do:
  - `tests/eval/build.sh <lang> <dir> <out>` builds a work directory into
    one executable: `aye` (`aye build main.aye`), `go` (`go build`),
    `rust` (`cargo build --release`), `zig` (`zig build-exe`, ReleaseSafe).
    `rest_json/check.sh <dir> [lang]` uses it (default `aye`, so today's
    calls keep working) and is otherwise unchanged.
  - `prompt.any.md`: the text of `prompt.md` without what is Aye-only
    (the file name, `std.http`, `aye doc`); the footer of the language
    names the file or project layout and the commands.
  - `--lang` (default `aye`; any other value only for tasks that have
    `prompt.any.md`): the system prompt says to write the program in that
    language; Bash is limited to that toolchain's command (`go`, `cargo`,
    `zig`), one command per call as today; the results table gets a
    `Lang` column (old rows: `aye`).
  - `tests/eval/rest_json/solution.go/`: a reference in idiomatic Go
    (`net/http`, `encoding/json`), so the self-test proves the Go path.
  - `--self-test` checks every `solution.<lang>/` that exists.
- verify: `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye`
  → exit 0 with a line for `rest_json` in `go`; one real run,
  `python3 scripts/eval.py --lang go --runs 1 --tasks rest_json --timeout 480 --keep --aye $PWD/target/release/aye`,
  ends with a result row (pass or a real failure, not a harness error);
  then `git checkout -- docs/aye-eval.md`.
- push: `compare-server`

#### P3.S2: Rust and Zig references, and their toolchains
- goal: the self-test proves the Rust and Zig paths.
- serves: K2
- depends on: P3.S1
- checkout: `git switch compare-server`
- files: `tests/eval/rest_json/solution.rust/`, `tests/eval/rest_json/solution.zig/`,
  `scripts/setup-ubuntu.sh` (Zig: the latest stable release from
  ziglang.org, pinned by version and checksum, as the wasi-sdk is),
  `tests/eval/build.sh` if a build line needs a fix
- do: a reference service in each language, written the way its users
  write one (Rust: the crates a Rust programmer would pick, pinned in
  `Cargo.lock`; Zig: the standard library only). Record the versions
  (`rustc --version`, `zig version`) in the commit body.
- verify: `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye`
  → exit 0 with lines for `rest_json` in `go`, `rust` and `zig`.
- push: `compare-server`

#### P3.S3: one script measures a built service
- goal: one command gives requests per second, peak memory, binary size
  and build time for a `rest_json` service in any of the four languages.
- serves: K2
- depends on: P3.S2
- checkout: `git switch compare-server`
- files: `scripts/bench/compare.sh` (new), `docs/aye-compare.md` (new: method only)
- do: `scripts/bench/compare.sh <lang> <dir>` builds with
  `tests/eval/build.sh` (optimized: `aye build --mode fast`, Go default,
  `cargo --release`, Zig ReleaseFast; say which in the output), times a
  clean build, starts the server, loads 1,000 items with POST, then runs
  `wrk` for 15 s on `GET /items/500` and 15 s on `GET /items` (read
  `scripts/bench/` and `docs/aye-bench.md` for the wrk settings used
  before), three times, and prints one line of JSON: median requests per
  second of both, peak RSS of the server (from `/proc/<pid>/status`
  `VmHWM`), stripped binary size, build seconds, and the number of
  third-party packages. `docs/aye-compare.md` gets the method and its
  caveats (one VM, client on the same cores, an in-memory service).
- verify: the script run on each of the four reference solutions prints
  its JSON line with every field set; the four lines go into the commit body.
- push: `compare-server`

#### P3.S4: four languages, three runs each, measured
- goal: `docs/aye-compare.md` has the table of K2 for the server domain.
- serves: K2
- depends on: P3.S3
- checkout: `git switch compare-server`
- files: `docs/aye-compare.md`, `docs/aye-eval.md`
- do: one command per language, each inside 10 minutes:
  `python3 scripts/eval.py --lang <lang> --runs 3 --jobs 3 --timeout 480 --keep --tasks rest_json --aye $PWD/target/release/aye`
  for `aye`, `go`, `rust`, `zig` (12 runs; no reruns for a better
  result). Run `scripts/bench/compare.sh` on every work directory that
  passed. Write the table (per language: passes of 3, median turns,
  tokens, cost and wall time of the agent; then median requests per
  second, peak RSS, binary size, build seconds, third-party packages of
  the passing solutions) and, under it, what the data shows and what it
  does not: where Aye is ahead, where it is behind, each with the
  number. No claim without a number from the table; 3 runs is a small
  sample and the text says so.
- verify: the table has a row per language with every cell filled or
  `n/a (0 passes)`; `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye` → exit 0.
- push: `compare-server`

#### P3.S5: merge `compare-server`
- where: the main session (PR, CI, squash merge), after P3.S4.

#### P3.S6: the other languages' agents may read their standard library
- goal: the K2 table compares agents that work as they would on a
  developer's machine, where the standard library's source can be read.
- serves: K2
- depends on: P3.S5
- checkout: `git switch --create compare-std-access --no-track origin/main`
- files: `scripts/eval.py`, `docs/aye-compare.md`, `docs/aye-eval.md`
- do: in P3.S4 each Zig agent was refused when it tried to read
  `/opt/zig/lib/std` and wrote on raw syscalls instead. Find how
  `claude -p --restricted` limits the file tools and how one more
  directory is made readable (`claude --help`). For `--lang go`, `rust`
  and `zig`, make the toolchain's standard library source readable (and
  only readable) by Read, Grep and Glob: the directories that `go env
  GOROOT`, `rustc --print sysroot` and `zig env` name. All three, so the
  condition is the same; Aye is unchanged (its std is reached through
  `aye doc`). Then one command per language, each inside 10 minutes, as
  in P3.S4, for `go`, `rust` and `zig` (9 runs, no reruns), and
  `scripts/bench/compare.sh` on each passing work directory. In
  `docs/aye-compare.md` the rows of these three languages are replaced;
  the P3.S4 numbers stay in one dated line each, and the text under the
  table follows the new numbers (say what changed and what did not).
- verify: the transcripts show how many Read, Grep or Glob calls each
  run made inside its standard library (the count per run goes into the
  document); `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye` → exit 0.
- push: `compare-std-access`

#### P3.S7: where the Aye agent's tokens go (diagnose, no fix)
- goal: a breakdown that says why an Aye run of `rest_json` takes 11
  times the input tokens of a Go run, and names the two changes that
  would cut the most, each with its measured or computed saving.
- serves: K1, K2
- depends on: P3.S5
- checkout: `git switch --create agent-cost --no-track origin/main`
- files: `docs/aye-agent-cost.md` (new). No change to `scripts/eval.py`,
  the spec or the compiler: the fix is the next card.
- do: run `rest_json` 3 times in Aye and once in Go with `--keep`. From
  the stream-json transcripts make, for each run, a table with one row
  per turn: the tool call, the input tokens of that turn split into
  fresh, cache write and cache read (as the transcript reports usage),
  and what the turn added to the context (bytes of `aye spec`, of
  `aye doc --signatures`, of file reads, of compiler output). Then the
  sums by kind, and the cost by kind at the price the run was billed.
  The sums must match the run's reported totals. Say which part is the
  number of turns and which is the size of the context each turn
  carries. Then candidates, each with a number: for example what a run
  costs when the core of the spec and the signatures of `std.http` and
  `std.json` arrive in one first command instead of three turns (do the
  run by hand with a modified prompt, outside `eval.py`), or what a
  shorter core would save per turn. Recommend two, with the saving and
  what each would change (`aye` command, spec text, eval prompt).
- verify: every Aye run's per-turn input tokens sum to its reported
  total within 1%; the document has the per-kind table and two
  recommendations with numbers.
- push: `agent-cost`

## Cards: P4 (K4, transitive dependencies)

The design is `docs/decisions.md`, "Dependencies of dependencies (K4)"
(points 1 to 14; read it whole before any card). All cards run on one
branch, `transitive-deps`, made in P4.S2 from `origin/main`. Every card
writes its tests first and sees them fail, then changes the code. New
fixtures go under `tests/deps/` (a directory per case) and new tests into
`tests/deps.rs`, which packs URL fixtures with `tar` at test time and
sets `AYE_CACHE` to a temporary directory (read its `Fx` first); the
golden cases under `tests/deps/errors/` are run by `tests/golden.rs`,
which CI runs at the merge.

#### P4.S2: the package graph of path dependencies
- goal: `src/pkg.rs` builds the package graph of an app whose packages
  are path dependencies: identity, chains, keys per package, cycles.
- serves: K4 (decisions 1, 5; points 7, 9, 11)
- checkout: `git switch --create transitive-deps --no-track origin/main`
- files: `src/pkg.rs` (new), `src/lib.rs`, `src/codes.rs` (E0130)
- do:
  - tests first, as unit tests in `src/pkg.rs` on directories made in a
    temporary directory: a chain of three (`app` -> `a` -> `b`: chains
    `a`, `a.b`); a diamond (`app` -> `a`, `c`; both -> `d` by different
    relative paths, one through a symbolic link): one package `d` with
    chain `a.d`; the same chain whatever the order of the `[deps]`
    lines; a cycle `a` -> `b` -> `a` and a path back to the app's own
    directory: E0130 at the line that closes it, with the cycle in the
    message as in point 12.
  - `pkg::resolve(root manifest, cache) -> Graph` as point 9 says,
    breadth-first, keys sorted, identity by `std::fs::canonicalize`.
    URL dependencies are left to P4.S4: here a URL key is recorded as
    unresolved, without a fetch. Errors carry spans in the graph's own
    manifest files, which the caller registers.
  - `src/codes.rs`: E0130 with a wrong and a fixed example (path
    dependencies only, so `examples_are_accurate` needs no network).
  - The loader does not use the graph yet (P4.S3).
- verify: `cargo test --release --lib -- pkg:: codes::` → exit 0
- push: `transitive-deps`

#### P4.S3: modules of nested path packages
- goal: an app whose path dependency has path dependencies of its own
  builds and runs; E0123 is no longer reported for path dependencies.
- serves: K4 (decisions 1, 3; points 3, 7, 12, 13)
- depends on: P4.S2
- checkout: `git switch transitive-deps`
- files: `src/module.rs`, `src/pkg.rs`, `src/codes.rs`, `tests/deps.rs`,
  `tests/deps/nested/` (new), `tests/deps/errors/nested/` (removed: it now builds)
- do:
  - tests first, in `tests/deps.rs` on `tests/deps/nested/`: `app` ->
    `web`, `cli`; both -> `json` (a diamond by path), `web` -> `util`.
    `aye run` in `app` prints a value of a `json` type made in `web` and
    read in `cli` (so it is one type), and a global of `json` set
    through `web` and read through `cli` (one copy); `app` cannot
    `import util` (E0081: `util` is `web`'s key, not the app's); a type
    error that mixes `json` and an app type shows `cli.json.Value`; a
    package with a key that is also its own directory is E0120 at the
    import; `aye test` in `app` runs only the app's tests; `aye fix` in
    `app` writes no file of `json` (a fixable error placed there stays).
  - `Loader` takes the graph from `pkg::resolve` (point 9): `Module`
    gets its package; `import_target`, `module_dir`, `unbound_parent`
    and `cimport_path` use the package's keys, directory and chain;
    `dep_of` and `DepDir` go; the E0120 directory check runs in every
    package (point 3). URL dependencies keep their O4 behaviour
    (`add_deps` still fetches them, and a URL dependency with `[deps]`
    is still E0123) until P4.S4.
  - `src/codes.rs`: E0123's wrong example is made of path dependencies,
    so it now compiles: retire the entry here as point 12 says (empty
    `wrong`, and `examples_are_accurate` skips it). Until P4.S4 the
    retired code is still reported for a URL dependency with `[deps]`.
- verify: `cargo test --release --lib --test deps` → exit 0
- push: `transitive-deps`

#### P4.S4: URL packages in the graph, and the flat lock
- goal: a URL dependency with URL and path dependencies of its own
  builds; `aye.lock` pins every URL package reached; E0123 is no longer
  reported anywhere.
- serves: K4 (decisions 1, 4; points 8, 12)
- depends on: P4.S3
- checkout: `git switch transitive-deps`
- files: `src/pkg.rs`, `src/module.rs`, `tests/deps.rs`,
  `tests/deps/url/` (new archives beside `tinyjson-1.2/`)
- do:
  - tests first: an app -> URL `web`, whose `aye.toml` names URL
    `json`. First `aye run`: output right, stderr has one
    `aye.lock: <name> sha256 <hex>` line per package, and the lock has
    two lines, `web` and `web-json`. Second
    run with both tarballs moved away: same output, nothing on stderr
    (offline). A changed `json` archive with the lock kept: E0122 at
    `json`'s line in `web`'s `aye.toml`, naming `web-json`. The line of
    `web-json` deleted: one download, the line written again, `web`'s
    untouched. A `web` archive that ships its own `aye.lock` with a
    wrong hash for `json`: builds (the dependency's lock is not read).
    An O4 lock (direct entries only) is read unchanged.
  - Fetch inside `pkg::resolve` (point 9) with the root's locked hash
    looked up by URL alone (point 8); write the lock from the graph, only
    when the whole graph was had; messages name chains. The last report
    of E0123 goes.
- verify: `cargo test --release --lib --test deps` → exit 0
- push: `transitive-deps`

#### P4.S5: paths inside an archive
- goal: a URL package may vendor a path dependency inside its archive;
  a path out of it is E0129.
- serves: K4 (points 10, 12)
- depends on: P4.S4
- checkout: `git switch transitive-deps`
- files: `src/pkg.rs`, `src/codes.rs` (E0129), `tests/deps.rs`, `tests/deps/url/`
- do:
  - tests first: an archive whose `aye.toml` names `vendor/inner`
    (inside): builds, and the lock has no line for `inner`; `../x`, an
    absolute path, and a symbolic link in the archive that points out:
    each E0129 at its line, nothing written to the lock. Also the
    vendored `vendor/inner` naming a path out of the archive
    (`../../../x`): E0129 at the line in the inner `aye.toml`; and
    naming a sibling inside the archive (`../other`): builds.
  - The check of point 10 on the canonical directory, for every
    package whose directory is inside an archive's tree.
  - `src/codes.rs`: E0129 with a wrong and a fixed example (the
    `file:///tmp/lib.tar.gz` mechanism of `examples_are_accurate` makes
    the archive; extend it if the example needs an `aye.toml` inside).
- verify: `cargo test --release --lib --test deps` → exit 0
- push: `transitive-deps`

#### P4.S6: `aye doc --signatures` of a dependency
- goal: `aye doc --signatures tinyjson`, `tinyjson.parse` and a chain
  such as `web.json` print a dependency's pub declarations.
- serves: K4 (decision 6), K1 (an agent learns a kit package's API)
- depends on: P4.S4
- checkout: `git switch transitive-deps`
- files: `src/doc.rs`, `src/main.rs` (usage line), `tests/deps.rs`
- do:
  - tests first (names start with `doc_`), in the app of P4.S4's
    fixture: the key alone (top
    module and the modules under it, headers `// module web`, `// module
    web.<dir>`), `<key>.<module>`, a chain, several arguments mixing std
    and a key, an unknown key (the message names the keys of
    `./aye.toml`), and a directory argument that is not a key (unchanged).
  - `doc::load` resolves the first segment against `./aye.toml` through
    `pkg::resolve`, as decision 6 says; nothing else of `aye doc` changes.
- verify: `cargo test --release --test deps doc_` → exit 0
- push: `transitive-deps`

#### P4.S7: two copies of a library
- goal: two archives of "the same" library in one app are two packages
  that build together, and an error that mixes them says which is which.
- serves: K4 (decision 2)
- depends on: P4.S4
- checkout: `git switch transitive-deps`
- files: `tests/deps.rs`, `tests/deps/url/`; `src/module.rs` or
  `src/cgen.rs` only if a test fails
- do:
  - tests first (names start with `two_copies`): `app` -> `web`,
    `cli`, each -> its own archive of
    `json` (two tarballs that differ in one function's body). `aye run`
    calls both and prints both results (both compiled, no C name
    clash); a value of `web.json.Value` passed where `cli.json.Value` is
    expected is a type error whose message has both names. Then the open
    question of the decision: both copies `@cimport` one small header
    with a struct (skip the test where libclang is missing, as other
    `@cimport` tests do). If clang rejects the C, stop: write what fails
    into the commit body as a proposed decision, and leave that test out.
- verify: `cargo test --release --test deps two_copies` → exit 0
- push: `transitive-deps`

#### P4.S7b: one cimported module for one header
- goal: every file and package that `@cimport`s the same header with the
  same flags binds one module (one Aye type per C struct); the test that
  P4.S7 left out passes.
- serves: K4 (decision 2, the open question of P4.S7)
- depends on: P4.S7
- checkout: `git switch transitive-deps`
- files: `src/module.rs` (`Loader::cimports`), `src/cimport/mod.rs`,
  `tests/deps.rs`, `tests/deps/cimport/` (new)
- verify: `cargo test --release --test deps cimport_` → exit 0
- done: c131f00

#### P4.S8: `aye test` of a tree of packages
- goal: `aye test` on a directory that holds an app and the packages it
  depends on runs each package's tests once, with its own dependencies.
- serves: K4 (point 13)
- depends on: P4.S3
- checkout: `git switch transitive-deps`
- files: `tests/deps.rs`, `tests/deps/nested/` (expected outputs);
  `src/driver.rs` only if a test fails
- do:
  - tests first (names start with `aye_test`), on `tests/deps/nested/`
    (P4.S3): `aye test` in its top
    directory lists each package's tests once, by its path from that
    directory (`web: ...`, `json: ...`), and `json`'s tests do not run a
    second time through `web` or `cli`; `aye test` in `web` runs `web`'s
    tests with `json` and `util` resolved from `web`'s own `aye.toml`.
- verify: `cargo test --release --test deps aye_test` → exit 0
- push: `transitive-deps`

#### P4.S9: the documents say what landed
- goal: the spec, the decision log and the changelog describe the
  compiler of `transitive-deps`.
- serves: K4, K1 (`aye spec deps` is what an agent reads)
- depends on: P4.S5, P4.S6, P4.S7, P4.S8
- checkout: `git switch transitive-deps`, then `git merge origin/main`
- files: `docs/spec.md`, `docs/decisions.md`, `CHANGELOG.md`
- do: `docs/spec.md` "### Dependencies": the draft text of the K4
  decision, adjusted to what the cards built (the section is split, `aye
  spec deps`, so it does not count against the core); the decision gets
  a "What landed (P4.S2 to P4.S8)" paragraph with what differs from the
  design and the answer to its open questions; one `CHANGELOG.md` entry
  in the file's style.
- verify: `cargo test --release --test spec` → exit 0
- push: `transitive-deps`

#### P4.S10: merge `transitive-deps`
- where: the main session (PR, CI green on all jobs, squash merge),
  after P4.S9. The `downstream` job runs only on pushes to `main`: run
  it on the branch with `workflow_dispatch` before the merge, and follow
  the run on `main` after it until it ends.

## Cards: P5 (K5 and K2, media domain)

The design is `docs/decisions.md`, "The image package (P5)" (points 1 to
12; read it whole before any card). All cards run on one branch,
`kit-image`, made in P5.S2 from `origin/main`. Every card writes its
tests first and sees them fail, then changes the code. The package is
`kit/image/` (`aye.toml`: `name = "image"`, no `[deps]`); its tests are
`test` blocks in `kit/image/`, run by `aye test kit/image` from the
repository root and by `tests/kit.rs` (P5.S2) in CI. Code copied from
aye-lang/dweller is taken at `b3f80e4` and every change to it is listed
in `kit/image/FROM.md`. dweller is read, never changed.

#### P5.S2: the package with dweller's decoders and their tests
- goal: `kit/image/` decodes PNG, JPEG and GIF with dweller's Aye code,
  and dweller's tests of those formats pass there and in CI.
- serves: K5 (decisions 1, 2, 4, 11)
- checkout: `git switch --create kit-image --no-track origin/main`
- files: `kit/image/` (new: `aye.toml`, `FROM.md`, the `.aye` files,
  `testdata/`), `tests/kit.rs` (new)
- do:
  - tests first: copy dweller's `browser/image/tests.aye`,
    `decode-cap_test.aye`, `header-size_test.aye` without the WebP and
    ICO tests, and the PNG, JPEG, GIF and `cap` fixtures of
    `browser/tests/image/` with their `.rgba` files and `manifest.txt`
    lines (and `make_fixtures.py`) into `kit/image/testdata/`;
    `FIXTURE_DIR` becomes `kit/image/testdata/`. `tests/kit.rs` runs
    `aye test kit/image` from the repository root and wants `; 0 failed;`
    (as `dev_units` in `tests/framework.rs`). See it fail.
  - copy `image.aye`, `png*.aye`, `inflate.aye`, `jpeg*.aye`, `gif*.aye`,
    `check-*.aye`, `checked-size.aye`, `header-size.aye`; `decode` and
    `sniff` drop WebP and ICO (`Unsupported`); `Bitmap` loses its browser
    fields (`version`, `look`, `looked_at`, `natural_*`, `shown`). No
    other change yet. `FROM.md` lists the files, the commit and the cuts.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-image`

#### P5.S3: the API of decision 5
- goal: `aye doc --signatures image` prints the draft API of decision 5
  (`Layout`, `channels`, `Size`, `Image`, `ImageError`, `Format`,
  `sniff`, `decode`, `decodeScaled`, `fit`), each first doc line saying
  what the caller must know.
- serves: K5, K1 (an agent learns the package from its signatures)
- depends on: P5.S2
- checkout: `git switch kit-image`
- files: `kit/image/*.aye`, `kit/image/FROM.md`, `tests/kit.rs`
- do:
  - tests first: `decodeScaled` of the largest JPEG fixture with
    `max_side`s chosen to hit each scale: the scale is the smallest that
    keeps the longer side at least `max_side` (1, 1/2, 1/4, 1/8), and
    its pixels are within the
    fixtures' JPEG tolerance of a box-shrunk full decode; PNG and GIF
    ignore `max_side`. `fit` on 4000x3000, 3000x4000, 1001x777 (to 199
    rows at 256), 120x90 up to 256, 1x1000. `Image.layout` is `Rgba` after
    `decode`. A `tests/kit.rs` test runs `aye doc --signatures image` in a
    scratch app with `image` as a path dependency and finds each name.
  - `Bitmap` becomes `Image` with `layout`; `jpegScale` takes the
    caller's `max_side` and keeps the `MAX_DECODED_BYTES` rule as a
    floor; doc comments as in decision 5.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-image`

#### P5.S4: `resize` and `convert`
- goal: `resize` enlarges and shrinks Gray, Rgb and Rgba images with a
  triangle filter whose support grows with the reduction (an area
  average when shrinking, bilinear when enlarging), Rgba premultiplied;
  `convert` changes the layout.
- serves: K5 (decisions 4, 5, 6, 11)
- depends on: P5.S3
- checkout: `git switch kit-image`
- files: `kit/image/resize.aye`, `kit/image/convert.aye` (new),
  `kit/image/testdata/resize/` (new golden `.rgba` files)
- do:
  - tests first: the properties and golden pictures of decision 11
    (constant stays constant at every size from 1x1 to 3x the source;
    the mean kept within 1; transparent red beside opaque blue keeps
    the blue blue; a 2x shrink of a 2x2 checker is its average; same
    size gives the same pixels; a side of 0 is `Invalid`; a `pixels.len`
    that does not match is `Invalid`); `convert` both ways for each
    pair of layouts.
  - separable, horizontal pass into `size.width * src.height`, then
    vertical; weights computed once per output column and row, in
    fixed point or `f32` (the commit body says which and why; `resize`
    is new code, so it is not in `FROM.md`).
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-image`

#### P5.S5: `encodePng` from dweller's encoder
- goal: `encodePng` writes Gray, Rgb and Rgba PNGs that `decode` reads
  back exactly.
- serves: K5 (decisions 2, 10, 11)
- depends on: P5.S4
- checkout: `git switch kit-image`
- files: `kit/image/png-encode.aye` (new, from dweller's
  `browser/paint/png.aye`), `kit/image/FROM.md`
- do:
  - tests first: the round trips of decision 11 (each layout; 1x1, 1xN,
    Nx1, 17x13, a 300x200 photo-like fixture); `crc32` and `adler32` as
    in dweller; a wrong `pixels.len` is `Invalid`.
  - copy `encodePng`, `zlib`, `crc32`, `adler32`; take `*Image`; add
    color types 0 (gray) and 2 (RGB) beside 6. Report in the commit body
    the bytes against `vips copy x.png out.png` for the 300x200 fixture.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-image`

#### P5.S6: `encodeJpeg` through TurboJPEG
- goal: `encodeJpeg` writes a JPEG through libjpeg-turbo's TurboJPEG API
  where it is installed, and returns `Unsupported` where it is not.
- serves: K5 (decisions 2, 4, 5)
- depends on: P5.S5
- checkout: `git switch kit-image`
- files: `kit/image/jpeg-encode.aye` (new), `scripts/setup-ubuntu.sh`
  (`libturbojpeg0-dev`, `libvips-tools`), `.github/workflows/ci.yml`
  (macOS: `brew install jpeg-turbo vips`), `tests/kit.rs`
- do:
  - tests first: the round trip of decision 11 at quality 90 for Gray,
    Rgb and opaque Rgba; Rgba with one alpha below 255 is `Unsupported`;
    quality 0 and 101 are `Invalid`; in `tests/kit.rs`,
    `aye test --no-link libturbojpeg kit/image` passes with the
    TurboJPEG tests skipped and an `Unsupported` test run.
  - `@linkOptional("libturbojpeg")`, `@cimport("turbojpeg.h")`, the
    output from the caller's allocator (`tjBufSize`,
    `TJFLAG_NOREALLOC`), the handle destroyed on every path, the
    TurboJPEG message dropped (errors are values). Settle the macOS open
    question of the decision on the macOS job (`workflow_dispatch` on the
    branch) and write the answer in the commit body.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-image`

#### P5.S7: every allocation fails once, and bad inputs
- goal: every function of the package returns `OutOfMemory` without a
  leak when any one of its allocations fails, and the bad-input corpus
  gives its expected errors.
- serves: K5, K3 (decision 11)
- depends on: P5.S6
- checkout: `git switch kit-image`
- files: `kit/image/oom_test.aye`, `kit/image/bad_test.aye` (new),
  `kit/image/testdata/bad/` (new); package code only if a test fails
- do:
  - tests first: the failing-allocator loop of decision 11 over
    `decode` (one fixture per format), `decodeScaled`, `resize`,
    `convert`, `encodePng`, and `encodeJpeg` for its own allocation;
    the files of `testdata/bad/` with the error each must give.
  - fix what fails; each fix named in `FROM.md` when it is in copied
    code (an `errdefer` missing in dweller's decoder is a finding for
    dweller too: say so in the commit body).
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-image`

#### P5.S8: the `thumb` task and its check
- goal: `tests/eval/thumb/check.sh` judges a `thumb` program in any
  language with the inputs, references and tolerance of decision 8, and
  the Aye reference written with the kit passes it (K5's program).
- serves: K5, K2 (decisions 7, 8)
- depends on: P5.S7
- checkout: `git switch kit-image`
- files: `tests/eval/thumb/` (new: `prompt.md`, `prompt.any.md`,
  `make-inputs.sh`, `compare.sh`, `check.sh`, `aye.toml.in`,
  `solution.aye/` with `main.aye` and an `aye.toml` naming
  `../../../../kit/image`), `scripts/setup-ubuntu.sh` if `libvips-tools`
  is not there yet
- do:
  - tests first: `check.sh` run on three broken programs kept in the
    commit body, not the tree (one that flips, one that swaps R and B,
    one that crashes on `cut.jpg`) fails each with a line that names the
    input and the measure; then on `solution.aye/` it passes.
  - `solution.aye/main.aye`: `readFile`, `decodeScaled`, `fit`,
    `resize`, `encodeJpeg` or `encodePng`, write, in the style an agent
    would write it. `check.sh` also runs `vipsthumbnail` through the
    same checks (`check.sh vips -`), so the tolerance is shown to accept
    the incumbent.
- verify: `sh tests/eval/thumb/check.sh tests/eval/thumb/solution.aye aye && sh tests/eval/thumb/check.sh - vips` → exit 0
- push: `kit-image`

#### P5.S9: the other languages and the eval
- goal: `scripts/eval.py --self-test` proves `thumb` in Aye, Go, Rust and
  Zig, and `--lang` runs give each agent what decision 10 says.
- serves: K2 (decision 10)
- depends on: P5.S8
- checkout: `git switch kit-image`
- files: `scripts/eval.py`, `tests/eval/build.sh`,
  `tests/eval/thumb/solution.go/`, `solution.rust/`, `solution.zig/`,
  `tests/eval/thumb/footer.<lang>.md` (new), `scripts/setup-ubuntu.sh`
  (`libpng-dev`, `zlib1g-dev` if the Zig reference needs them)
- do:
  - tests first: the self-test lists `thumb` in four languages and fails
    for the three missing references.
  - `scripts/eval.py`: a task's `footer.<lang>.md` replaces the
    language's footer in `OTHER_LANGS`; a task's `aye.toml.in` is
    written into an Aye work directory with `{kit}` replaced by the
    absolute path of `kit/`. `tests/eval/build.sh`: extra Zig flags from
    the task (`zig.flags`). References written the way each language's
    users write them (Go: `image/*` and `golang.org/x/image/draw`; Rust:
    the `image` crate; Zig: `@cImport` of `turbojpeg.h` and `png.h`).
  - one real Aye run, `python3 scripts/eval.py --runs 1 --tasks thumb --timeout 480 --keep --aye $PWD/target/release/aye`,
    ends with a result row; then `git checkout -- docs/aye-eval.md`.
- verify: `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye` → exit 0 with lines for `thumb` in `aye`, `go`, `rust` and `zig`
- push: `kit-image`

#### P5.S10: one script measures a `thumb` program
- goal: `scripts/bench/compare.sh thumb <lang> <dir>` prints decision 9's
  JSON line for a program in any of the four languages and for
  `vipsthumbnail`.
- serves: K2, K5 (measured) (decision 9)
- depends on: P5.S9
- checkout: `git switch kit-image`
- files: `scripts/bench/compare.sh`, `docs/aye-compare.md` (method of the
  media section only)
- do: the task argument (`rest_json` stays the default, so the old
  command lines work unchanged); inputs from `make-inputs.sh` once per
  run; five timed passes over the eight good inputs; peak RSS per input
  and the JPEG and PNG maxima; stripped size and `ldd` libraries; build
  seconds; packages; `vips` as a language that needs no build.
- verify: the script on the four reference solutions and on `vips`
  prints a JSON line each with every field set; the five lines go into
  the commit body.
- push: `kit-image`

#### P5.S11: four languages and libvips, three runs each, measured
- goal: `docs/aye-compare.md` has the K2 table of the media domain, and
  K5's image pipeline is measured.
- serves: K2, K5
- depends on: P5.S10
- checkout: `git switch kit-image`
- files: `docs/aye-compare.md`, `docs/aye-eval.md`
- do: one command per language, each inside 10 minutes,
  `python3 scripts/eval.py --lang <lang> --runs 3 --jobs 3 --timeout 480 --keep --tasks thumb --aye $PWD/target/release/aye`
  for `aye`, `go`, `rust`, `zig` (12 runs, no reruns), then
  `scripts/bench/compare.sh thumb` on every passing work directory and
  on `vips`. The table as in P3.S4 plus the libvips row and the columns
  of decision 9 (JPEG and PNG peak apart; output bytes per format), and
  under it what the numbers show and what they do not, each claim with
  its number, where Aye is behind included. Write beside it the expected
  peak of decision 6 against the measured one.
- verify: the table has a row per language and for libvips with every
  cell filled, `n/a (0 passes)` or `n/a (a tool)`;
  `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye` → exit 0.
- push: `kit-image`

#### P5.S12: what the code says about the language
- goal: decision 12's measurements are in `docs/decisions.md`, "The
  image package (P5)", "What landed", with each gap candidate's numbers.
- serves: K5, and the kit's method (gaps on evidence)
- depends on: P5.S11
- checkout: `git switch kit-image`, then `git merge origin/main`
- files: `docs/decisions.md`, `docs/plans/kit.md` (Findings),
  `CHANGELOG.md`
- do: count the `as` per 100 lines and the hand-written `y * stride`
  expressions in `resize.aye` and `convert.aye`; time `resize` of a
  500x375 Rgba to 256x192 in fast and safe mode, scalar and with
  `simd[4]f32` in its horizontal pass (in a scratch copy, not
  committed unless it wins); time `clampOf` against a hand clamp; take
  the compile errors of the Aye K2 runs from `docs/aye-eval.md`; split
  the Aye `thumb` time on `photo.jpg` into decode, resize, encode (a
  timed scratch build). Write "What landed (P5.S2 to P5.S11)" with what
  differs from the design, the numbers, and per candidate a sentence:
  file it in dweller's `browser/COMPILER_GAPS.md` (the main session
  does) or drop it. One `CHANGELOG.md` entry.
- verify: `cargo test --release --test kit` → exit 0, and the section
  has a number for each candidate of decision 12.
- push: `kit-image`

#### P5.S12b: JPEG scaled IDCT (only if P5.S12 says decode is most of the time)
- goal: a JPEG decoded at 1/8 uses only the DC coefficient, at 1/4 and
  1/2 a reduced IDCT, and `thumb` on `photo.jpg` gets faster by the
  measured share.
- serves: K2, K5 (decision 2: rewritten in Aye when a measurement says
  it pays)
- depends on: P5.S12, and its split of the time
- checkout: `git switch kit-image`
- files: `kit/image/jpeg*.aye`, `kit/image/FROM.md`
- do: tests first: the scaled decodes of P5.S3 keep their tolerance
  against the full decode box-shrunk; then the reduced transforms in
  `jpegStoreScaled`. Rerun `compare.sh thumb aye` on the reference and
  replace the Aye row's time in `docs/aye-compare.md` with a dated line
  for the old one.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-image`

#### P5.S13: merge `kit-image`
- where: the main session (PR, CI green on all jobs, squash merge),
  after P5.S12 (and P5.S12b when it ran). The `downstream` job runs only
  on pushes to `main`: run it on the branch with `workflow_dispatch`
  (`gh api -X POST repos/aye-lang/aye/actions/workflows/ci.yml/dispatches -f ref=kit-image`)
  before the merge, and follow the run on `main` after it until it ends.
  Then file the gap entries P5.S12 chose in dweller's list.

## Cards: P6 (K5 and K2, backprop domain)

The design is `docs/decisions.md`, "The tensor package (P6)" (points 1 to
15; read it whole before any card). All cards run on one branch,
`kit-tensor`, made in P6.S2 from `origin/main`. Every card writes its
tests first and sees them fail, then changes the code. The package is
`kit/tensor/` (`aye.toml`: `name = "tensor"`, no `[deps]`); its tests are
`test` blocks in `kit/tensor/`, run by `aye test kit/tensor` from the
repository root and by `tests/kit.rs` in CI. Nothing is copied from
dweller (decision 12). The measuring programs of P6.S1 were in `/tmp` and
are gone; a card that needs one writes it again from the decision's
description, in `/tmp`, not in the tree.

#### P6.S2: the package, `Rng`, `Param` and `TensorError`
- goal: `kit/tensor/` builds as a package with `TensorError`, `Rng` and
  `Param` of decision 4, and `aye test kit/tensor` runs in CI.
- serves: K5 (decisions 1, 4, 11)
- checkout: `git switch --create kit-tensor --no-track origin/main`
- files: `kit/tensor/` (new: `aye.toml`, `tensor.aye`, `rng.aye`,
  `param.aye`, `rng_test.aye`, `param_test.aye`), `tests/kit.rs` (new, or
  a `tensor_units` test added if P5 has merged and it exists)
- do:
  - tests first: `Rng.init(1)` gives the same first eight `uniform(0, 1)`
    values as a list in the test (record them from a reference PCG32 in
    `/tmp`, written from the PCG paper's `pcg32_random_r`, not from the
    package); `uniform` stays in `[lo, hi)` over 100,000 draws; `shuffle`
    of 0..1000 is a permutation and differs from the identity; `Param.init`
    values within +-1/sqrt(rows), grad all 0, a side of 0 is `Invalid`;
    `deinit` frees everything (the test allocator). `tests/kit.rs`:
    `aye test kit/tensor` from the root wants `; 0 failed;`, and
    `aye doc --signatures tensor` in a scratch app with a path dependency
    prints `pub struct Rng` and `pub struct Param`. See them fail.
  - the code, with the first doc lines of decision 4 word for word; the
    module comment says what the package is and shows the
    one-operation-per-line step of decision 4.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-tensor`

#### P6.S3: the tape's memory
- goal: a `Tape` owns its step memory as decision 3 says: after the first
  step of a steady loop, a step makes no allocation.
- serves: K5 (decision 3; risk R1)
- depends on: P6.S2
- checkout: `git switch kit-tensor`
- files: `kit/tensor/tape.aye` (new: `Tape.init`, `reset`, `deinit`, and
  the private bump allocator), `kit/tensor/tape_test.aye` (new)
- do:
  - tests first, with a counting allocator in the test (as
    `aye spec memory`'s `Counting`) under the tape: three steps of the
    same 32 allocations (24 of 64x128 f32, 8 of 64x10) with `reset`
    between them: step 0 allocates, steps 1 and 2 make 0 backing
    allocations; a larger step then a reset leaves exactly one block of
    the high-water size; `deinit` frees all (test allocator); every
    allocation failing once over init, two steps and deinit
    (`checkAllocationFailures`) leaks nothing.
  - overflow blocks during a step from the caller's allocator; `reset`
    frees them and replaces the block by one of the sum when there were
    any; alignment as asked, at most 16. The node list (`List`) is
    cleared, not freed, at `reset`. Write in the commit body the
    allocations per step against `std.heap.Arena` (31 in P6.S1).
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-tensor`

#### P6.S4: `Var` and the forward operations
- goal: `input`, `param`, `matmul` (the plain loop-order kernel),
  `addRow`, `relu`, `crossEntropy`, `value`, `rows`, `cols` and
  `argmaxRows` compute the right values and refuse wrong shapes.
- serves: K5 (decisions 2, 3, 4)
- depends on: P6.S3
- checkout: `git switch kit-tensor`
- files: `kit/tensor/var.aye`, `kit/tensor/ops.aye`,
  `kit/tensor/kernel.aye` (the oracle kernel), `kit/tensor/ops_test.aye`
  (new)
- do:
  - tests first: each operation on small hand-computed cases (a 2x3 times
    3x2 matmul; `addRow` of a 1x3 row; `relu` of negatives, 0 and
    positives; `crossEntropy` of logits with a known answer and of logits
    near 1e4, which must not overflow; `argmaxRows` with ties taking the
    first); every shape rule of decision 4 returns `Shape` and records
    nothing (the tape's node count is unchanged); a label `>= cols` is
    `Invalid`; a `Var` used after `reset` gives `Invalid` and an empty
    `value()`.
  - the operations record their node (kind, operands, output) and
    allocate their output from the tape; the softmax subtracts the row
    maximum and computes in f64 through `std.math.exp` (decision 14's
    second obstacle: count the casts it needs).
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-tensor`

#### P6.S5: `backward` and the finite-difference checks
- goal: `Tape.backward` adds the gradient of a 1x1 loss into every
  param's `grad`, and each operation's gradient matches central
  differences within decision 6's tolerance.
- serves: K5 (decision 6 (a))
- depends on: P6.S4
- checkout: `git switch kit-tensor`
- files: `kit/tensor/backward.aye` (new), `kit/tensor/grad_test.aye` (new)
- do:
  - tests first: for `matmul` (both operands; the three forms NN, TN, NT
    through a transposed input), `addRow` (both), `relu` (inputs at least
    0.1 from 0) and `crossEntropy`: loss `sum(out * W)` with a fixed
    random `W` summed in the test, eps 1e-2, tolerance 1e-3 of
    `max(1, |analytic|)`, on the shapes of decision 6; one test flips the
    sign of one gradient element in a copy and asserts that the check
    fails it; a param used twice in a step gets the sum of both paths;
    `backward` of a non-1x1 is `Shape`; a second `backward` without an
    optimizer step doubles `grad`.
  - gradients in reverse node order into tape memory; params' gradients
    added into `Param.grad`.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-tensor`

#### P6.S6: `Adam` and the fixed-seed training run
- goal: `Adam` of decision 4 updates params and zeroes grads, and a
  fixed-seed run on two spirals reaches its recorded loss.
- serves: K5 (decisions 2, 6 (b); risks R3, R7)
- depends on: P6.S5
- checkout: `git switch kit-tensor`
- files: `kit/tensor/adam.aye` (new), `kit/tensor/train_test.aye` (new)
- do:
  - tests first: one Adam step on a hand-computed 1x2 param (the first
    step moves each weight by `lr` times the sign of its gradient); grads
    are 0 after `step`; the spirals of decision 6 (b) (512 points from
    `Rng` seed 7, 2-16-16-2, 300 steps of batch 64, lr 1e-2): training
    accuracy at least 0.95, and the step-300 loss within 1% of the value
    recorded in the test (run it once, write the value, see the test pass
    and fail with the value moved by 2%).
  - write in the commit body the run's time under `aye test` (debug) and
    `--mode fast`, and the loss.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-tensor`

#### P6.S7: the `simd` kernel
- goal: `matmul` uses decision 5's `blocked` kernel (4 x 16 outputs in
  `simd[8]f32`, Aᵀ·B by strides, A·Bᵀ through a transposed copy in tape
  memory), equal to the oracle kernel on every shape.
- serves: K5, K2 (decision 5; risk R2)
- depends on: P6.S6
- checkout: `git switch kit-tensor`
- files: `kit/tensor/kernel.aye`, `kit/tensor/kernel_test.aye` (new)
- do:
  - tests first: blocked against the oracle (within 1e-5 relative; the
    sums are in a different order) in NN, TN and NT for every m, n, k in
    1..=17 and for 64x128x128, 128x64x10, 13x17x31; the finite-difference
    tests of P6.S5 run on the blocked kernel too.
  - the kernel. Then, in `/tmp`, a program timing the package's `matmul`
    on decision 5's eight products for 2,000 steps (`--mode fast`), the
    GFLOP/s in the commit body beside P6.S1's 18 to 22 for the
    benchmark; and the `-Wpsabi` warnings `aye build` prints for a
    program that imports the package (decision 14, obstacle 3).
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-tensor`

#### P6.S8: every allocation fails once, and bad inputs
- goal: one training step survives every allocation failing once, and
  every misuse of decision 4 gives its error value, never a panic.
- serves: K5, K3 (decisions 3, 6 (c); risk R5)
- depends on: P6.S7
- checkout: `git switch kit-tensor`
- files: `kit/tensor/oom_test.aye`, `kit/tensor/bad_test.aye` (new);
  package code only if a test fails
- do:
  - tests first: decision 6 (c)'s `checkAllocationFailures` loop over
    params, tape, Adam, two steps and every `deinit`; `Param.init`,
    `Adam.init` and `argmaxRows` alone; bad inputs: each operation with
    each wrong shape, empty (0-row) inputs, a label of 10 for 10 classes,
    `input` with `data.len` off by one, a stale `Var` in each operation,
    `Adam.init` with an empty param list.
  - fix what fails; name each fix in the commit body.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-tensor`

#### P6.S9: the `train` task and its check
- goal: `tests/eval/train/check.sh` judges a `train` program in any
  language with decision 7's data, threshold and time limit, and the Aye
  reference written with the package passes it (K5's program).
- serves: K5, K2 (decision 7; risk R4)
- depends on: P6.S8
- checkout: `git switch kit-tensor`
- files: `tests/eval/train/` (new: `prompt.md`, `prompt.any.md`,
  `gen.py`, `accuracy.py`, `check.sh`, `aye.toml.in`, `solution.aye/`
  with `main.aye` and an `aye.toml` naming `../../../../kit/tensor`,
  `reference/torch_train.py`, `reference/numpy_train.py`)
- do:
  - tests first: `check.sh` on three broken programs kept in the commit
    body, not the tree (a linear model; one with the gradient sign
    flipped; one that reads labels one row off) fails each with a `FAIL
    accuracy` line naming the number; then on `solution.aye/` it passes.
  - `gen.py` as decision 7 (the seed, the teacher, the balance, 3
    decimals, the SHA-256 guard of decision 11); `solution.aye/main.aye`
    in the style an agent would write it (read, shuffle per epoch, batch
    64, Adam 1e-3, 10 epochs, predict in batches of 1,000);
    `check.sh - pytorch` and `check.sh - numpy` run the two scripts
    (PyTorch from the bench venv of P6.S11 if present, else skipped with
    a line). The commit body gives the check's total time and the Aye
    reference's accuracy, time and peak RSS against decision 3's 30 MB.
- verify: `sh tests/eval/train/check.sh tests/eval/train/solution.aye aye && sh tests/eval/train/check.sh - numpy` → exit 0
- push: `kit-tensor`

#### P6.S10: the other languages and the eval
- goal: `scripts/eval.py --self-test` proves `train` in Aye, Go, Rust and
  Zig, and `--lang` runs give each agent what decision 9 says.
- serves: K2 (decision 9)
- depends on: P6.S9
- checkout: `git switch kit-tensor`
- files: `tests/eval/train/solution.go/`, `solution.rust/`,
  `solution.zig/`, `tests/eval/train/footer.<lang>.md`,
  `tests/eval/train/zig.flags` (`-lc -lopenblas`), `scripts/eval.py` and
  `tests/eval/build.sh` only where P5's task plumbing (footers,
  `aye.toml.in`, `zig.flags`) is not on the branch yet,
  `scripts/setup-ubuntu.sh` (`libopenblas-dev`)
- do:
  - tests first: the self-test lists `train` in four languages and fails
    for the three missing references.
  - references written the way each language's users write them (Go:
    gonum `mat`; Rust: `ndarray`; Zig: `cblas_sgemm` through
    `@cImport`), each passing `check.sh`. If P5's plumbing has not
    merged, take it from `origin/kit-image` by cherry-pick of its eval
    commits and say which in the commit body.
  - one real Aye run, `python3 scripts/eval.py --runs 1 --tasks train --timeout 480 --keep --aye $PWD/target/release/aye`,
    ends with a result row; then `git checkout -- docs/aye-eval.md`.
- verify: `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye` → exit 0 with lines for `train` in `aye`, `go`, `rust` and `zig`
- push: `kit-tensor`

#### P6.S11: one script measures a `train` program
- goal: `scripts/bench/compare.sh train <lang> <dir>` prints decision 8's
  JSON line for a program in any of the four languages and for the
  PyTorch and NumPy scripts at one thread and at all cores.
- serves: K2, K5 (measured) (decisions 8, 10)
- depends on: P6.S10
- checkout: `git switch kit-tensor`
- files: `scripts/bench/compare.sh`, `docs/aye-compare.md` (method of the
  backprop section only)
- do: the task argument as P5.S10 added it (or add it, `rest_json`
  staying the default); data from `gen.py` once per run; three timed runs
  of the whole program; wall and CPU seconds, peak RSS, accuracy;
  stripped size and `ldd` libraries; build seconds; packages; `pytorch1`,
  `pytorchN`, `numpy1`, `numpyN` as languages that need no build, run in
  a venv the script makes (`torch==2.15.0` from the CPU index, `numpy`),
  whose installed size goes into the JSON as `install_bytes`.
- verify: the script on the four reference solutions and on the four
  script rows prints a JSON line each with every field set; the eight
  lines go into the commit body.
- push: `kit-tensor`

#### P6.S12: four languages and PyTorch, three runs each, measured
- goal: `docs/aye-compare.md` has the K2 table of the backprop domain,
  and K5's trained network is measured.
- serves: K2, K5
- depends on: P6.S11
- checkout: `git switch kit-tensor`
- files: `docs/aye-compare.md`, `docs/aye-eval.md`
- do: one command per language, each inside 10 minutes,
  `python3 scripts/eval.py --lang <lang> --runs 3 --jobs 3 --timeout 480 --keep --tasks train --aye $PWD/target/release/aye`
  for `aye`, `go`, `rust`, `zig` (12 runs, no reruns), then
  `scripts/bench/compare.sh train` on every passing work directory and on
  the four script rows. The table as P5.S11's plus the accuracy and CPU
  time columns, the PyTorch and NumPy rows marked as written by hand,
  and under it what the numbers show and what they do not, each claim
  with its number, where Aye is behind included, and decision 9's
  fairness paragraph checked against what the agents actually used.
  Write beside it decision 3's expected peak (30 MB) against the measured.
- verify: the table has a row per language and per script row with every
  cell filled, `n/a (0 passes)` or `n/a (written by hand)`;
  `python3 scripts/eval.py --self-test --aye $PWD/target/release/aye` → exit 0.
- push: `kit-tensor`

#### P6.S13: what the code says about the language
- goal: decision 14's measurements are in `docs/decisions.md`, "The
  tensor package (P6)", "What landed", with a number for each obstacle.
- serves: K5, and the kit's method (gaps on evidence)
- depends on: P6.S12
- checkout: `git switch kit-tensor`, then `git merge origin/main`
- files: `docs/decisions.md`, `docs/plans/kit.md` (Findings),
  `CHANGELOG.md`
- do: count the `as` per 100 lines of `kit/tensor` and of the Aye
  agents' programs; the lines of the agents' training steps against
  `torch_train.py`'s; the compile errors of the Aye K2 runs (E0061 among
  them) from `docs/aye-eval.md`; split the Aye `train` time on the
  reference into reading, matmul, the other operations and Adam (a timed
  scratch build); time `crossEntropy` with `std.math.exp` in f64 against
  `expf` through `@cimport("math.h")`; the kernel with
  `--cflags "-march=x86-64-v3"` on the whole run. Write "What landed
  (P6.S2 to P6.S12)": what differs from the design, the numbers, per
  obstacle a sentence (file it in dweller's `browser/COMPILER_GAPS.md`,
  which the main session does, or drop it), and whether P6.S13b runs. One
  `CHANGELOG.md` entry.
- verify: `cargo test --release --test kit` → exit 0, and the section
  has a number for each obstacle of decision 14.
- push: `kit-tensor`

#### P6.S13b: OpenBLAS when installed (only if P6.S13 says matmul is more than half of the Aye time and the Aye row is behind Go or Rust on time)
- goal: `matmul` calls `cblas_sgemm` (one thread) where OpenBLAS is
  installed and the Aye kernel elsewhere, and the Aye row's time is
  measured both ways.
- serves: K2, K5 (decision 5: a C library when the measurement says it
  pays)
- depends on: P6.S13, and its split of the time
- checkout: `git switch kit-tensor`
- files: `kit/tensor/kernel.aye`, `kit/tensor/kernel_test.aye`,
  `.github/workflows/ci.yml` (macOS: `brew install openblas` if the job
  needs it), `docs/aye-compare.md`
- do: tests first: the kernel tests of P6.S7 run against both paths
  (`aye test --no-link openblas kit/tensor` in `tests/kit.rs` as well);
  then `@linkOptional("openblas")`, `@cimport("cblas.h")`,
  `openblas_set_num_threads(1)` once. Rerun `compare.sh train aye` on the
  reference with and without `--no-link openblas`; the table gets the
  second as a dated line, the stripped size and `ldd` libraries of both.
- verify: `cargo test --release --test kit` → exit 0
- push: `kit-tensor`

#### P6.S14: merge `kit-tensor`
- where: the main session (PR, CI green on all jobs, squash merge),
  after P6.S13 (and P6.S13b when it ran). Run the macOS job on the branch
  before the merge (risk R3: the recorded loss on arm64), and the
  `downstream` job with `workflow_dispatch`
  (`gh api -X POST repos/aye-lang/aye/actions/workflows/ci.yml/dispatches -f ref=kit-tensor`);
  follow the run on `main` after the merge until it ends. If `kit-image`
  merged first, `tests/kit.rs`, `scripts/eval.py`,
  `scripts/bench/compare.sh` and `scripts/setup-ubuntu.sh` are merged by
  hand, keeping both tasks. Then file the gap entries P6.S13 chose in
  dweller's list.
