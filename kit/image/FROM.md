# Where this package comes from

The decoders and their tests are copied from aye-lang/dweller (the browser
written in Aye) at commit `b3f80e4` (`b3f80e41b2e3ff7a947c98477094c92ad8744863`),
the commit the design of `docs/decisions.md` ("The image package (P5)") was
checked against. dweller is not changed; a fix in either copy is carried to
the other by hand (decision 3). Every change made here is listed below.

## Licence and attribution notices

None of the copied files carries a licence or attribution notice in its
header (`browser/paint/png.aye`, copied in P5.S5, has none either). Two comments point at the Chromium source a constant or a rule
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
| `decoders_test.aye` | `browser/image/tests.aye` | renamed (see below); fixture path, WebP and ICO tests removed |
| `decode-cap_test.aye` | `browser/image/decode-cap_test.aye` | natural size and WebP removed |
| `header-size_test.aye` | `browser/image/header-size_test.aye` | threshold 140 to 110; dead `ico_` skip removed (P5.S3) |
| `api_test.aye` | new in P5.S3 | tests of the API of decision 5 |
| `png-encode.aye` | `browser/paint/png.aye` | `Image` and three color types; `adler32` and the test moved out (P5.S5), see below |
| `testdata/encode/make_photo.py` | `photo_image` of `browser/tests/image/make_fixtures.py` | the function unchanged; size 300x200 and the file name new (P5.S5) |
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
- `decoders_test.aye`: `tests.aye` in dweller. A file named `*_test.aye` is
  left out of a build that imports the package; under its old name its
  `std.fs` kept `import image` from building for wasm32-freestanding.
  `FIXTURE_DIR` is `kit/image/testdata/` (from the repository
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
- `gif.aye`, `inflate.aye`, `jpeg.aye`, `png.aye`, `decoders_test.aye`: no
  blank line between the file's header comment and its first `import`,
  so that `aye doc --signatures image` (which prints a leading comment
  block followed by a blank line as the file's documentation) shows the
  API only. The comments' words are unchanged, except `decoders_test.aye`, which
  names where `make_fixtures.py` lives.
- `header-size_test.aye`: the skip of `ico_` names is removed (no fixture
  has one).
- `testdata/make_fixtures.py`: removed (see above).

## Changes in P5.S5 (`encodePng`)

`png-encode.aye` is `browser/paint/png.aye` at `b3f80e4` (dweller's
clone has that commit at HEAD) with these changes and no other:

- `encodePng(alloc, width, height, rgba)` is `encodePng(alloc, img:
  *Image)` and returns `ImageError![]mut u8`, not `AllocError![]mut u8`;
  it first checks `img` with `checkPixelsMatch` (`convert.aye`): a side
  of 0 or a `pixels.len` that does not match is `Invalid`, a side over
  16384 `Unsupported`. Its doc comment is decision 5's first line and
  three lines on the color types and the compression.
- The IHDR color type follows `img.layout`: 0 (Gray), 2 (Rgb), 6 (Rgba),
  where dweller wrote 6 always (`"\x08\x06\x00\x00\x00"` is now the bit
  depth 8, the color type, and `"\x00\x00\x00"`); a row is
  `width * channels(img.layout)` bytes, not `width * 4`. The local
  `rgba` is `pixels`.
- The header comment says "8-bit gray, RGB or RGBA" for "8-bit RGBA"
  (rewrapped), and the blank line before the first `import` is removed
  (as in P5.S3, so `aye doc` shows no file documentation).
- `crc32` and `zlib` are private (`pub` dropped; `encodePng` is the only
  public name).
- `adler32` is removed: `inflate.aye` has the same function (the same
  body, private) and the encoder calls that one, so the package has one
  `adler32`, the decoder's.
- The test "crc32 and adler32" moved, unchanged in its assertions, into
  `png-encode_test.aye` as "encodePng: crc32 and adler32".

## Changes in P5.S5b (row filters)

`encodePng` no longer writes filter 0 on every row: each row gets the
filter (None, Sub, Up, Average, Paeth) whose filtered bytes, taken as
signed, have the smallest sum of magnitudes (libpng's heuristic; a tie
goes to the lowest filter number). dweller's encoder has no row
filters. Changed in `png-encode.aye`:

- the loop that builds the rows chooses the filter and writes the
  filtered bytes; the new private `pngFilterByte` computes one filtered
  byte and calls the decoder's `pngPaeth` (`png.aye`);
- the header comment and the doc comment of `encodePng` describe the
  filters and the size against libpng.

The deflate part (`zlib` and its helpers) is unchanged.

## Changes in P5.S7 (allocation failures and bad inputs)

Every allocation of `decode` and `decodeScaled` fails in turn
(`oom_test.aye`) without a change to the copied code: dweller's decoders
already free on every error path. The bad-input corpus
(`testdata/bad/`, `bad_test.aye`) found one defect, fixed here:

- `jpeg.aye`, `JpegBits.refill` (dweller `browser/image/jpeg.aye:119`,
  the same code): past a marker the reader yielded zeros without
  counting them, so a scan whose data ended at a marker (EOI, or any
  other) before its last block decoded on as zeros, to the end of the
  frame. A 662-byte file declaring 16384x16384
  (`testdata/bad/jpeg_huge_tiny_body.jpg`) took 22 s in a debug build and
  3 s optimized, held 96 MiB, and came out as a 4096x4096 gray image. Now
  the zeros past a marker count in `over` as the zeros past the end do,
  and consuming them is `Invalid` (decision 4: truncated bytes are
  Invalid), as a file cut without EOI already was. The comment above
  `JpegBits` says so. A restart interval that ends early at its RSTn
  marker is now `Invalid` too (libjpeg warns and decodes on).
- `decode-cap_test.aye`: "a JPEG past the decode cap decodes at a scale
  that fits" decoded `cap_large.jpg`, a 150-byte file that relied on
  those zeros (its tables make each block two zero bits). The new
  `capLargeWhole` adds the 469,261 zero bytes of scan data the file
  leaves out before its EOI, so the test decodes the same picture from
  data that is all there. `api_test.aye`'s "decodeScaled below the decode
  cap picks the scale of max_side" uses it too.

`testdata/bad/bomb_progressive.jpg`, `bomb_wide.png`, `wpt_broken.png`
and `wpt_undecodable.png` are dweller's `browser/tests/fuzz/image/` files
of those names, unchanged; the rest of `testdata/bad/` is made by
`testdata/bad/make_bad.py` (new).

## Changes in P5.S7b (the peak of an EXIF-oriented JPEG)

`decodeJpegScaled` held the planes and the coefficients until it
returned, so the turned copy that `jpegOrient` makes for an EXIF
orientation other than 1 was live with them, and the peak passed what
`jpegScale` keeps within `MAX_DECODED_BYTES` by (4 - components) bytes a
pixel. dweller `b3f80e4` (`browser/image/jpeg.aye`, `decodeJpeg`) has the
same order. Changed:

- `jpeg.aye`, `decodeJpegScaled`: the coefficients are freed after
  `jpegFinish`, the planes after `jpegOutput`, so only the image is live
  when `jpegOrient` runs. The decoder's initial value moved to the new
  `jpegNewDecoder` (unchanged), so the test can read a frame header the
  same way.
- `jpeg-scale.aye`: the sum `jpegScale` checks is the new
  `jpegCountedBytes`; with an orientation read before the frame it is at
  least the image and its turned copy, 8 bytes a pixel. Only gray needs
  it (1 byte of samples a pixel: 5 + planes is less than 8); for 3 or 4
  components the decode's own sum is larger.
- `bad_test.aye`, "EXIF orientation: the turned copy stays within what
  jpegScale counts": `jpeg_exif_6.jpg`, and `jpeg_gray_q90.jpg` with that
  file's APP1 put in. Before: 912 bytes peak against 846 counted (RGB),
  then, with the frees only, 9,600 against 7,280 (gray).

## Changes in P5.S11b (`dimensions` and `thumbnail`)

P5.S11 measured that the API made the plain way the heavy one (two of
three Aye agents called `decode`), and that `fit` of a `decodeScaled`
image can be a pixel off (1000x501 to 256). Changed:

- `header-size.aye`: the private `headerSize(data) ?[2]usize` becomes
  the public `dimensions(data) ImageError!Size`, with the error `decode`
  gives for the header instead of null.
- `png-size.aye`: `pngSize` reads the IHDR with `pngReadHeader` (bit
  depth and color type checked as `decodePng` checks them) and needs the
  whole first chunk.
- `gif-size.aye`: `gifSize` returns `checkSize`'s error.
- `jpeg-size.aye`: `jpegSize` walks the markers as `decodeJpegScaled`
  does, to EOI, skipping entropy-coded data (0xFF 0x00 and restart
  markers), so an EXIF APP1 after the frame header turns the size as it
  turns the image; it was read only before SOF. A second frame header,
  or a scan before the frame, is Invalid; no scan is Invalid.
- `jpeg-frame-size.aye`: `jpegFrameSize` makes `jpegFrame`'s checks in
  its order (12-bit, 2 components, height 0 for DNL are Unsupported;
  sampling factors, short body are Invalid); the orientation is applied
  by `jpegSize`.
- `checked-size.aye` (`checkedSize`) is removed: nothing calls it.
- `thumbnail.aye` (new): `thumbnail` and `thumbnailLayout`.
- `image.aye`: the first doc lines of `decode` and `decodeScaled`.
- Tests: `header-size_test.aye` tests `dimensions`; `decode-cap_test.aye`
  and `bad_test.aye` call it where they called `headerSize`;
  `thumbnail_test.aye` (new).

### P5.S12b — reduced JPEG inverse DCT

`jpeg.aye` now selects the scaled store before the full 8×8 transform.
In `jpeg-store-scaled.aye`, an 8×8 average takes the DC coefficient.
The other reduced transforms combine adjacent pairs or groups of four
from the AAN transform used by `jpegIdct1`. Averaging cancels frequency
4 for pairs and frequencies 2, 4 and 6 for groups of four. The two axes
use the component's own scale factors, including a full transform on
one axis when required by the sampling pattern. Level shift, clamping
and rounding still occur after both transforms. This replaces
`jpeg-box.aye`, which visited every sample of the full transform.

`jpeg-reduced_test.aye` checks both row and column strides. Its expected
values are arithmetic means of the cosine-series samples, computed
independently in Python using the basis
`cos((2*x+1)*k*pi/16) / cos(k*pi/16)` for the already scaled coefficient
of frequency `k`.
