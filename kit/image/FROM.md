# Where this package comes from

The decoders and their tests are copied from aye-lang/dweller (the browser
written in Aye) at commit `b3f80e4` (`b3f80e41b2e3ff7a947c98477094c92ad8744863`),
the commit the design of `docs/decisions.md` ("The image package (P5)") was
checked against. dweller is not changed; a fix in either copy is carried to
the other by hand (decision 3). Every change made here is listed below.

## Licence and attribution notices

None of the copied files carries a licence or attribution notice in its
header. Two comments point at the Chromium source a constant or a rule
follows (`image.aye`, `MAX_DECODED_BYTES`; `jpeg-scale.aye`, `jpegScale`),
and `jpeg.aye` names libjpeg's choices it follows; they are kept unchanged.

## Files

| Here | dweller `b3f80e4` | Change |
|---|---|---|
| `image.aye` | `browser/image/image.aye` | cut, see below |
| `header-size.aye` | `browser/image/header-size.aye` | WebP branch removed |
| `jpeg.aye` | `browser/image/jpeg.aye` | `natural_*` removed, see below |
| `png.aye`, `png-size.aye` | `browser/image/` | none |
| `inflate.aye` | `browser/image/` | none |
| `jpeg-size.aye`, `jpeg-frame-size.aye`, `jpeg-scale.aye`, `jpeg-store-scaled.aye`, `jpeg-box.aye` | `browser/image/` | none |
| `gif.aye`, `gif-size.aye` | `browser/image/` | none |
| `check-side.aye`, `check-decode-bytes.aye`, `checked-size.aye` | `browser/image/` | none |
| `tests.aye` | `browser/image/tests.aye` | fixture path, WebP and ICO tests removed |
| `decode-cap_test.aye` | `browser/image/decode-cap_test.aye` | natural size and WebP removed |
| `header-size_test.aye` | `browser/image/header-size_test.aye` | threshold 140 to 110 |
| `testdata/png_*`, `jpeg_*`, `gif_*` (with their `.rgba`), `empty.bin`, `cap_deep.png`, `cap_large.jpg`, `cap_progressive.jpg`, `cap_wide.png` | `browser/tests/image/` | none |
| `testdata/manifest.txt` | `browser/tests/image/manifest.txt` | only the `png_`, `jpeg_`, `gif_` and `empty` lines, in their order |
| `testdata/make_fixtures.py` | `browser/tests/image/make_fixtures.py` | none; kept for reference, not run (it also imports `make_ico_fixtures.py` and writes WebP and ICO files, which are not copied) |

Not copied: `webp.aye`, `webp-size.aye`, `vp8.aye`, `vp8-size.aye`,
`vp8l.aye`, `vp8l-size.aye`, `ico.aye` (decision 4: WebP and ICO are
`Unsupported` in this version), their fixtures (`webp_*`, `ico_*`,
`cap_lossless.webp`), `cap_natural.html` and `make_ico_fixtures.py`.

## Changes

- `image.aye`: `Bitmap` loses the browser's fields and methods: `version`,
  `look`, `looked_at`, `natural_width`, `natural_height`, `naturalWidth()`,
  `naturalHeight()`, `shown()`. `Format` loses `Webp` and `Ico`, so `sniff`
  answers `Unknown` for them and `decode` returns `Unsupported`; the two
  branches of `sniff` and `decode` are removed. The header comment and the
  doc comment of `decode` name PNG, GIF and JPEG only.
- `header-size.aye`: the `Format.Webp` branch (`webpSize`) is removed.
- `jpeg.aye`: `jpegOutput` no longer sets `natural_width` and
  `natural_height`; `jpegOrient` no longer computes and swaps them.
- `tests.aye`: `FIXTURE_DIR` is `kit/image/testdata/` (from the repository
  root, `aye test kit/image`); `readFixture` falls back to `testdata/`
  (`FIXTURE_DIR_HERE`, through the new `readFixtureIn`) so that
  `aye test .` inside `kit/image/` finds them too. The tests "webp lossless
  fixtures", "webp lossy fixtures", "webp alpha fixtures", "webp bad
  fixtures", "webp: VP8L-compressed alpha" (with `alphaMatches`) and "ico
  fixtures" are removed. In "sniff", the WebP and ICO signatures now expect
  `Format.Unknown`.
- `decode-cap_test.aye`: "a JPEG past the decode cap decodes at a scale
  that fits and keeps its natural size" loses its `naturalWidth` and
  `naturalHeight` assertion and "and keeps its natural size" in its name;
  "an image whose bitmap fits but whose working buffers pass the decode
  cap is refused" loses its `cap_lossless.webp` half.
- `header-size_test.aye`: `checked > 140` becomes `checked > 110`:
  dweller's manifest has 150 decodable non-ICO fixtures, this one 121
  (the WebP ones are gone); the margin of 10 is kept.

17 of dweller's 23 tests are here (the 6 removed are WebP and ICO).
