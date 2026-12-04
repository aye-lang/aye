Write `thumb`, a command that makes a thumbnail of an image. The C
libraries libturbojpeg (`turbojpeg.h`), libpng (`png.h`) and zlib
(`zlib.h`) are installed.

`thumb IN OUT MAXSIDE` reads the image file IN, a JPEG or a PNG, scales
it so that its longer side is MAXSIDE pixels (smaller or larger than the
input), and writes the result to the file OUT.

- Size: the longer side becomes MAXSIDE, and the other side
  `round(other * MAXSIDE / longer)`, rounded half up, and at least 1.
  When both sides are equal, both become MAXSIDE. A 4000x3000 input to
  256 gives 256x192; 1001x777 to 256 gives 256x199; 120x90 to 512 gives
  512x384.
- Aspect kept: the whole picture is scaled, never cropped or padded. The
  scaling must be good enough for thumbnails: no blocky or aliased
  result.
- Format of OUT from its extension: `.jpg` or `.jpeg` writes a JPEG at
  quality 85, `.png` writes a PNG.
- Alpha kept: a PNG with transparency keeps it in a PNG OUT. A picture
  with any transparency to a `.jpg` or `.jpeg` OUT is an error. A gray
  input may come out gray or in color.
- EXIF orientation applied: a JPEG whose EXIF orientation says it is
  shown turned or mirrored comes out as it is shown (a photo taken
  upright comes out upright), and the size rule applies to the sides as
  shown.
- Errors: when IN is missing or cannot be read, is malformed or
  truncated, or is in a format other than JPEG or PNG (or a kind of
  JPEG or PNG you cannot read), or the arguments are wrong, `thumb`
  prints one line on stderr, exits with status 1, and does not create
  OUT (not even an empty file). It never crashes.
- Otherwise it exits with status 0.

```
$ thumb photo.jpg small.jpg 256
$ thumb shot.png small.png 256
$ thumb missing.jpg out.jpg 256
thumb: cannot read missing.jpg
$ echo $?
1
```

No sample images are given here.
