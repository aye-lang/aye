#!/bin/bash
# check.sh <dir>: copy <dir>/web next to hidden/main.aye in a temp dir, run
# the module's own tests (aye test of web/), build the app with `aye` from PATH, start it on a
# free port and send it a scripted sequence of requests (a perl client).
# Exit 0 when every case passes, 2 when there is no <dir>.
set -u
[ -n "${1:-}" ] || { echo "usage: check.sh <dir>" >&2; exit 2; }
D=$(cd "$1" && pwd) || exit 2
H=$(cd "$(dirname "$0")" && pwd)/hidden
T=$(mktemp -d)
PID=
trap '[ -n "$PID" ] && kill "$PID" 2>/dev/null; rm -rf "$T"' EXIT
mkdir "$T/app"
cp -R "$D/web" "$T/app/web"
cp "$H/main.aye" "$T/app/main.aye"
cd "$T"
perl -e 'alarm 50; exec @ARGV' aye test "$T/app/web" >"$T/test.log" 2>&1 || {
    echo "FAIL aye test"; tail -n 20 "$T/test.log"; exit 1
}
echo "ok aye test"
perl -e 'alarm 50; exec @ARGV' aye build "$T/app" -o "$T/prog" >"$T/build.log" 2>&1 || {
    echo "FAIL build"; tail -n 20 "$T/build.log"; exit 1
}
"$T/prog" --port 0 >"$T/stdout" 2>"$T/err" &
PID=$!
PORT=
for _ in $(seq 1 50); do
    PORT=$(sed -n 's/^listening on 127\.0\.0\.1:\([0-9][0-9]*\)$/\1/p' "$T/stdout")
    [ -n "$PORT" ] && break
    kill -0 "$PID" 2>/dev/null || break
    sleep 0.1
done
if [ -z "$PORT" ]; then
    echo "FAIL start: no 'listening on' line"; head -n 5 "$T/err"; exit 1
fi
# req <method> <path>: one request with `Connection: close`; writes the
# status to $T/status, the header lines to $T/headers, the body to $T/body.
req() {
    perl -MIO::Socket::INET -e '
        alarm 10;
        my ($port, $method, $path, $dir) = @ARGV;
        my $s = IO::Socket::INET->new(PeerAddr => "127.0.0.1", PeerPort => $port, Proto => "tcp")
            or die "connect: $!\n";
        print $s "$method $path HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: 0\r\n\r\n";
        local $/;
        my $r = <$s>;
        $r = "" unless defined $r;
        my $i = index($r, "\r\n\r\n");
        die "no head\n" if $i < 0;
        my @lines = split /\r\n/, substr($r, 0, $i);
        my ($status) = (shift(@lines) =~ m{^HTTP/1\.[01] (\d{3})});
        open my $f, ">", "$dir/status"; print $f ($status // ""); close $f;
        open $f, ">", "$dir/headers"; print $f map { "$_\n" } @lines; close $f;
        open $f, ">", "$dir/body"; print $f substr($r, $i + 4); close $f;
    ' "$PORT" "$1" "$2" "$T"
}
# header <name>: the value of the first header <name> (any case), or nothing.
header() {
    perl -ne 'BEGIN { $n = lc shift } if (/^([^:]+):\s*(.*?)\s*$/ && lc $1 eq $n) { print $2; exit }' "$1" "$T/headers"
}
fail=0
# t <name> <method> <path> <want status> <want body> [<header> <want value>]...
# A want value of `-` means: no such header.
t() {
    local name=$1 method=$2 path=$3 want=$4 body=$5
    shift 5
    rm -f "$T/status" "$T/headers" "$T/body"
    if ! req "$method" "$path" 2>"$T/req.err"; then
        echo "FAIL $name: $method $path: $(head -n 1 "$T/req.err")"; fail=1; return
    fi
    local got
    got=$(cat "$T/status")
    if [ "$got" != "$want" ]; then
        echo "FAIL $name: $method $path: status $got (want $want)"; head -c 200 "$T/body"; echo; fail=1; return
    fi
    printf '%s' "$body" >"$T/want"
    if ! cmp -s "$T/want" "$T/body"; then
        echo "FAIL $name: $method $path: body '$(head -c 200 "$T/body")' (want '$body')"; fail=1; return
    fi
    while [ $# -ge 2 ]; do
        local v
        v=$(header "$1")
        if [ "$2" = "-" ]; then
            if grep -qi "^$1:" "$T/headers"; then
                echo "FAIL $name: $method $path: unexpected $1: $v"; fail=1; return
            fi
        elif [ "$v" != "$2" ]; then
            echo "FAIL $name: $method $path: $1 '$v' (want '$2')"; fail=1; return
        fi
        shift 2
    done
    echo "ok $name"
}
# What web already did.
t home GET / 200 'home' Content-Type 'text/html; charset=utf-8'
t list GET /notes 200 '{"notes":[]}' Content-Type 'application/json'
t add POST /notes 201 '{"ok":true}'
t head HEAD /notes 200 '' Content-Length 12
t delete DELETE /notes/5 200 'deleted 5'
t api_error GET /fail 409 '{"error":"Conflict"}'
t rest GET /docs/a/b 200 'a/b'
t custom_get GET /custom 200 'custom get'
t not_found GET /nothing 404 'Not Found' Allow -
t not_found_post POST /nothing 404 'Not Found'
# The Allow header of a 405 now ends in OPTIONS.
t not_allowed PATCH /notes 405 'Method Not Allowed' Allow 'GET, HEAD, POST, OPTIONS'
t not_allowed_param GET /notes/5 405 'Method Not Allowed' Allow 'DELETE, OPTIONS'
t not_allowed_root POST / 405 'Method Not Allowed' Allow 'GET, HEAD, OPTIONS'
t not_allowed_other BREW /notes 405 'Method Not Allowed' Allow 'GET, HEAD, POST, OPTIONS'
t not_allowed_custom PUT /custom 405 'Method Not Allowed' Allow 'GET, HEAD, OPTIONS'
# OPTIONS.
t options OPTIONS /notes 204 '' Allow 'GET, HEAD, POST, OPTIONS'
t options_slash OPTIONS /notes/ 204 '' Allow 'GET, HEAD, POST, OPTIONS'
t options_param OPTIONS /notes/7 204 '' Allow 'DELETE, OPTIONS'
t options_root OPTIONS / 204 '' Allow 'GET, HEAD, OPTIONS'
t options_rest OPTIONS /docs/x/y 204 '' Allow 'GET, HEAD, OPTIONS'
t options_query 'OPTIONS' '/notes?x=1' 204 '' Allow 'GET, HEAD, POST, OPTIONS'
t options_missing OPTIONS /nothing 404 'Not Found' Allow -
t options_route OPTIONS /custom 200 'custom options' X-Custom yes Allow -
exit $fail
