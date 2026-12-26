# Changelog

All notable changes to Aye are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/); before 1.0 the language and std
may still change between minor versions.

## [Unreleased]

### Added

- In debug mode, the default of `aye run` and `aye test`, a read or write of
  freed memory panics where it happens, with the positions of the allocation
  and the free: a pointer or slice into a `List`, `StrMap` or `Builder` that
  has grown since, one from before an arena's `reset`, or a slice of an HTTP
  request that a handler kept after its answer. Before, only writes were
  found, and later. It makes `aye test` 1 to 11 % slower; safe and fast mode
  do not change.
- In debug mode a message with a position in std also names the call of your
  program that led there: `std/list/list.aye:73:47: panic: index out of
  bounds: index 3, len 1 (called from main.aye:26:5)`. The same goes for
  leaks, failed assertions, and the places where freed memory was allocated
  and freed.
- `aye test --json` gives the `file` of each position in `failures`.

### Fixed

- A `var` keeps its value when a call later in the same expression changes
  it: `m + bump(&mut m)`, `f(i, next(&mut i))` and `Pair { a: k, b:
  next(&mut k) }` used the new value. `a[i] = next(&mut i)` checked the old
  index and wrote at the new one, which could be past the end of `a`, in
  safe mode too.
- `self.nodes[0] = self.add()` stores into the nodes that `add` moved to a
  larger allocation; a struct went to the freed memory. The index is
  checked after the call.
- `for x in rows[r]` over an array walks the same row to the end when the
  body changes `r`.
- `_ = [2]i64{ 1, 2 }` compiles, and a value dropped with `_ =` no longer
  makes clang print a warning.
- A program for `wasm32-freestanding` can import the image package. A test
  file of the package was compiled into the program, and its `std.fs` is not
  available there.

## [0.2.0] - 2026-12-25

The first release with the kit: a package for images, a package that
trains small networks, the web framework, and four programs that use them,
all in the release tarball. `if` is an expression, dependencies may have
dependencies, and using a stale view of a `List` is a compile error.

### Upgrading from 0.1.0

No declaration of std was removed or changed, and an `aye.lock` written by
0.1.0 is read as it is. These changes can need an edit or change a result:

- **E0131.** A program that uses a slice or pointer into a local `List`
  after a call that can grow the list no longer compiles: the growth may
  have freed that memory. Take the slice again after the call, or keep an
  index. `aye explain E0131` has an example.
- **Spawned programs** no longer inherit the files and sockets that std
  opened. To hand one down, clear its close-on-exec flag (C's `dup` gives
  a copy without it).
- **`aye test --filter`** exits with 1 when a module in scope does not
  compile. It used to report success.
- **`aye doc --signatures`** prints the first line of each doc comment. Add
  `--full` for whole comments.
- **Packages from a URL** may use only files inside their archive (E0129).

### Added

- `kit/image` decodes JPEG, PNG and GIF, resizes images and creates
  thumbnails. It writes PNG and uses libturbojpeg for JPEG output.
- `kit/tensor` trains small networks on the CPU: f32 matrices, reverse-mode
  autodiff on a tape, and the Adam optimizer.
- `kit/examples/sqlite-value` serves a persistent JSON value using `std.http`
  and SQLite.
- Release archives include the image and tensor packages, the web
  framework, and runnable SQLite, website, thumbnail and training examples.
- Releases include individual image and tensor archives for URL dependencies,
  with their SHA-256 digests in `SHA256SUMS`.
- The [core compatibility promise](https://github.com/aye-lang/aye/blob/main/README.md#core-compatibility)
  covers the 0.x releases from this one on and explains how to find
  migration notes.
- `if` is an expression: `let x = if c { a } else if d { b } else { e }`.
  The final `else` is required (E0126), and each branch is one expression
  or `return`, `break` or `continue` (E0127), as the arms of a `match` used
  as a value; a capture is not allowed there (E0128: use `orelse` or
  `catch`). An `if` that starts a statement is unchanged.
- Dependencies may have dependencies: a path or URL dependency's
  `aye.toml` may have `[deps]` of its own, at any depth, and its imports
  name its own keys. A package is its directory (for a URL, the archive's
  SHA-256), so a diamond shares one copy and two archives are two
  packages; messages show a package by its keys from the app
  (`web.json.Value`). New codes: E0129 (a path in an archive's `aye.toml`
  leads outside the archive, or is absolute) and E0130 (packages form a
  cycle). E0123 is retired. `aye.lock` pins every URL package reached,
  direct or not (`web-json = { url = ..., sha256 = ... }`), matches lines
  by `url`, is written only when the whole graph resolved, and a
  dependency's own `aye.lock` is not read. `aye doc --signatures` takes a
  dependency's key, `<key>.<module>` or a chain (`web.json`), mixed with
  std modules, and goes on after an argument that fails.
- E0131 reports a local slice or pointer into a `std.list.List` used
  after a call that can grow its storage. The diagnostic identifies the
  use and the growth call in every build mode.
- `std.testing.FailingAllocator` wraps an allocator, fails allocation
  number N (from 0; a `resize` counts, and a failed grow leaves the old
  block live) and tracks the live allocations (`liveCount`, `liveBytes`,
  `badFrees`). `std.testing.checkAllocationFailures(T, parent, f, ctx)`
  fails each allocation of `f` in turn until a run fails none, and
  returns `CheckError.Leak` (or `BadFree`, `UnexpectedOutOfMemory`) with a
  message that names the failed allocation, what is still live and the
  missing `errdefer`.
- `aye build|run|test --coverage` adds clang's edge counters to the Aye
  code, and the new `std.coverage` reads them (`counters`, `setCount`,
  `reset`), for fuzzers that keep the inputs which reach new code. Without
  the flag nothing changes and `std.coverage` sees no counters.
- `aye build|run|test --leak-check` turns on the leak, double-free and
  use-after-free checks of the `General` allocator in safe and fast mode.
  Debug mode has them anyway.
- `aye doc --signatures` takes several paths in one call (`aye doc
  --signatures std.http std.json`) and prints each in the order given. It
  now prints the first line of each `///` comment; `--full` prints the
  whole comments as before. The first lines of the `std.http` and
  `std.json` items whose later lines said who frees, what an error means
  or an argument's unit now say it.
- `aye doc --full <path>...` prints full documentation comments, like
  `aye doc --signatures --full`.
- Module overviews appear once before the public declarations in `aye doc`.

### Fixed

- `@print`, `@println` and `std.log` write every byte of a `[]u8`. The text
  ended at its first NUL byte, and its length was cut to an `int`, in every
  mode and on every target. The message of a failed `@expectEqual` of two
  strings shows all their bytes too.

### Standard library

- `std.crypto`: `sha384`, `sha512` (and the streaming `Sha384`, `Sha512`),
  `hmacSha384`, `hmacSha512` (and `HmacSha384`, `HmacSha512`).
- `std.fs.Stat` has `uid`, `gid` and `mode`.
- The files and sockets that std opens are close-on-exec: a program that
  `std.process` spawns does not inherit them.
- `std.http.Server` no longer cuts off a large response to a client that
  reads slowly but steadily. On Linux it closed the connection when the
  client had not taken about a third of the send buffer (up to 4 MiB)
  within `idleMs`; now only when it took nothing in that time. `idleMs`
  also counts from the response, not from the request, so a handler that
  takes longer than `idleMs` no longer has its connection closed right
  after it answers.

### Compiler

- The compiler skips `*_test.aye` files in dependencies. Running
  `aye test` on the dependency itself still checks and runs those files.
- A value-returning or `noreturn` function can end in a `while true` loop
  when no `break` targets that loop.
- The parser suggests `let` for a top-level constant declared with
  `const`. It also explains how to bind the value in a pointer capture
  and how to specify the length of a repeated array literal.
- A panic, a leak report, an error trace or a failed `@expect` in the
  2049th or a later file of a program names its file again. The file's
  index shared an `int` with the line and overflowed it, so the report
  crashed with SIGSEGV or printed a wrong name. The index is now in the
  upper 16 bits of the column argument.
- Index, slice and `+ 1` / `- 1` overflow checks that cannot fail are left
  out (`for i in 0..s.len { s[i] }`, `while i < s.len { ...; i += 1 }`,
  a second `s[i]`): debug builds of such loops run about half the
  instructions. What panics does not change.
- Safe mode: a failed check jumps to one panic call per kind at the end of
  its function instead of calling the runtime where it fails, so clang
  inlines checked helpers as it does in fast mode (Dweller's jsbench
  richards runs 7% fewer instructions). Panic messages do not change;
  debug and fast mode generate the same C as before.
- `E!T` and `?T` hold the payload first, at offset 0, then the error or
  flag (Zig's layout): copying a result no longer starts with the 2-byte
  error and its padding, a store-forwarding stall on x86-64.
- `@cimport` of one header with the same flags from files in two
  directories, or from two packages, gives one module: one Aye type per C
  struct. Before, each directory got its own module, so a program whose
  `@cimport("time.h")` sat in two directories did not build (E0096 for
  every function whose prototype names a struct), with or without
  dependencies. Headers that differ stay two modules.
- `&&` and `||` short-circuit in a global's initializer too, so `let x =
  false && (1 / 0 == 0)` is `false` instead of E0089.
- A float converts to an integer exactly when its value truncated toward
  zero fits: `-9223372036854775808.0 as i64` no longer fails as a constant
  (E0089) or panics at run time in debug and safe mode.
- A package from a URL archive may use only files inside that archive,
  with symbolic links resolved. E0129 now also covers an `aye.toml`, a
  module directory or a `.aye` file that leads out of the archive; a
  `@cimport` header or `-I`/`-F` flag outside it; a file that libclang
  opened outside it and the trusted include directories, or whose opened
  files cannot be verified (no dependency file from clang); and a
  `file://` dependency of a package fetched over `https://`. An
  `@embedFile` path out of the archive is E0111. A `@cimport` header name
  with `"`, `<`, `>`, a line break or a NUL byte is E0113.
- The `@cimport` cache uses `$AYE_CACHE/cimport` when `$AYE_CACHE_DIR` is
  not set, so `$AYE_CACHE` moves both caches.
- A tracked `General` allocator (debug mode or `--leak-check`) can be used
  from several threads at once: its lists of blocks are behind a lock.
  `std.text` and `std.json` format floats into the caller's buffer
  instead of a shared static one, so threads that format floats at once
  get the right digits.
- `@ptrCast` converts between a data pointer (C's `void *`, as from
  `dlsym`) and a function pointer, and between optional function types.
- Safe and fast builds inline small functions, such as those of `List`,
  across the C files that a large program is split into. Dweller's
  JavaScript benchmarks run 1.13 to 1.18 times as fast, and its build
  takes 12% longer.

### Tools

- `curl -fsSL https://ayelang.dev/install.sh | sh` installs the latest
  release into `~/.aye` after checking it against `SHA256SUMS`. Run it
  again to upgrade.
- The web framework releases its argument lists after reading `--port`
  and `--dev`, including when it returns a fallback.
- A VS Code extension, `editors/vscode/`: syntax colors, brackets,
  indentation and snippets for `.aye`, and the `aye lsp` language server
  (errors, quick fixes, formatting, hover, go to definition). Releases
  attach it as `aye-vscode-<version>.vsix`.
- `aye test --filter` no longer reports success when a module in scope
  does not compile: the module fails with its diagnostics, whatever the
  filter (`--module` still scopes).
- With `--json`, `aye check` and `aye test` print their JSON document when
  the command line fails (a missing path, an unknown `--target` or
  `--module`, a bad flag): one diagnostic at line 0 of the path given,
  with no `code` unless the failure has one (E0117).
- `aye lsp` checks a file opened from a fetched archive in the cache as
  part of that archive (E0129 for what leads out of it), does not read an
  `aye.toml` there that leads out, and writes no `aye.lock` into the
  archive: it keeps that lock in memory, so the archive's URL dependencies
  are fetched once per server, and hover and go to definition find them
  through it.

## [0.1.0] - 2026-10-15

The first release: a stage0 compiler that emits C and builds it with clang,
a standard library, the tools around it, and a web framework written in Aye.

### Language

- Structs, enums with payloads and exhaustive `match`, tagged unions.
- Non-null pointers `*T` and `*mut T`, optionals `?T`, slices and arrays.
- Errors as values: `error` sets, `E!T`, `try`, `catch`, `errdefer`; stable
  error codes on every diagnostic.
- Explicit allocators, `defer`, comptime generics, `Pool` and `Handle`,
  modules and imports, constants, operators and control flow.
- C interop: `extern`, `@link`, `@cimport` of C headers.
- Threads (`std.thread`, `std.sync`) and coroutines (`std.coro`).
- Debug, safe and fast build modes; leak and stale-handle checks in debug.
- `aye.toml` dependencies by path or URL, pinned in `aye.lock`.

### Standard library

24 modules: `coro`, `crypto` (SHA-1, SHA-256, HMAC, random), `diag`,
`encoding` (base64, hex), `fs`, `heap`, `http` (client with HTTPS through
libcurl, and server), `json`, `list`, `log`, `map`, `math`, `mem`, `net`,
`os`, `path`, `pool`, `process`, `sort`, `sync`, `testing`, `text`, `thread`
and `time`. `aye doc --signatures std.<module>` prints the API of each.

### Tools

- `aye check` (all errors in one run, `--json` output) and `aye fix`
  (applies the fix-its).
- `aye fmt` formats on tokens and keeps comments.
- `aye test` runs `test` blocks, over a directory, in parallel, with a CPU
  time limit and `--json`.
- `aye lsp`, a language server: diagnostics, formatting, hover and go to
  definition.
- `aye spec`, the language reference in under 30k tokens, by section;
  `aye explain <code>`; `aye doc` (signatures and HTML); `aye cimport`.
- `aye --version`.

### Targets

- Native: macOS and Linux, arm64 and x86_64.
- `wasm32-wasip1` (run under Node's `node:wasi`) and `wasm32-freestanding`;
  object files for any target with `aye build -c`.

### Framework

- `framework/`: a file-system routed web server framework (`web gen`,
  `web dev`): pages, API routes, layouts, `not-found`, dynamic and catch-all
  segments, static files with ETag, redirects and cookies.

### Distribution

- Release tarballs for macOS arm64 and x86_64 and Linux arm64 and x86_64,
  with `SHA256SUMS`; see [docs/install.md](https://github.com/aye-lang/aye/blob/main/docs/install.md).

[Unreleased]: https://github.com/aye-lang/aye/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/aye-lang/aye/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/aye-lang/aye/releases/tag/v0.1.0
