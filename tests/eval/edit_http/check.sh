#!/bin/bash
# check.sh <dir>: copy <dir> (a changed copy of start/) to a temp dir, put
# hidden/main.aye in place of its main.aye, build it with `aye` from PATH,
# start it on free ports (once without a request limit, once with
# maxRequests = 3) and test it over loopback. Exit 0 when every case passes,
# 2 when there is no <dir>.
set -u
[ -n "${1:-}" ] || { echo "usage: check.sh <dir>" >&2; exit 2; }
H=$(cd "$(dirname "$0")" && pwd)
D=$(cd "$1" && pwd) || exit 2
T=$(mktemp -d)
PIDS=
trap 'for p in $PIDS; do kill "$p" 2>/dev/null; done; rm -rf "$T"' EXIT
mkdir "$T/src"
cp -R "$D/." "$T/src/"
cp "$H/hidden/main.aye" "$T/src/main.aye"
cd "$T"
aye build "$T/src" -o "$T/prog" >"$T/build.log" 2>&1 || {
    echo "FAIL build"; tail -n 20 "$T/build.log"; exit 1
}
freeport() {
    python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'
}
# start <name> <port> [maxRequests]: start the server and wait until it answers.
start() {
    local name=$1 port=$2
    shift
    "$T/prog" "$@" >"$T/$name.out" 2>"$T/$name.err" &
    local pid=$!
    PIDS="$PIDS $pid"
    for _ in $(seq 1 50); do
        if ! kill -0 "$pid" 2>/dev/null; then break; fi
        if curl -s -o /dev/null "http://127.0.0.1:$port/"; then return 0; fi
        sleep 0.2
    done
    echo "FAIL start $name: no server on port $port"; head -n 5 "$T/$name.err"; exit 1
}
P0=$(freeport)
start plain "$P0"
P3=$(freeport)
start limit "$P3" 3
fail=0
# t <name> <port> <path> <want status> <want body>: one request with curl.
t() {
    local name=$1 port=$2 path=$3 want=$4
    printf '%s' "$5" >"$T/want"
    local got
    got=$(curl -s -m 5 -o "$T/body" -w '%{http_code}' "http://127.0.0.1:$port$path")
    if [ "$got" != "$want" ]; then
        echo "FAIL $name: status $got (want $want)"; fail=1
    elif ! cmp -s "$T/body" "$T/want"; then
        echo "FAIL $name: body"; diff "$T/want" "$T/body" | head -n 5; fail=1
    else
        echo "ok $name"
    fi
}
t plain_hello "$P0" /hello 200 $'hello, world\n'
t plain_not_found "$P0" /nope 404 $'not found\n'
t limit_hello "$P3" /hello 200 $'hello, world\n'
t limit_not_found "$P3" /nope 404 $'not found\n'
# The keep-alive cases, on raw sockets.
cat >"$T/conn.py" <<'PY'
import socket, sys

PORT0, PORT3 = int(sys.argv[1]), int(sys.argv[2])
REQ = b"GET /hello HTTP/1.1\r\nHost: x\r\n\r\n"
fails = 0

def connect(port):
    s = socket.create_connection(("127.0.0.1", port), timeout=5)
    s.settimeout(5)
    return s

class Reader:
    def __init__(self, s):
        self.s, self.buf = s, b""

    def more(self):
        d = self.s.recv(65536)
        if not d:
            raise EOFError("closed by the server")
        self.buf += d

    # One response: (status, {lowercase header name: value}, body).
    def response(self):
        while b"\r\n\r\n" not in self.buf:
            self.more()
        head, self.buf = self.buf.split(b"\r\n\r\n", 1)
        lines = head.decode("latin-1").split("\r\n")
        status = int(lines[0].split(" ")[1])
        hs = {}
        for l in lines[1:]:
            k, v = l.split(":", 1)
            hs[k.strip().lower()] = v.strip()
        n = int(hs.get("content-length", "0"))
        while len(self.buf) < n:
            self.more()
        body, self.buf = self.buf[:n], self.buf[n:]
        return status, hs, body

    # True when the server closes the connection with nothing more sent.
    def closed(self):
        if self.buf:
            return False
        try:
            d = self.s.recv(65536)
        except socket.timeout:
            return False
        except ConnectionResetError:
            return True
        return d == b""

def says_close(hs):
    return hs.get("connection", "").lower() == "close"

def case(name, f):
    global fails
    try:
        err = f()
    except (EOFError, OSError, ValueError, IndexError) as e:
        err = "connection: %s" % (e,)
    if err:
        print("FAIL %s: %s" % (name, err))
        fails += 1
    else:
        print("ok " + name)

# n requests one after another on one connection; the responses.
def sequential(s, n):
    r, out = Reader(s), []
    for _ in range(n):
        s.sendall(REQ)
        out.append(r.response())
    return r, out

def bad(out, i):
    st, hs, body = out[i]
    if st != 200 or body != b"hello, world\n":
        return "response %d: status %d, body %r" % (i + 1, st, body)
    return None

def no_limit():
    s = connect(PORT0)
    r, out = sequential(s, 6)
    for i in range(6):
        e = bad(out, i)
        if e:
            return e
        if says_close(out[i][1]):
            return "response %d has Connection: close" % (i + 1)
    s.close()

def limit_three():
    s = connect(PORT3)
    r, out = sequential(s, 3)
    for i in range(3):
        e = bad(out, i)
        if e:
            return e
    for i in range(2):
        if says_close(out[i][1]):
            return "response %d has Connection: close" % (i + 1)
    if not says_close(out[2][1]):
        return "response 3 has no Connection: close"
    if not r.closed():
        return "connection still open after response 3"
    s.close()

def limit_per_connection():
    a = connect(PORT3)
    ra, outa = sequential(a, 2)
    b = connect(PORT3)
    rb, outb = sequential(b, 2)
    for o in outa + outb:
        if o[0] != 200 or says_close(o[1]):
            return "one of the first two responses of a connection has Connection: close"
    for name, s, r in (("first", a, ra), ("second", b, rb)):
        s.sendall(REQ)
        st, hs, body = r.response()
        if st != 200 or not says_close(hs):
            return "response 3 on the %s connection has no Connection: close" % name
    a.close()
    b.close()

def limit_pipelined():
    s = connect(PORT3)
    s.sendall(REQ * 4)
    r = Reader(s)
    out = [r.response() for _ in range(3)]
    for i in range(3):
        e = bad(out, i)
        if e:
            return e
    if not says_close(out[2][1]):
        return "response 3 has no Connection: close"
    if not r.closed():
        return "request 4 answered, or connection still open"
    s.close()

def client_close():
    s = connect(PORT3)
    s.sendall(b"GET /hello HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
    r = Reader(s)
    e = bad([r.response()], 0)
    if e:
        return e
    if not r.closed():
        return "connection still open after Connection: close"
    s.close()

case("no_limit_keeps_open", no_limit)
case("limit_closes_after_3", limit_three)
case("limit_per_connection", limit_per_connection)
case("limit_pipelined", limit_pipelined)
case("client_close", client_close)
sys.exit(1 if fails else 0)
PY
python3 "$T/conn.py" "$P0" "$P3" || fail=1
t plain_again "$P0" /hello 200 $'hello, world\n'
t limit_again "$P3" /hello 200 $'hello, world\n'
exit $fail
