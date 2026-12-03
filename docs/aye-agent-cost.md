# Where the Aye agent's tokens go (`rest_json`, P3.S7)

P3.S4 found that an Aye run of `tests/eval/rest_json` takes 11 times the input tokens of a Go run
(medians 169,836 and 14,803). This document says why, from the transcripts, and names the two
changes that would cut the most. Diagnosis only: `scripts/eval.py`, the spec and the compiler are
unchanged; the fix is the next card.

## Method

- 2026-12-03, one cloud VM, `aye` built from `eb653b9`, Claude Code 2.1.335, model `sonnet`
  (the transcripts name `claude-sonnet-5-5`).
- Aye: `python3 scripts/eval.py --runs 3 --jobs 3 --timeout 480 --keep --tasks rest_json`;
  Go: `python3 scripts/eval.py --lang go --runs 1 --timeout 480 --keep --tasks rest_json`.
  All 4 runs passed `check.sh`. (The `docs/aye-eval.md` these commands rewrite was not kept.)
- A **request** is one API call: one assistant message id in the stream-json transcript. A request
  can make several tool calls in parallel, so `num_turns`, which the CLI reports and P3.S4's
  table shows, is larger (it counts the tool-call round trips and the answer). The tables below
  have one row per request, because usage is reported per request; every event of a request
  repeats the same usage, so it is counted once per message id.
- Input tokens of a request are split as the API reports them: **fresh** (`input_tokens`),
  **cache write** (`cache_creation_input_tokens`) and **cache read** (`cache_read_input_tokens`).
  The run's reported total is the sum of the three in the `result` event.
- **Added to context**: the bytes that entered the conversation between the previous request and
  this one, by kind: the result of `aye spec` (spec core) or `aye spec <section>`, of
  `aye doc --signatures`, of `aye check`/`aye run`/`go build` (compiler output), the Write/Edit
  acknowledgements, the code the agent wrote (the input of its Write and Edit calls), and its own
  text and other call inputs.
- **Prices**, fitted exactly (to 1e-9) to the four runs' `total_cost_usd`: input 2.00, cache
  write 4.00 (the CLI writes the 1-hour cache), cache read 0.10, output 10.00 USD per million
  tokens. So a token written to the cache costs 40 times a token read from it.
- **Cost by kind**: a request's cache write is split over the kinds added before it in proportion
  to their bytes (most requests add one kind); its cache read is split over everything carried so
  far in proportion to the tokens each kind was written with. The split of the first request
  (system prompt, tool definitions, task prompt) is its whole input. Sums are exact by
  construction; the per-kind split of a mixed request is an estimate.
- The script that makes these tables read the transcripts only; it is not in git (this card
  changes no code).

## Per-request tables

#### Aye run 1

| # | Tool calls made | Fresh | Cache write | Cache read | Added to context before this request (bytes) |
|---|---|---|---|---|---|
| 1 | `aye spec`; `aye doc --signatures std.http`; `aye doc --signatures std.json` | 2 | 3,300 | 3,653 | system prompt, tools, task prompt |
| 2 | `aye doc --signatures std.text`; `aye doc --signatures std.sync`; `aye doc --signatures std.list` | 2 | 21,697 | 6,953 | spec core 28,096, doc signatures 24,713, own text and calls 111 |
| 3 | `aye spec std.heap` | 2 | 3,811 | 28,650 | doc signatures 8,499, own text and calls 132 |
| 4 | `Write main.aye`; `aye check main.aye` | 2 | 453 | 32,461 | spec section 655, own text and calls 32 |
| 5 | (final answer) | 2 | 2,062 | 32,914 | own code (Write/Edit input) 4,233, write/edit ack 148, own text and calls 33, compiler output 31 |
| sum | 5 requests, `num_turns` 10 | 10 | 31,323 | 104,631 | total 135,964; reported 135,964 (+0.00 %) |

Input cost 0.1358 USD (fresh 0.0000, cache write 0.1253, cache read 0.0105); output 3,091 tokens, 0.0309 USD; sum 0.1667, reported `total_cost_usd` 0.1667.

#### Aye run 2

| # | Tool calls made | Fresh | Cache write | Cache read | Added to context before this request (bytes) |
|---|---|---|---|---|---|
| 1 | `aye spec`; `aye doc --signatures std.http`; `aye doc --signatures std.json` | 2 | 3,298 | 3,653 | system prompt, tools, task prompt |
| 2 | `aye doc --signatures std.sync`; `aye doc --signatures std.text`; `aye doc --signatures std.os` | 2 | 21,697 | 6,951 | spec core 28,096, doc signatures 24,713, own text and calls 111 |
| 3 | `aye doc --signatures std.list` | 2 | 3,858 | 28,648 | doc signatures 8,546, own text and calls 130 |
| 4 | `aye spec std.heap` | 2 | 826 | 32,506 | doc signatures 1,557, own text and calls 44 |
| 5 | `aye doc --signatures std.mem` | 2 | 450 | 33,332 | spec section 655, own text and calls 32 |
| 6 | `Write main.aye`; `aye check main.aye` | 2 | 670 | 33,782 | doc signatures 739, own text and calls 43 |
| 7 | `Edit main.aye`; `aye check main.aye` | 2 | 2,175 | 34,452 | own code (Write/Edit input) 4,560, write/edit ack 243, own text and calls 57, compiler output 31 |
| 8 | (final answer) | 2 | 560 | 36,627 | own code (Write/Edit input) 398, write/edit ack 158, own text and calls 33, compiler output 31 |
| sum | 8 requests, `num_turns` 14 | 16 | 33,534 | 209,951 | total 243,501; reported 243,501 (+0.00 %) |

Input cost 0.1552 USD (fresh 0.0000, cache write 0.1341, cache read 0.0210); output 4,014 tokens, 0.0401 USD; sum 0.1953, reported `total_cost_usd` 0.1953.

#### Aye run 3

| # | Tool calls made | Fresh | Cache write | Cache read | Added to context before this request (bytes) |
|---|---|---|---|---|---|
| 1 | `aye spec`; `aye doc --signatures std.http`; `aye doc --signatures std.json` | 2 | 3,301 | 3,653 | system prompt, tools, task prompt |
| 2 | `aye spec std.sync`; `aye doc --signatures std.text`; `aye spec std.heap` | 2 | 21,697 | 6,954 | spec core 28,096, doc signatures 24,713, own text and calls 111 |
| 3 | `aye spec std.list` | 2 | 3,430 | 28,651 | doc signatures 4,369, spec section 2,874, own text and calls 108 |
| 4 | `aye doc --signatures std.mem` | 2 | 481 | 32,081 | spec section 873, own text and calls 32 |
| 5 | `Write main.aye`; `aye check main.aye` | 2 | 847 | 32,562 | doc signatures 739, own text and calls 43 |
| 6 | `Edit main.aye`; `aye check main.aye` | 2 | 2,254 | 33,409 | own code (Write/Edit input) 4,425, compiler output 533, write/edit ack 148, own text and calls 33 |
| 7 | `Edit main.aye`; `aye check main.aye` | 2 | 404 | 35,663 | own code (Write/Edit input) 204, compiler output 162, write/edit ack 158, own text and calls 75 |
| 8 | (final answer) | 2 | 512 | 36,067 | own code (Write/Edit input) 615, write/edit ack 158, own text and calls 33, compiler output 31 |
| sum | 8 requests, `num_turns` 15 | 16 | 32,926 | 209,040 | total 241,982; reported 241,982 (+0.00 %) |

Input cost 0.1526 USD (fresh 0.0000, cache write 0.1317, cache read 0.0209); output 3,851 tokens, 0.0385 USD; sum 0.1911, reported `total_cost_usd` 0.1911.

#### Go run 1

| # | Tool calls made | Fresh | Cache write | Cache read | Added to context before this request (bytes) |
|---|---|---|---|---|---|
| 1 | `Write go.mod`; `Write main.go`; `go build` | 2 | 3,112 | 3,653 | system prompt, tools, task prompt |
| 2 | (final answer) | 2 | 1,314 | 6,765 | own code (Write/Edit input) 2,134, write/edit ack 299, compiler output 31, own text and calls 23 |
| sum | 2 requests, `num_turns` 4 | 4 | 4,426 | 10,418 | total 14,848; reported 14,848 (+0.00 %) |

Input cost 0.0188 USD (fresh 0.0000, cache write 0.0177, cache read 0.0010); output 1,393 tokens, 0.0139 USD; sum 0.0327, reported `total_cost_usd` 0.0327.

Every run's per-request input tokens sum to its reported total exactly (0.00 %, the card's bound
is 1 %), and the cost computed with the fitted prices equals `total_cost_usd`.

## Sums by kind

Input tokens attributed to each kind (fresh, cache write and cache read together) and their cost
in USD at the billed prices.

| Kind | Aye run 1 | Aye run 2 | Aye run 3 | Go run 1 |
|---|---|---|---|---|
| doc signatures | 56,762 tok, 0.0598 | 110,013 tok, 0.0709 | 95,476 tok, 0.0601 | 0 tok, 0.0000 |
| spec core | 50,659 tok, 0.0500 | 89,234 tok, 0.0538 | 89,281 tok, 0.0539 | 0 tok, 0.0000 |
| system prompt, tools, task prompt | 25,119 tok, 0.0154 | 36,152 tok, 0.0165 | 36,192 tok, 0.0165 | 13,530 tok, 0.0135 |
| own code (Write/Edit input) | 1,964 tok, 0.0079 | 4,640 tok, 0.0098 | 6,930 tok, 0.0103 | 1,127 tok, 0.0045 |
| spec section | 918 tok, 0.0018 | 1,867 tok, 0.0019 | 11,397 tok, 0.0082 | 0 tok, 0.0000 |
| write/edit ack | 69 tok, 0.0003 | 371 tok, 0.0010 | 531 tok, 0.0011 | 158 tok, 0.0006 |
| own text and calls | 450 tok, 0.0006 | 1,152 tok, 0.0010 | 1,155 tok, 0.0011 | 12 tok, 0.0000 |
| compiler output | 14 tok, 0.0001 | 57 tok, 0.0002 | 1,004 tok, 0.0015 | 16 tok, 0.0001 |
| uncached tail | 10 tok, 0.0000 | 16 tok, 0.0000 | 16 tok, 0.0000 | 4 tok, 0.0000 |
| output | 3,091 tok, 0.0309 | 4,014 tok, 0.0401 | 3,851 tok, 0.0385 | 1,393 tok, 0.0139 |
| total | 139,055 tok, 0.1667 (reported 0.1667) | 247,515 tok, 0.1953 (reported 0.1953) | 245,833 tok, 0.1911 (reported 0.1911) | 16,241 tok, 0.0327 (reported 0.0327) |

Medians: Aye 241,982 input tokens and 0.1911 USD; Go 14,848 and 0.0327. Here the token ratio is
16 (the three Aye runs: 9.2, 16.4 and 16.3); P3.S4's was 11.

## Turns or context size?

Input tokens are the sum over requests of the context each request carries, so the ratio splits
into the number of requests times the mean context per request:

| Run | Requests | Mean context per request (tokens) | Input tokens |
|---|---|---|---|
| Aye run 1 | 5 | 27,193 | 135,964 |
| Aye run 2 | 8 | 30,438 | 243,501 |
| Aye run 3 | 8 | 30,248 | 241,982 |
| Go run 1 | 2 | 7,424 | 14,848 |

For the median Aye run: 4 times the requests (8 against 2) and 4.1 times the context (30,248
against 7,424). The context is large because about 62 KB of reference text arrives before the
first line of code: `aye spec` (28,096 bytes) and `aye doc --signatures` of `std.http` (18,346),
`std.json` (6,367) and four to five smaller modules (8 to 11 KB). It is about 26,000 tokens
(0.42 tokens per byte), against 6,953 tokens of system prompt, tools and task prompt that every
run starts with. The requests are many because the agent finds out which modules it needs one
reading at a time: in runs 2 and 3, requests 2 to 5 each fetch one or three more modules or spec
sections, and each re-reads the whole context.

**What the money follows is not the token count.** 84 % of the three Aye runs' input tokens
(523,622 of 621,447) are cache reads, billed at 0.10 per million; the cost is in the cache writes
(each byte of reference text is written once, at 4.00 per million) and in the output. So the
extra requests drive the token count but little of the cost: cache reads are 0.021 USD of the
median run's 0.191. The cost ratio is 5.8 (0.1911 against 0.0327), and three quarters of the
difference (0.122 of 0.158 USD) is the reference text: doc signatures 0.060, spec core 0.054 and
spec sections 0.008 in run 3.

## Candidates

1. **Everything in the first request** (measured). The agent reads the spec core and the
   signatures of every module the task needs in its first request, so no request is spent on
   discovery. Run by hand outside `eval.py` (the same `claude -p` command, tools, system prompt and
   task prompt), with one paragraph added to the task prompt: "Read everything you need in your
   first turn, in one batch of parallel calls: `aye spec`, and `aye doc --signatures` of std.http,
   std.json, std.text, std.list, std.heap, std.mem and std.sync. Then write main.aye." 3 runs, all
   passed `check.sh`:

   | Run | Requests | Input tokens | Cost (USD) |
   |---|---|---|---|
   | batched 1 | 3 | 75,955 | 0.1618 |
   | batched 2 | 4 | 109,903 | 0.1675 |
   | batched 3 | 5 | 147,408 | 0.1710 |
   | median | 4 | 109,903 | 0.1675 |

   Against the eval's median: input tokens −55 % (241,982 → 109,903), cost −12 % (0.1911 →
   0.1675). The reference text is written to the cache the same way, so the saving is the cache
   reads of the discovery requests and their output; run 3 still asked for `std.os` once.
2. **Short doc comments in `aye doc --signatures`** (computed). Of the 34,602 bytes that the seven
   modules' signatures print, 26,468 (76 %) are `//` and `///` comment lines; `std.http` is 14,795
   comment bytes of 18,347. Keeping only the first line of each comment block prints 17,311 bytes:
   17,291 fewer bytes, about 7,200 fewer tokens (0.415 tokens per byte, request 2 of the batched
   runs). In a batched run of 4 requests that is 7,200 tokens written once (0.029 USD) and read
   twice (0.001 USD): about −0.030 USD (−18 %) and −21,600 input tokens (−20 %) per run. Not run:
   what the cut comments say (limits, ownership, which call frees what) may cost compile errors
   and requests instead.

   For comparison, a shorter spec core saves less per byte cut: 5,000 bytes (18 % of the core)
   is about 2,100 tokens, about −0.009 USD (−5 %) per run.

## Recommendations

1. **One first command for a task's reference text.** Measured saving: −55 % input tokens and
   −12 % cost per run (median of 3; no pass lost). To get it without telling the agent the
   modules, the `aye` command would print them in one call: `aye doc --signatures` taking several
   modules (today it takes one path), and the spec core naming the modules a kind of program uses
   (a server: std.http, std.json, std.text, std.list, std.heap, std.mem, std.sync) with that one
   command to run first. Changes: the `aye` command (`doc` argument list), the spec text (one line
   in section 15), and the eval prompt's `AYE_COMMANDS` sentence.
2. **A compact `aye doc --signatures`.** Computed saving: about 7,200 tokens of cache write per
   run, −0.030 USD (−18 %) and −20 % input tokens in a batched run. The first line of each doc
   comment stays; the full text moves behind a flag (for example `--full`) or `aye doc <item>`.
   Changes: the `aye` command (`doc` output), and one line of the spec and of `AYE_COMMANDS` saying
   where the full comments are. Verify with the eval's pass rate, since the cut text may be what
   an agent needed.

Together, computed: about 0.191 → 0.137 USD and 241,982 → about 88,000 input tokens per run,
still about 4 times Go's 0.033 USD: the spec core (about 11,700 tokens written once, 0.047 USD) is
what an agent that does not know Aye has to read, and Go's agent reads nothing.
