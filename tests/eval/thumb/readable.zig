# Headers a Zig agent of thumb may read (Zig 0.17 has no @cImport):
# turbojpeg.h, png.h (with pngconf.h, pnglibconf.h), zlib.h (with zconf.h),
# as installed by scripts/setup-ubuntu.sh (libturbojpeg0-dev, libpng-dev,
# zlib1g-dev). The whole directory, because under --restricted a Read rule
# for a file outside every added dir is refused (P5.S11's probe: "outside
# ... --restricted confines the file tools to the working directory");
# scripts/eval.py adds it with --add-dir, readable, denied to Edit and Write.
/usr/include
