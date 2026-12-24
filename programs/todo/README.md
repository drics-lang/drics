# todo: a to-do list served as a REST API

Since 0.9.21 this program is a real HTTP server (RFC 0011, 7.3): `std.http`'s `serve_state`, with
`std.json` bodies, `std.url` paths and queries, and `std.time` to check dates. It replaced the
command-line version of gate G0 ([docs/gates/G0.md](../../docs/gates/G0.md)), which kept tasks in
a text file and read its command from `TODO_CMD`; that version is in the 0.9.20 release.

```sh
cargo build --release
TODO_FILE=todos.json target/release/drics run programs/todo/todo.drc serve 127.0.0.1:8080
```
```
todo: 0 to-do(s) from todos.json
http.serve: listening on http://127.0.0.1:8080
```

Without `serve`, it prints its usage and ends. The address must be loopback unless a
`Net.listen:ADDR:PORT` grant names another (R711); `:0` lets the system choose a port, which the
`listening on` line gives. To run it sandboxed: `--allow Io,Env,File:todos.json,Net.listen:8080`.

## The API

| Request | Response |
|---|---|
| `GET /todos` | `200` and the list, by priority (high, medium, low), then due date (none last), then id. Filters, combined with AND: `?done=true\|false`, `?tag=NAME`, `?priority=high\|medium\|low`; another is `400` |
| `POST /todos` with `{"title", "priority"?, "due"?, "tags"?}` | `201`, the to-do, and `location: /todos/ID`. Priority defaults to medium |
| `GET /todos/ID` | `200` and the to-do, or `404` |
| `PATCH /todos/ID` with any of `{"title", "done", "priority", "due", "tags"}` | `200` and the to-do; `"due": ""` clears the due date |
| `DELETE /todos/ID` | `204`, or `404` |
| `DELETE /todos?done=true` | `200` and `{"removed": N}` |
| `GET /stats` | `{"total", "open", "done"}` |
| `GET /health` | `ok` |

A to-do is `{"id", "title", "done", "priority", "due", "tags"}`. A title is 1 to 200 characters
with no control characters (trimmed); a due date is a real calendar day, `YYYY-MM-DD`; a tag is
lowercase letters, digits, `-` and `_`, at most 30 of them, and a to-do has at most 10 (repeats
are dropped). Ids are never reused. Errors are `{"error": "..."}` with `400`, `404`, `405` (with
an `allow` header) or `415` (a body without `content-type: application/json`).

```
$ curl -s -X POST localhost:8080/todos -H 'content-type: application/json' \
    -d '{"title": "buy milk", "priority": "high", "due": "2026-12-24", "tags": ["shop"]}'
{"id":1,"title":"buy milk","done":false,"priority":"high","due":"2026-12-24","tags":["shop"]}

$ curl -s -X PATCH localhost:8080/todos/1 -H 'content-type: application/json' -d '{"done": true}'
{"id":1,"title":"buy milk","done":true,"priority":"high","due":"2026-12-24","tags":["shop"]}

$ curl -s -X POST localhost:8080/todos -H 'content-type: application/json' -d '{"title": "x", "due": "2026-02-30"}'
{"error":"bad date `2026-02-30`: there is no such day"}
```

The server's own limits apply before the program sees a request (`http.limits()`: a 64 KiB head,
30 s to send a request, 128 connections, ...), and a request that could smuggle another is
refused with 400.

## How it is built

`handle(store, request) -> (store, response)` is the whole API, and it is pure. `serve` hands the
server a wrapper, `persist`, that calls it and writes `TODO_FILE` when the store changed: the one
effect it adds is `File`, and the server's `uses e` carries it, so the effect checker sees
exactly what the handler does. The file is the store as JSON (`json.pretty`), read when the
server starts; a file that is not a store stops the start with an error.

## Tests

```sh
target/release/drics test programs/todo/todo.drc
target/release/drics test --props programs/todo/todo.drc
```

Seventeen tests run with no socket. Six call `handle` directly: posting, ordering and filters,
reading, patching and deleting by id, every 400 with its message, clearing done to-dos, stats,
health, 405 and 404, and the file format's round trip; eleven more check the validators, ids,
filters, patches, defaults, stats and content types one by one. `--props` checks nine contracts with random
input, among them `handle`'s: for any valid store and any request (random method, target,
headers and body), it does not crash, keeps the ids valid and answers with a status from 200
to 599. The end-to-end test over loopback, on both engines, is
`the_todo_program_serves_its_api_over_loopback` in [tests/serve.rs](../../tests/serve.rs): it
starts the server on `127.0.0.1:0`, drives the API with real requests, and checks the file.
