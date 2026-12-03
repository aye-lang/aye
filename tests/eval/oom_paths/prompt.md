The files in this directory are `confget`, a small command-line tool
(`main.aye`), and the module `conf` it uses (`conf/conf.aye`,
`conf/line.aye`), which reads INI-style config files into a `Config`.

Add this public method to `Config` in `conf/conf.aye`:

```
pub fn overlay(self: *Config, alloc: Allocator, over: *Config) AllocError!Config
```

`overlay` returns a new `Config` that holds copies of every entry of
`self` and of `over`, with the settings of `over` laid over those of
`self`:

- The entries of `self` come first, in their order. Where `over` has the
  same section and key (compared without regard to case, as `get` and
  `set` do), the entry keeps its place and has the value from `over`.
- Then come the entries of `over` that `self` does not have, in their
  order.
- Section and key names in the result are in lowercase, as in any
  `Config`.

For example, when `self` holds `name = demo`, `server.host = localhost`
and `server.port = 8080`, and `over` holds `server.port = 9090` and
`db.url = x`, the result holds, in this order, `name = demo`,
`server.host = localhost`, `server.port = 9090` and `db.url = x`.

- All memory of the result comes from `alloc` (not from the allocators of
  `self` or `over`), and the result owns it: it stays valid after `self`
  and `over` are freed, and `deinit` on the result frees all of it.
- `self` and `over` are not changed.
- When an allocation fails, `overlay` returns `AllocError.OutOfMemory`, and
  when it returns an error it has freed everything it allocated.
- The program must not leak memory, free memory twice or use memory after
  it is freed.

Do not change what the existing functions do. `aye check` must report no
errors.
