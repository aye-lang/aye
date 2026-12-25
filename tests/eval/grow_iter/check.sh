#!/bin/bash
# check.sh <dir>: build the `checklist` module in <dir> with `aye` from PATH
# and test it, templates included. Exit 0 when every case passes, 2 when
# there is no <dir>.
#
# The program is built in debug mode, with AddressSanitizer when a clang
# whose AddressSanitizer works is found (the clang on PATH, then Homebrew's
# LLVM), plainly otherwise; the mode is printed. Any sanitizer report, panic
# or leak report on stderr fails the case. Nothing is written into <dir>.
set -u
[ -n "${1:-}" ] || { echo "usage: check.sh <dir>" >&2; exit 2; }
D=$(cd "$1" && pwd) || exit 2
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cd "$T"

# The clang whose AddressSanitizer reports a read of freed memory.
asan_dir=none
printf '#include <stdlib.h>\nint main(void) { volatile char *p = malloc(16); free((void *)p); return p[0]; }\n' >"$T/probe.c"
brew_bin=$(brew --prefix llvm 2>/dev/null)
for dir in "" ${brew_bin:+"$brew_bin/bin"}; do
    cc=clang
    [ -n "$dir" ] && cc="$dir/clang"
    "$cc" -fsanitize=address -g "$T/probe.c" -o "$T/probe" >/dev/null 2>&1 || continue
    perl -e 'alarm 30; exec @ARGV' "$T/probe" >/dev/null 2>"$T/probe.err"
    if [ $? -ne 0 ] && grep -q heap-use-after-free "$T/probe.err"; then
        asan_dir=$dir
        break
    fi
done
if [ "$asan_dir" = none ]; then
    echo "mode: debug (AddressSanitizer not available)"
    aye build "$D" --mode debug -o "$T/checklist" >"$T/build.log" 2>&1
else
    echo "mode: debug + AddressSanitizer${asan_dir:+ (clang from $asan_dir)}"
    PATH="${asan_dir:+$asan_dir:}$PATH" \
        aye build "$D" --mode debug --cflags -fsanitize=address -o "$T/checklist" >"$T/build.log" 2>&1
fi
if [ $? -ne 0 ]; then
    echo "FAIL build"; tail -n 20 "$T/build.log"; exit 1
fi

fail=0
# t <name> <command> <input file> <want status> <want stdout file> [<want stderr line>]
t() {
    local name=$1 cmd=$2 inp=$3 want=$4 exp=$5 errline=${6:-}
    perl -e 'alarm 20; exec @ARGV' "$T/checklist" "$cmd" <"$inp" >"$T/out" 2>"$T/err"
    local got=$?
    if grep -qiE 'sanitizer|panic|leak' "$T/err"; then
        echo "FAIL $name ($cmd): report on stderr (status $got)"
        head -n 15 "$T/err"
        fail=1
    elif [ "$got" -ne "$want" ] || ! cmp -s "$T/out" "$exp"; then
        echo "FAIL $name ($cmd): status $got (want $want)"
        diff "$exp" "$T/out" | head -n 10
        head -n 5 "$T/err"
        fail=1
    elif [ -n "$errline" ] && ! grep -qxF "$errline" "$T/err"; then
        echo "FAIL $name ($cmd): no line '$errline' on stderr"
        head -n 5 "$T/err"
        fail=1
    else
        echo "ok $name ($cmd)"
    fi
}
# e <file> <text>: write the text to a file of the temp dir
e() { printf '%s' "$2" >"$T/$1"; }

# Without templates: as before.
e plain.in $'release\n  design ~10\n  build\n    parser ~15\n'
e plain.print $'1 release (25 min)\n  1.1 design (10 min)\n  1.2 build (15 min)\n    1.2.1 parser (15 min)\n'
e plain.total $'25 min in 4 items\n'
e plain.leaves $'release / design (10 min)\nrelease / build / parser (15 min)\n'
for c in print total leaves; do t plain $c "$T/plain.in" 0 "$T/plain.$c"; done

# The example of the change request.
e ex.in $'release\n  use review\n  build ~5\n    parser ~15\n    use review\ntemplate review\n  read ~10\n  use sign\n  comment ~5\ntemplate sign\n  sign off ~1\n'
e ex.print $'1 release (52 min)\n  1.1 read (10 min)\n  1.2 sign off (1 min)\n  1.3 comment (5 min)\n  1.4 build (36 min)\n    1.4.1 parser (15 min)\n    1.4.2 read (10 min)\n    1.4.3 sign off (1 min)\n    1.4.4 comment (5 min)\n'
e ex.total $'52 min in 9 items\n'
e ex.leaves $'release / read (10 min)\nrelease / sign off (1 min)\nrelease / comment (5 min)\nrelease / build / parser (15 min)\nrelease / build / read (10 min)\nrelease / build / sign off (1 min)\nrelease / build / comment (5 min)\n'
for c in print total leaves; do t example $c "$T/ex.in" 0 "$T/ex.$c"; done

# An unknown template.
e unk.in $'release\n  use review\n  use deploy\n  build ~5\ntemplate review\n  read ~10\n'
e empty ''
for c in print total leaves; do t unknown $c "$T/unk.in" 1 "$T/empty" 'unknown template deploy'; done

# A top-level use, an empty template, estimates on template and use lines,
# a template whose items have items.
e edge.in $'use intro ~7\nsetup ~3\n  use nothing\n  use intro\ntemplate nothing ~9\ntemplate intro ~4\n  hello ~2\n    wave ~1\n    use nothing\n'
e edge.print $'1 hello (3 min)\n  1.1 wave (1 min)\n2 setup (6 min)\n  2.1 hello (3 min)\n    2.1.1 wave (1 min)\n'
e edge.total $'9 min in 5 items\n'
e edge.leaves $'hello / wave (1 min)\nsetup / hello / wave (1 min)\n'
for c in print total leaves; do t edges $c "$T/edge.in" 0 "$T/edge.$c"; done

# Large: 400 tasks, each using a template twice (once one level deeper),
# templates before and after the tasks, a top-level use at the end.
N=400
perl -e '
    my $n = shift;
    print "template step\n  prepare ~1\n  use check\n  finish ~2\n";
    for my $i (1..$n) { print "task $i\n  use step\n  part ~5\n    use check\n" }
    print "use check\ntemplate check\n  look ~3\n  note ~4\n";
' $N >"$T/big.in"
perl -e '
    my $n = shift;
    for my $i (1..$n) {
        print "$i task $i (22 min)\n  $i.1 prepare (1 min)\n  $i.2 look (3 min)\n";
        print "  $i.3 note (4 min)\n  $i.4 finish (2 min)\n  $i.5 part (12 min)\n";
        print "    $i.5.1 look (3 min)\n    $i.5.2 note (4 min)\n";
    }
    printf "%d look (3 min)\n%d note (4 min)\n", $n + 1, $n + 2;
' $N >"$T/big.print"
printf '%d min in %d items\n' $((22 * N + 7)) $((8 * N + 2)) >"$T/big.total"
perl -e '
    my $n = shift;
    for my $i (1..$n) {
        print "task $i / prepare (1 min)\ntask $i / look (3 min)\ntask $i / note (4 min)\n";
        print "task $i / finish (2 min)\ntask $i / part / look (3 min)\ntask $i / part / note (4 min)\n";
    }
    print "look (3 min)\nnote (4 min)\n";
' $N >"$T/big.leaves"
for c in print total leaves; do t large $c "$T/big.in" 0 "$T/big.$c"; done

# Deep: template t0 uses t1 twice, ..., t9 uses t10 twice, each one level
# deeper; the copies made late hold uses still to replace.
perl -e '
    print "root\n  use t0\n";
    for my $k (0..9) { my $m = $k + 1; print "template t$k\n  a$k ~1\n    use t$m\n  b$k ~1\n    use t$m\n" }
    print "template t10\n  leaf ~1\n";
' >"$T/deep.in"
f=1
for k in 9 8 7 6 5 4 3 2 1 0; do f=$((2 + 2 * f)); done
printf '%d min in %d items\n' $f $((f + 1)) >"$T/deep.total"
t deep total "$T/deep.in" 0 "$T/deep.total"

exit $fail
