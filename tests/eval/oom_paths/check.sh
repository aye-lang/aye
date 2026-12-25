#!/bin/bash
# check.sh <dir>: judge a changed copy of start/. Copies <dir> and the
# hidden driver (hidden/main.aye) to a temp dir, builds both with `aye`
# from PATH and runs the driver, which tests `Config.overlay` on normal
# input and with an allocator that fails each of its allocations in turn.
# Exit 0 when every case passes, 2 when there is no <dir>. Never writes
# into <dir>.
set -u
[ -n "${1:-}" ] || { echo "usage: check.sh <dir>" >&2; exit 2; }
H=$(cd "$(dirname "$0")" && pwd)/hidden
D=$(cd "$1" && pwd) || exit 2
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir "$T/w"
cp -R "$D/." "$T/w/"
cp "$H/main.aye" "$T/w/oom_driver.aye"
cd "$T/w"
fail=0
if aye check main.aye >"$T/check.log" 2>&1; then
    echo "ok aye_check"
else
    echo "FAIL aye_check"; tail -n 20 "$T/check.log"; fail=1
fi
if aye build main.aye -o "$T/confget" >"$T/build.log" 2>&1; then
    echo "ok build_confget"
else
    echo "FAIL build_confget"; tail -n 20 "$T/build.log"; fail=1
fi
aye build oom_driver.aye -o "$T/driver" >"$T/build.log" 2>&1 || {
    echo "FAIL build (driver that calls Config.overlay)"; tail -n 20 "$T/build.log"; exit 1
}
perl -e 'alarm 30; exec @ARGV' "$T/driver" >"$T/out" 2>"$T/err"
st=$?
cat "$T/out"
if [ "$st" -ne 0 ] || ! grep -qx done "$T/out"; then
    echo "FAIL driver: status $st"; fail=1
fi
if grep -qiE 'leak|double free|use after free|panic' "$T/err"; then
    echo "FAIL memory report:"; head -n 10 "$T/err"; fail=1
fi
exit $fail
