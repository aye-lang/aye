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
| `image.aye` | `browser/image/image.aye` | cut, then the API of decision 5 (P5.S3), see below |
| `header-size.aye` | `browser/image/header-size.aye` | WebP branch removed; private (P5.S3) |
| `jpeg.aye` | `browser/image/jpeg.aye` | `natural_*` removed; scaled decode for a caller's size, chroma scaled per component (P5.S3) |
| `png.aye` | `browser/image/` | private, `Image` (P5.S3) |
| `png-size.aye` | `browser/image/` | none |
| `inflate.aye` | `browser/image/` | private (P5.S3) |
| `jpeg-scale.aye`, `jpeg-store-scaled.aye`, `jpeg-box.aye` | `browser/image/` | changed in P5.S3, see below |
| `jpeg-size.aye`, `jpeg-frame-size.aye` | `browser/image/` | none |
| `gif.aye` | `browser/image/` | private, `Image` (P5.S3) |
| `gif-size.aye` | `browser/image/` | none |
| `check-side.aye`, `check-decode-bytes.aye`, `checked-size.aye` | `browser/image/` | none |
| `tests.aye` | `browser/image/tests.aye` | fixture path, WebP and ICO tests removed |
| `decode-cap_test.aye` | `browser/image/decode-cap_test.aye` | natural size and WebP removed |
| `header-size_test.aye` | `browser/image/header-size_test.aye` | threshold 140 to 110; dead `ico_` skip removed (P5.S3) |
| `api_test.aye` | new in P5.S3 | tests of the API of decision 5 |
| `testdata/png_*`, `jpeg_*`, `gif_*` (with their `.rgba`), `empty.bin`, `cap_deep.png`, `cap_large.jpg`, `cap_progressive.jpg`, `cap_wide.png` | `browser/tests/image/` | none |
| `testdata/manifest.txt` | `browser/tests/image/manifest.txt` | only the `png_`, `jpeg_`, `gif_` and `empty` lines, in their order |

The fixtures were made by `browser/tests/image/make_fixtures.py` in
dweller (Pillow, cjpeg and cwebp; it also imports
`make_ico_fixtures.py` there). P5.S2 copied it for reference; P5.S3
removed it, since it cannot run here without the ICO generator and it
writes the WebP and ICO fixtures this package does not have. To make a
new fixture, run it in dweller and copy the file, its `.rgba` and its
`manifest.txt` line.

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

17 of dweller's 23 tests are here (the 6 removed are WebP and ICO); P5.S3 adds 8 in `api_test.aye`.

## Changes in P5.S3 (the API of decision 5)

- `image.aye`: `Bitmap` is `Image` and gains `layout: Layout` (every
  decoder writes `Layout.Rgba`); new `Layout`, `channels`, `Size`, `fit`
  (with `fitOther`) and `decodeScaled`; `decode` is `decodeScaled` with
  `MAX_SIDE` (full size). `Format` lists `Png`, `Jpeg`, `Gif`, `Unknown`
  in that order. `newBitmap` is `newImage`. The header comment and every
  doc comment of a public name are rewritten for a caller of the package
  (decision 5's first lines); dweller's said "bitmap" and "browser".
- Private now (each was `pub` in dweller, and no test outside the
  package's one module needs it): `decodePng`, `decodeGif`, `decodeJpeg`,
  `inflateZlib`, `headerSize`.
- `jpeg.aye`: `decodeJpeg` calls the new `decodeJpegScaled(alloc, data,
  max_side)`, which keeps `max_side` in `JpegDecoder`. `jpegFrame`
  gives each component its own divisors `scale_x` and `scale_y`
  (new `JpegComp` fields) and lays the planes out with them;
  `jpegStore` takes the scaled path when the component's divisors are
  above 1; `jpegUpsample` upsamples by what is left after them (1 when
  the component is already at the output size). In dweller a subsampled
  component was reduced by the same factor as luma and then upsampled, so
  a 4:2:0 file at 1/8 had its chroma at 1/16 (means of 15 to 26 against
  the shrunk full decode on the fixtures, against at most 4.4 now).
- `jpeg-scale.aye`: `jpegScale` starts from `jpegTargetScale` (the
  smallest scale whose longer side is at least `max_side`) and keeps
  dweller's `MAX_DECODED_BYTES` rule as a floor; its `plane` argument is
  gone, the planes' bytes come from the new `jpegPlaneBytes`; new
  `jpegCompScale` (a component subsampled by 2 or 4 is reduced less, as
  libjpeg does).
- `jpeg-store-scaled.aye`, `jpeg-box.aye`: the box is `sx` by `sy`, not
  square (4:2:2 and 4:4:0 chroma).
- `gif.aye`, `inflate.aye`, `jpeg.aye`, `png.aye`, `tests.aye`: no
  blank line between the file's header comment and its first `import`,
  so that `aye doc --signatures image` (which prints a leading comment
  block followed by a blank line as the file's documentation) shows the
  API only. The comments' words are unchanged, except `tests.aye`, which
  names where `make_fixtures.py` lives.
- `header-size_test.aye`: the skip of `ico_` names is removed (no fixture
  has one).
- `testdata/make_fixtures.py`: removed (see above).
