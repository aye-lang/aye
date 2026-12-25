Work in the current directory and write the program to `main.zig`, using
Zig's standard library and the C libraries above. In Bash you can run
only `zig` commands, for example `zig version`, `zig ast-check main.zig`
and `zig build-exe -O ReleaseSafe main.zig -lc -lturbojpeg -lpng16 -lz`.
Each Bash call must be one `zig` command: `&&`, `;`, pipes and other
commands are refused. The program is built with
`zig build-exe -O ReleaseSafe main.zig -lc -lturbojpeg -lpng16 -lz`. Stop
when it builds and you believe the program meets every requirement.

The headers are `/usr/include/turbojpeg.h` (libjpeg-turbo 2.1.5),
`/usr/include/png.h` (libpng 1.6.43) and `/usr/include/zlib.h` (zlib
1.3). You can read them, and `/usr/include/pngconf.h`,
`/usr/include/pnglibconf.h` and `/usr/include/zconf.h` that they
include, with Read, Grep and Glob.
