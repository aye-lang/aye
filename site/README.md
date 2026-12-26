# ayelang.dev

The language's website: static files in `public/`, served by a Cloudflare
Worker with static assets (`wrangler.toml`). Plain HTML and CSS; only the
showcase page has JavaScript. One build step, `build.sh`, writes the std
reference into `public/std/` (not committed).

`public/install.sh` is the one-line installer (card A6), served at
https://ayelang.dev/install.sh: `curl -fsSL https://ayelang.dev/install.sh | sh`.
`.github/workflows/install.yml` shellchecks it and runs it against the
latest release on pull requests that touch it, and against each new
release from `release.yml`. See `docs/install.md`.

## Build

```sh
cargo build --release     # once, from the repo root
site/build.sh             # runs `aye doc --html std -o site/public/std`
```

`wrangler deploy` and `wrangler dev` run `build.sh` themselves (`[build]` in
`wrangler.toml`), so `/std/` is always deployed; they need the compiler built
first. `AYE=<path>` picks another compiler than `target/release/aye`.

## Check

```sh
sh site/check.sh
```

Exit 0 means: every `samples/*.aye` passes `aye check`; every code block of
the pages equals its source and every sample is on the page
(`highlight.py --check`); and no stale wording (the old browser name, "no public
repository", "pre-release", ...) is left in `public/`.

## The showcase

`public/showcase/` runs Aye programs in the visitor's browser. Their sources
are in `demos/`: `tunnel` (a wind tunnel), `digits` (a network on `kit/tensor`
that learns to read handwriting), `photo` (thumbnails with `kit/image`) and
`stale` (a stale pointer, in debug and in fast mode). The compiled `.wasm`
files are committed, so a deploy needs no clang for wasm32. After a change to
`demos/`, the two packages or the compiler's messages:

```sh
sh site/demos/build.sh        # needs a clang that targets wasm32
python3 site/highlight.py     # the page shows the sources
node site/demos/check.mjs     # runs the .wasm files and checks their answers
```

The committed files come from the clang of wasi-sdk 34 (23.1.0); another
version gives other bytes. `stale-debug.wasm` changes with every build, but
only in its debug information.

The page is grey on purpose: a color on it comes from a running program.

Where the other files come from:

- `demos/digits/pen.bin`: `demos/digits/pack.py` makes it from
  [Pen-Based Recognition of Handwritten Digits](https://doi.org/10.24432/C5MG6K)
  by E. Alpaydin and F. Alimoglu (CC BY 4.0). The page's footer names them.
- `photo.jpg`: NASA's
  [s125e007547](https://images.nasa.gov/details/s125e007547), saved again at
  JPEG quality 78.
- `martian-mono.woff2`: the Martian Mono typeface (SIL Open Font License,
  `martian-mono-LICENSE.txt`), from `@fontsource-variable/martian-mono` 6.0.0.
- `dweller.webp`: a window of Dweller with `public/index.html`
  (`dweller URL --frames 40 --save OUT.png`). The lines of its parts are those
  of `browser/*/` at the commit named in `showcase.js`, without tests.
- `og.jpg`: the wind tunnel in a window of 1200 x 630.
- The numbers of the JSON service: the references of P3.S4 in
  `docs/aye-compare.md`.

## Preview

```sh
cd site/public && python3 -m http.server 8000     # or: cd site && npx wrangler dev
```

## Deploy

```sh
sh site/check.sh
cd site && wrangler deploy --dry-run --outdir /tmp/ayelang-dryrun   # check, uploads nothing
cd site && wrangler deploy
```

`wrangler.toml` binds the Worker to `ayelang.dev` and `www.ayelang.dev` as
custom domains.

## Samples and syntax colors

Every program on the page is a file in `samples/`. In `public/index.html` a
sample is an empty `<pre class="code" data-sample="NAME.aye"><code></code></pre>`
block (or one already filled); `python3 site/highlight.py` fills every such
block from its file, HTML-escaped and colored with `<span>`s (the page has no
JavaScript). So: edit the sample, run `highlight.py`, run `check.sh`. The
"prints ..." lines next to the samples are written by hand: rerun
`aye run samples/NAME.aye` when a sample changes.

The terminal transcript in "Why Aye" was made by deleting the first line of
`sum.aye` and running `aye check`, `aye fix`, `aye check` and `aye run` in the
file's directory.

## Install section

Until the install script (card A6 in `docs/plans/adoption.md`) is released,
the page shows the from-source path (`cargo install --git ...`). The spot for
the one-line installer is the `INSTALL SCRIPT (card A6)` comment in
`public/index.html`.
