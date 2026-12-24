# SQLite JSON API

This example serves one signed 64-bit integer on loopback. SQLite creates the
database on first use and keeps the value across restarts. The build needs
libclang, the SQLite headers and the SQLite library. From the checkout root:

```sh
aye build --mode fast kit/examples/sqlite-value -o /tmp/sqlite-value
/tmp/sqlite-value ./value.sqlite 8080
```

The server prints its port when ready. In another terminal:

```sh
curl -i -X PUT -H 'Content-Type: application/json' \
  -d '{"value":9007199254740993}' http://127.0.0.1:8080/value
curl http://127.0.0.1:8080/value
```

Both responses contain `{"value":9007199254740993}`. A new database starts
at zero. A missing, fractional or out-of-range integer returns HTTP 400.
`aye test kit/examples/sqlite-value --leak-check` checks the handlers and
allocation failures. To check the server across a restart, run:

```sh
python3 scripts/bench/sqlite_value.py --http-smoke /tmp/sqlite-value
```

## Measurement

From the repository root, run `python3 scripts/bench/sqlite_value.py --aye
/path/to/aye`. Each of three processes writes 42, closes the file, reopens it,
then times 10,000 reads. Each read parses a GET request with `std.http`,
invokes the server's handler against SQLite, and serializes the HTTP response.
The driver checks every response and reads the final row with Python's SQLite
module. This measures the single-threaded request path with a warm file cache.
Socket I/O and request scheduling are outside the timing interval.

On arm64 macOS 26.5 with a fast build and system SQLite, the three read loops
took 64, 78 and 64 ms. The median was **64 ms**. The median peak RSS of
the replay processes was 6,504,448 bytes. The server executable was 88,216
bytes before stripping and links the system libraries dynamically.
