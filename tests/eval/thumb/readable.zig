# Headers a Zig agent of thumb may read (Zig 0.17 has no @cImport, and the
# restricted agent cannot read /usr/include): scripts/eval.py lets it Read,
# Grep and Glob these, as installed by scripts/setup-ubuntu.sh
# (libturbojpeg0-dev, libpng-dev, zlib1g-dev).
/usr/include/turbojpeg.h
/usr/include/png.h
/usr/include/pngconf.h
/usr/include/pnglibconf.h
/usr/include/zlib.h
/usr/include/zconf.h
