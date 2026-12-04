# Aye AI-writability eval

- Date: 2026-12-03 and 2026-12-04; model: `sonnet` (`claude -p`); runs per task: 3. The `thumb` rows (all four languages) are the second round, P5.S11c (2026-12-04, branch `kit-image`, after P5.S11b's `dimensions` and `thumbnail` and the tenth input `wide.jpg`), at most 30 turns with `--timeout 480`; the first round's rows (P5.S11) are in `docs/aye-compare.md` (The media domain, First round) and in this file at commit `bbc5eee`. The `rest_json` rows (all four languages) ran at most 30 turns with `--timeout 480`: aye in P3.S9 (commit `6ae485c`, P3.S8's short `aye doc --signatures`), go, rust and zig in P3.S6 (commit `eb653b9`, standard library readable). The seeded tasks edit_web, edit_http, grow_iter and oom_paths are P2.S7 (commit `a8ecfc3`), at most 50 turns; cli_grep, file_lines, http_hello, json_total and word_freq are from 2026-10-11 (commit `0a3cca7`), at most 30 turns. The aye `rest_json` rows replace P3.S4's (in this file at commit `fb37231`); the Findings sections below describe earlier runs, not the P3.S9 or P5.S11c rows. P3.S9 also ran the nine other aye tasks once each; those single runs are not in this table, `docs/aye-agent-cost.md` (After P3.S8) has them and compares them with the rows here.
- aye: `/home/user/aye/target/release/aye`, from commit `9be90a9` of `kit-image` for the `thumb` rows (built 2026-12-04 03:56; the kit is `kit/image` of that commit), `6ae485c` of its checkout for the `rest_json` rows (`agent-cost-fix` with `main` fb37231 merged, built 2026-12-03 19:02) and `a8ecfc3` for the seeded tasks (built 2026-12-03 14:12); the 2026-10-11 rows used a local build from `0a3cca7` (built 2026-10-11 16:55).
- Each run: a fresh agent in an empty short dir under `/tmp/aye-eval/`, tools Write, Edit, Read and `Bash(aye *)`; it learns Aye from `aye spec`, `aye check`, `aye explain`. The task's `tests/eval/<task>/check.sh` judges its `main.aye`. A task with `start/` asks for a change instead: the dir starts as a copy of `start/`, Grep and Glob are allowed too, `check.sh` judges the changed dir, the change is in `<task>-<run>.diff`.
- Lang other than `aye` (`--lang go|rust|zig`, tasks with `prompt.any.md`): the agent gets the language-neutral prompt and `Bash(go *)`, `Bash(cargo *)` or `Bash(zig *)` instead of `aye`; `check.sh <dir> <lang>` builds it with `tests/eval/build.sh`; the check calls column counts `go build`/`vet`, `cargo build`/`check`/`clippy`, or `zig build-exe`/`ast-check`/`build`/`test`. Its toolchain's standard library source (`go env GOROOT`, `rustc --print sysroot` with rust-src, `zig env`'s `std_dir`) is added with `--add-dir`, readable by Read, Grep and Glob and denied to Edit and Write; A task's `readable.<lang>` adds more paths that agent may read the same way (files by a Read rule, dirs by `--add-dir`, all denied to Edit and Write; `thumb`'s `readable.zig` gives Zig `/usr/include` for the C headers); reads of them count as std reads. `results.json` has each run's `std_reads` (the `thumb` Zig runs: 6, 4, 7).
- Error codes: the compiler error codes in the results of the agent's failed `aye` calls, with counts.
- Rerun: `python3 scripts/eval.py --runs 1` (`--tasks a,b`, `--aye <binary>`); `--self-test` checks the tasks. Transcripts: `thumb` aye `target/eval/20261204-035905/`, go `-035956/`, rust `-040102/`, zig `-040300/` (P5.S11c); aye `rest_json` `target/eval/20261203-190400/` (P3.S9); go, rust and zig `-180632/`, `-180647/`, `-180723/` (P3.S6); the seeded tasks `-141429/` (P2.S7); the 2026-10-11 rows `target/eval/20261011-165518/` (not in git).

| Task | Lang | Run | Pass | Check calls | Turns | Input tokens | Output tokens | Cost (USD) | Wall (s) | Refused calls | std modules | Error codes | End |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cli_grep | aye | 1 | yes | 2 | 12 | 145,811 | 1,516 | 0.11 | 33 | 0 | std.fs std.heap std.mem std.os std.text |  | success |
| cli_grep | aye | 2 | yes | 2 | 11 | 144,975 | 1,574 | 0.11 | 32 | 0 | std.fs std.heap std.mem std.os std.text |  | success |
| cli_grep | aye | 3 | yes | 1 | 11 | 125,060 | 1,524 | 0.11 | 30 | 0 | std.fs std.heap std.log std.mem std.os std.text |  | success |
| file_lines | aye | 1 | yes | 2 | 17 | 220,271 | 2,655 | 0.14 | 46 | 0 | std.fs std.heap std.log std.mem std.os std.text |  | success |
| file_lines | aye | 2 | yes | 1 | 11 | 146,489 | 1,972 | 0.12 | 33 | 0 | std.fs std.heap std.log std.mem std.os std.text |  | success |
| file_lines | aye | 3 | yes | 1 | 18 | 215,905 | 2,872 | 0.12 | 52 | 0 | std.fs std.heap std.log std.mem std.os std.text |  | success |
| http_hello | aye | 1 | yes | 2 | 8 | 91,792 | 1,518 | 0.10 | 25 | 0 | std.heap std.http std.log std.mem std.os std.text |  | success |
| http_hello | aye | 2 | yes | 2 | 8 | 114,469 | 1,470 | 0.10 | 26 | 0 | std.heap std.http std.log std.mem std.os std.text |  | success |
| http_hello | aye | 3 | yes | 2 | 8 | 114,544 | 1,541 | 0.10 | 27 | 0 | std.heap std.http std.log std.mem std.os std.text |  | success |
| json_total | aye | 1 | yes | 2 | 13 | 279,988 | 9,033 | 0.22 | 86 | 0 | std.fs std.heap std.list std.mem std.os std.text |  | success |
| json_total | aye | 2 | yes | 1 | 13 | 197,425 | 9,979 | 0.23 | 96 | 0 | std.fs std.heap std.list std.mem std.os std.text |  | success |
| json_total | aye | 3 | yes | 1 | 10 | 165,639 | 2,432 | 0.12 | 44 | 0 | std.fs std.heap std.json std.mem std.os std.text |  | success |
| word_freq | aye | 1 | yes | 1 | 9 | 84,997 | 1,662 | 0.09 | 32 | 0 | std.fs std.heap std.map std.sort |  | success |
| word_freq | aye | 2 | yes | 0 | 8 | 85,062 | 1,702 | 0.09 | 31 | 0 | std.fs std.heap std.map std.mem std.sort |  | success |
| word_freq | aye | 3 | yes | 1 | 9 | 84,997 | 1,614 | 0.09 | 35 | 0 | std.fs std.heap std.map std.sort |  | success |
| edit_web | aye | 1 | yes | 1 | 13 | 144,746 | 2,394 | 0.14 | 25 | 0 | std.fs std.heap std.http std.mem std.net std.os std.text std.thread |  | success |
| edit_web | aye | 2 | yes | 1 | 13 | 144,950 | 2,516 | 0.14 | 25 | 0 | std.fs std.heap std.http std.mem std.net std.os std.text std.thread |  | success |
| edit_web | aye | 3 | yes | 1 | 12 | 144,857 | 2,674 | 0.14 | 26 | 0 | std.fs std.heap std.http std.mem std.net std.os std.text std.thread |  | success |
| edit_http | aye | 1 | yes | 1 | 10 | 193,107 | 1,869 | 0.20 | 18 | 0 | std.heap std.http std.list std.mem std.net std.os std.sync std.text std.thread std.time |  | success |
| edit_http | aye | 2 | yes | 1 | 10 | 191,690 | 1,970 | 0.20 | 20 | 0 | std.heap std.http std.list std.mem std.net std.os std.sync std.text std.thread std.time |  | success |
| edit_http | aye | 3 | yes | 1 | 10 | 191,536 | 1,855 | 0.20 | 19 | 0 | std.heap std.http std.list std.mem std.net std.os std.sync std.text std.thread std.time |  | success |
| grow_iter | aye | 1 | yes | 2 | 22 | 330,090 | 5,504 | 0.20 | 54 | 0 | std.fs std.heap std.list std.log std.map std.mem std.os std.text | E0033 | success |
| grow_iter | aye | 2 | yes | 1 | 14 | 214,649 | 4,528 | 0.16 | 42 | 0 | std.fs std.heap std.list std.log std.mem std.os std.text |  | success |
| grow_iter | aye | 3 | yes | 1 | 17 | 196,613 | 4,893 | 0.18 | 44 | 0 | std.fs std.heap std.list std.log std.map std.mem std.os std.text |  | success |
| oom_paths | aye | 1 | yes | 1 | 5 | 53,670 | 1,016 | 0.08 | 11 | 0 | std.list std.mem std.text |  | success |
| oom_paths | aye | 2 | yes | 1 | 5 | 53,643 | 984 | 0.08 | 12 | 0 | std.list std.mem std.text |  | success |
| oom_paths | aye | 3 | yes | 1 | 5 | 53,655 | 1,084 | 0.08 | 14 | 0 | std.list std.mem std.text |  | success |
| rest_json | aye | 1 | yes | 1 | 9 | 114,282 | 3,240 | 0.14 | 26 | 0 | std.heap std.http std.json std.list std.mem std.os std.sync std.text |  | success |
| rest_json | aye | 2 | yes | 1 | 7 | 118,583 | 2,980 | 0.15 | 24 | 0 | std.heap std.http std.json std.list std.log std.mem std.os std.sync std.text |  | success |
| rest_json | aye | 3 | yes | 1 | 6 | 89,367 | 3,237 | 0.15 | 26 | 0 | std.heap std.http std.json std.list std.mem std.os std.sync std.text |  | success |
| rest_json | go | 1 | yes | 1 | 4 | 27,617 | 1,343 | 0.03 | 11 | 0 | – |  | success |
| rest_json | go | 2 | yes | 1 | 4 | 27,822 | 1,573 | 0.04 | 12 | 0 | – |  | success |
| rest_json | go | 3 | yes | 1 | 4 | 18,163 | 1,515 | 0.03 | 12 | 0 | – |  | success |
| rest_json | rust | 1 | yes | 1 | 5 | 28,994 | 2,903 | 0.06 | 29 | 0 | – |  | success |
| rest_json | rust | 2 | yes | 1 | 5 | 28,830 | 2,788 | 0.06 | 23 | 0 | – |  | success |
| rest_json | rust | 3 | yes | 1 | 5 | 40,373 | 2,939 | 0.06 | 25 | 0 | – |  | success |
| rest_json | zig | 1 | yes | 1 | 13 | 87,468 | 4,658 | 0.11 | 62 | 0 | – |  | success |
| rest_json | zig | 2 | yes | 1 | 18 | 118,573 | 5,955 | 0.14 | 68 | 0 | – |  | success |
| rest_json | zig | 3 | yes | 1 | 22 | 188,154 | 7,662 | 0.17 | 85 | 0 | – |  | success |
| thumb | aye | 1 | yes | 1 | 13 | 257,940 | 3,029 | 0.16 | 29 | 0 | std.fs std.heap std.mem std.os std.path std.text |  | success |
| thumb | aye | 2 | yes | 2 | 12 | 211,076 | 3,306 | 0.15 | 27 | 0 | std.fs std.heap std.mem std.os std.text | E0037 | success |
| thumb | aye | 3 | yes | 2 | 11 | 190,992 | 2,936 | 0.14 | 25 | 0 | std.fs std.heap std.mem std.os std.path std.text |  | success |
| thumb | go | 1 | yes | 2 | 7 | 63,477 | 7,421 | 0.12 | 46 | 1 | – |  | success |
| thumb | go | 2 | yes | 1 | 5 | 45,263 | 4,906 | 0.09 | 33 | 0 | – |  | success |
| thumb | go | 3 | yes | 1 | 5 | 47,622 | 4,878 | 0.08 | 34 | 0 | – |  | success |
| thumb | rust | 1 | yes | 1 | 6 | 47,458 | 6,491 | 0.11 | 65 | 1 | – |  | success |
| thumb | rust | 2 | yes | 1 | 6 | 55,321 | 11,751 | 0.18 | 73 | 1 | – |  | success |
| thumb | rust | 3 | no | 1 | 6 | 45,366 | 5,437 | 0.10 | 59 | 1 | – |  | success |
| thumb | zig | 1 | yes | 4 | 18 | 248,675 | 18,459 | 0.32 | 137 | 0 | – |  | success |
| thumb | zig | 2 | yes | 3 | 11 | 129,081 | 15,802 | 0.25 | 115 | 0 | – |  | success |
| thumb | zig | 3 | yes | 4 | 21 | 218,152 | 18,825 | 0.32 | 146 | 0 | – |  | success |

Passed 50 of 51 runs.

## Findings (2026-12-03, seeded tasks, 3 runs per task, `eval-edit-tasks` a8ecfc3)

The four seeded tasks (P2.S7): `edit_web`, `edit_http`, `grow_iter`,
`oom_paths`, 3 runs each, `--max-turns 50 --timeout 480`, model `sonnet`,
aye built from a8ecfc3 (`eval-edit-tasks` with `main` 889a6b7 merged, so
with the `if` expression). The header above names only the last of the four
commands; the rows of the five small tasks are the 2026-10-11 runs, on an
older binary (their Error codes cell is empty because that column did not
exist then). Transcripts and diffs: `target/eval/20261203-141238/`
(edit_web), `-141308/` (edit_http), `-141331/` (grow_iter), `-141429/`
(oom_paths), not in git. **3 runs per task is a small sample**: a 3 of 3
says the task is passable, not that the pass rate is high.

Per task (pass; median turns, input tokens, output tokens, wall; cost of
the 3 runs; error codes):

- edit_web: 3 of 3; 13 turns, 144,857 in, 2,516 out, 25 s; 0.42 USD; none.
- edit_http: 3 of 3; 10 turns, 191,690 in, 1,869 out, 19 s; 0.60 USD; none.
- grow_iter: 3 of 3; 17 turns, 214,649 in, 4,893 out, 44 s; 0.54 USD;
  E0033 once (run 1).
- oom_paths: 3 of 3; 5 turns, 53,655 in, 1,016 out, 12 s; 0.24 USD; none.

12 of 12 runs passed, with 13 `aye check` calls in all and one compile
error. Cost: 1.80 USD for the 12 seeded runs (median 0.15 per run), beside
1.85 USD for the 15 runs of the five small tasks in the table (median 0.11
per run, 2026-10-11; rest_json has no row and no recorded cost). Zero
refused calls.

- **grow_iter: no run wrote the trap shape, so nothing had to catch it.**
  All three `.diff`s build the expanded checklist as a *separate* `Outline`
  (`expand` returns a new one in runs 1 and 3; run 2 builds one and moves
  its `nodes` into `self`): they read nodes from the source list and
  `append` (through `add`) only to the other list, and each read takes a
  `Node` by value (`let n = src.nodes.items()[i]`). No pointer or slice of
  a `List` is kept across an `append` to the same `List`. The trap
  (`trap/`: in-place expansion that appends copies while walking
  `self.nodes.items()`) is rejected by `check.sh` in the self-test; in
  these runs `check.sh` ran in debug + AddressSanitizer mode and reported
  nothing. Run 1 met E0033 (assign to `self.badName` through a read-only
  `*Outline`), fixed by `*mut` as the message says, one extra check;
  runs 1 and 3 used `std.map.StrMap` for the template names, run 2 a
  `List(usize)` and a linear search.
- **oom_paths: all three runs wrote the same eight lines**: `var out =
  Config.init(alloc)`, `errdefer out.deinit()`, then `out.set` for each
  entry of `self` and of `over`. All have the `errdefer`, and no
  `out_of_memory_at_N` case failed (N = 0..19 all `ok`), nor any other
  case. The existing `set` already copies, lowercases and frees on its own
  error, so the only thing the task can catch is a missing `errdefer` (that
  is exactly `trap/`); each run needed 2 tool calls of reading
  (`conf/conf.aye`, `aye spec`), one Edit, one `aye check`: 5 turns.
- **edit_web: 5 of 12-13 turns were reading before the first edit**, the
  same five calls in all runs: `aye spec`, a Glob, one Grep
  (`Method|Other|Allow|405`), Read `web/route.aye` and `web/serve.aye`. No
  run ran `aye doc --signatures web`, which the prompt suggests; the Grep
  found the places instead.
- **edit_http: 3 of 10 turns were reading before the first edit**: Read
  `http/http.aye`, `aye spec`, one Grep (`Server {`, `Open {`, the worker
  field).
- **The runs of a task are near-copies.** Same reading sequence in each
  run of edit_web, edit_http and oom_paths, turn counts within one, and
  identical code in oom_paths. Three runs here show little of the spread
  an agent has; they say more about the task than about Aye.

What the data does and does not show:

- K1: the four seeded tasks pass 3 of 3 each, so they do not separate a
  good change from a bad one at this sample; none of them pushed an agent
  into a compile-error loop (one error in 12 runs).
- K3: in 6 runs of the two memory tasks the agents did not write either
  memory bug the tasks were made to catch. That does not show the checks
  are not needed; it shows these prompts do not lead agents into the bug.
  The backlog item "function-local check for a pointer or slice kept
  across a call that grows its container" has no case from these runs.

Proposed steps (out of P2.S7's scope):

- P2.S9 make `oom_paths` need its own error path: a variant where the
  result cannot be built with `set` alone (for example the result also
  keeps a list of the overridden keys, allocated in `overlay`). Verify:
  `--self-test` passes with a new `trap/` that frees only part on error,
  and 3 runs show whether any agent leaves a leak.
- P2.S10 make `grow_iter` invite in-place growth: a prompt that asks for
  an in-place `expand(self)` on a large checklist without a second copy
  (for example a memory bound in `check.sh`). Verify: `--self-test`
  passes; 3 runs, and the `.diff`s say how many kept an `items()` slice
  across `append`.

## Findings (2026-10-11, 3 runs per task, `main` 0a3cca7)

15 of 15 runs passed; median 11 turns (mean 11.1, was 15.1) and 1 `aye check`
call per run (21 calls in all, same as 2026-10-10). Input tokens fell from
about 3.41M to 2.22M (-35%), cost from 2.47 to 1.85 USD, median wall time
33 s. Zero refused calls (was 15). Transcripts:
`target/eval/20261011-165518/`.

Median turns per task (2026-10-10 in brackets): cli_grep 11 (19),
file_lines 17 (12), http_hello 8 (12), json_total 13 (11), word_freq 9 (12).
file_lines and json_total did not improve; see below.

- **The core now arrives whole.** `aye spec` printed 26,951 bytes in all 15
  runs, no "Output too large", no `Read` of a saved file, no `aye spec all`,
  no `aye spec --help`. Reading was `aye spec` plus 2-4 named sections
  (`std.fs` 12 runs, `std.text` 12, `std.os` 9, `std.json` 3 and `std.http` 3
  via `aye doc --signatures`, `std.map`/`std.sort` 3 each, `std.mem` 2,
  `std.log` 2, `std.list` 2).
  Unknown section names: `aye spec cli` (1), `aye spec 14` (1); the first
  printed no module list that the agent acted on, it moved on.
- **`std.http` now reached 3 of 3 http_hello runs** (was 1 of 3); all three
  wrote the program in one Write and passed with 8 turns. No guessed std
  module names at all (was 6 runs), so O1.15 had nothing to do this time.
- **Compile errors almost vanished:** 1 error in 15 runs, E0006 `found
  return` (a `return` as a match-arm expression, json_total run 1), fixed in
  one edit. No E0002 (`;`), no E0022, no `and`/`or`; `aye fix` was used 0
  times and was not needed. The E0006/E0022 hints and `;` removal are
  therefore untested here, not disproved.
- **What still costs turns, ranked:**
  1. **`std.log.err` prefixes `error: `** (4 runs: cli_grep 1, 2; file_lines
     1, 3). The agents ran the usage/missing-file case, saw `error: usage:
     ...`, and rewrote to `std.fs.stderr().write` (file_lines 3 wrote a
     4-edit `eprint` helper: 17-18 turns, the two highest in the run). The
     checks accept the prefix, so this is polish the agents added, but it is
     6-9 turns per affected run.
  2. **Probing `aye check` before the program exists** (3 runs, http_hello
     1-3: `aye check main.aye` on a missing file, `aye check /dev/null`
     twice). Wasted checks, 1 turn each; they are why http_hello shows 2
     checks.
  3. **json_total hand-parses JSON in 2 of 3 runs.** All three read the
     `std.json` signatures, but runs 1 and 2 (9.0k and 10.0k output tokens,
     86-96 s) wrote their own parser (hex helpers, escapes) and never
     imported `std.json`; run 3 used it (2.4k tokens). 2026-10-10 was 3 of
     3 using `std.json`, so this is a regression; the signatures may not
     show how to get a decoded string out of a `Value`.
  4. **`return` in a match arm** (1 run, E0006 without a fix hint).
- **Harness:** the short `/tmp/aye-eval/<stamp>/<task>-<n>` dir (O1.11a)
  removed the mistyped-path refusals. Note the 2026-10-11 binary was built
  from `0a3cca7`; `main` moved while the run was in flight.

Proposed cards:

- O1.17 (done as O1.18a: `std.log.line`) `std.log.err` / stderr line helper: either document the `error: `
  prefix in the §15 `std.log` line, or add `std.fs.eprintln` (no prefix).
  Verify: rerun cli_grep and file_lines x3; zero `std.fs.stderr` rewrites.
- O1.18 E0006 on `return`/`break` in a match arm names the fix ("use a
  block: `_ => { return x }`", or allow it). Verify: `aye check` on a
  fixture shows the hint; one test in the diagnostics suite.
- O1.19 `aye check` on a missing file says "cannot read main.aye" plus
  "write it first; `aye spec` shows the entry point" (low value; skip if
  the probe stays 3 of 15). Verify: unit test of the message.
- O1.20 Find why runs 1 and 2 skipped `std.json` (read the transcripts'
  reasoning) and add a short `std.json` example (parse, get string/number)
  to the spec core or the §15 line. Verify: json_total x3 output tokens under 4k
  per run.

### rest_json (2026-10-11, O13 server gate)

3 of 3 runs passed, 10-11 turns, 1 clean `aye check` call each (no
compile-error round), 34-37 s; `target/eval/20261011-181047/`. Each run read
`aye spec`, `aye doc --signatures std.http` and `std.json`, then 3-4 named
sections (`aye spec std.sync`, `std.list`, `std.heap`, `aye doc --signatures
std.text`; run 3 also `std.os`). That reading, 6-8 Bash calls before the
first Write, is what cost the turns; the one Write and the one check were
cheap. The prompt names `aye doc --signatures`, because the harness system
prompt lists only `aye spec`, `check` and `explain`.

## Findings (2026-10-10, 3 runs per task, `main` c96dc27)

15 of 15 runs passed; median 12 turns and 1 `aye check` call per run
(2026-10-08: 7-15 turns, 1-3 checks). What still costs turns, by
transcript (`target/eval/20261010-170713/`):

- **The spec core does not reach the agent.** `aye spec` is 38.6 KB;
  Claude Code's Bash tool shows at most about 30 KB inline and saved the
  rest to a file ("Output too large (38.6KB). Full output saved to
  ...tool-results/..."). Every run then tried to `Read` that file, which
  `--restricted` refuses (that is the "Refused calls" column, 1 per run),
  and fell back to `aye spec all` (7 runs), `aye spec --help` (5),
  `aye spec <name>` (`std.fs` 8, `std.os` 7, `std.text` 4, ...) and
  `aye doc --signatures` (8 calls in one run). §15 and §18 sit at the end
  of the core, so the std index and the pitfalls were the part most often
  not seen. The core must fit the inline limit: about 28 KB (O1.13a).
- **`std.http` reached 1 of 3 http_hello runs;** the other two hand-wrote
  HTTP on `std.net`, for the reason above. `std.json.parse` was used in
  3 of 3 json_total runs (2026-10-08: hand-written parser, 8.8k output
  tokens; now 2.2-3.3k). file_lines used `std.fs` and `std.os.args` in
  3 of 3.
- **The O1.12 hints work:** E0022 (`@println(a, b)`) in 2 runs and E0006
  `and` in 2 runs were each fixed in the next edit. No `or`/`not` cases.
- **Guessed names:** `std.io` (3 runs), `std.str`, `std.fmt`, `std.parse`,
  `std.string` (one run), spec sections `net`, `strings`, `arrays`,
  `stdlib`. The error for an unknown std module could list the modules.
- **`;` terminators** (E0002) cost http_hello run 1 about 12 turns of
  one-line edits (33 turns in all). `aye fix` could offer removing them.
- **Harness:** 11 of the 15 refused calls were writes to a mistyped copy of
  the long temp path (`_T` for `/T`). A short working directory
  (`/tmp/aye-eval/<task>-<n>`) would remove that noise (O1.11a).
