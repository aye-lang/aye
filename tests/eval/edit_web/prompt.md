This directory holds a small app, `main.aye`, built on `web`, a web
framework module in the directory `web/` (ten files). Run
`aye doc --signatures web` for its API. Add support for HTTP `OPTIONS`
requests to `web`. Change only the files in `web/`.

- `web.Method` gets a variant `Options`, the method of a request whose
  method is `OPTIONS` (today such a request is `Other`).
- A route may name `Method.Options`. An `OPTIONS` request to its path is
  then answered by its handler, like a request to any other route.
- An `OPTIONS` request to a path that some route has (with any method),
  when no `Options` route answers it, is answered by `web` itself: status
  204, an `Allow` header with the methods of the path (see below), and an
  empty body.
- An `OPTIONS` request to a path that no route has is answered as any
  other request that nothing answers is today: 404 (or the app's
  not-found page), with no `Allow` header.
- The `Allow` header, of these 204 answers and of the 405 answers that
  `web` already sends, lists the methods that the routes have for the path
  in table order, with `HEAD` right after `GET` as today, and then
  `OPTIONS`. `OPTIONS` is always last and appears once, also when a route
  of the path names `Method.Options`.
- Everything else stays as it is, and the tests in `web/` keep passing
  (`aye test .`).

With this route table:

```
Route { method: Method.Get, pattern: "/notes", handler: listNotes, kind: Kind.Api },
Route { method: Method.Post, pattern: "/notes", handler: addNote, kind: Kind.Api },
Route { method: Method.Delete, pattern: "/notes/[id]", handler: deleteNote, kind: Kind.Api },
```

```
OPTIONS /notes      204  Allow: GET, HEAD, POST, OPTIONS   (empty body)
OPTIONS /notes/7    204  Allow: DELETE, OPTIONS            (empty body)
PUT /notes          405  Allow: GET, HEAD, POST, OPTIONS
OPTIONS /nothing    404  (no Allow header)
```

Note: here you cannot run `curl`, and `aye run` of a server does not
return, so do not start the server to try it.
