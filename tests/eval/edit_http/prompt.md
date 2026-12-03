This directory holds `main.aye`, a small HTTP server, and `http/http.aye`,
a local copy of the HTTP module it imports (`import http`). Add a limit on
the number of requests served on one keep-alive connection to the `Server`
of `http/http.aye`.

- `Server` gets a public field `maxRequests: u32`, set like `workers`:
  after `listen` and before `run`. `listen` sets it to 0, which means no
  limit: the server behaves as it does now.
- When `maxRequests` is N > 0, the server answers at most N requests on one
  connection. The response to request number N of a connection has the
  header `Connection: close`, and the server closes the connection once that
  response is written, as it does now for a request with
  `Connection: close`. Requests that the client sent after request N on that
  connection (pipelined) get no response.
- The count is per connection: a new connection starts at 0.
- Everything else stays as it is: the responses before request N, the
  status codes and bodies, a client's own `Connection: close`.

With `s.maxRequests = 3` after `listen`, three requests on one connection:

```
GET /hello HTTP/1.1      ->  HTTP/1.1 200 OK         (no Connection header)
GET /hello HTTP/1.1      ->  HTTP/1.1 200 OK         (no Connection header)
GET /hello HTTP/1.1      ->  HTTP/1.1 200 OK
                             Connection: close
                         ->  the server closes the connection
```

The change is checked with another `main.aye` in place of this one, which
uses `http.listen`, sets `maxRequests` and serves `/hello`; `main.aye` here
need not change.

Note: here you cannot run `curl`, and `aye run` of a server does not
return, so do not start the server to try it.
