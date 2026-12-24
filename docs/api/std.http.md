[Index](index.md)

# Module `std.http`

std.http: the HTTP client (RFC 0011, 7.1; release 0.9.19) and server (7.3; 0.9.21). `send`,
`serve` and the functions that call them use `Net`; building requests and responses, and
reading them, is pure.

```drics
type Item { name: Str }

fn create(item: Item, key: Str) -> Result<Item, Str> uses Net {
    let resp = http.get("https://api.example.com/v1/now")?
    if resp.status != 200 {
        return Err(http.text(resp)?)
    }
    let mut req = http.with_json(http.request("POST", "https://api.example.com/v1/items"), item)
    req.headers.push(("authorization", "Bearer ${key}"))
    http.json(http.send(req)?.body)
}
```

HTTP/1.1, over TLS 1.2 or 1.3 (`rustls`) for `https`, with certificates always checked
against the `webpki-roots` trust store: nothing turns that off, and the system's store, proxy
settings and environment are never read. Plain `http` is allowed only to a host that a `Net:`
grant names, as in `--allow Net:127.0.0.1:8080`.

Before anything is sent, and again at each redirect, the host and port must be granted (else
the run stops with R015), and every address the host resolves to must be public: loopback,
private, link-local (the cloud metadata service), unique-local, multicast and unspecified
addresses are refused, IPv4 and IPv6 alike (R703), unless a `Net:HOST:PORT` grant names
that address, or `localhost`, and that port. The connection goes to the address that was
checked. At most 5 redirects are followed (R706), never from `https` to `http` (R706), and
`authorization` and `cookie` are dropped when one leaves the host. A response body is at
most 64 MiB (R704), its headers at most 64 KiB (R705). A header that could inject another
(CR or LF in a value) is refused (R707). `timeout_ms` bounds the whole call, redirects
included; `send` is `Err` only when no response arrived (a timeout, a refused connection, a
bad certificate), and any status, 404 or 500 included, is an `Ok`.

The client adds `user-agent: drics/<version>`, `accept-encoding: identity` and `connection:
close`; response header names are lowercase. In a trace, each `send` is one `http.send`
event, and the values of `authorization`, `proxy-authorization`, `cookie` and `set-cookie`
headers, and a URL with credentials, are kept only as their SHA-256 (RFC 0011, 3.4), so
`drics replay` and `--fakes` answer requests without the network. `drics test` denies `Net`
unless `--allow` grants it or `--fakes` answers it. `drics build` refuses this module (E651).

**The server.** A handler is a plain function from a `Request` to a `Response`, so a pure
handler is tested by calling it, with no socket, no grant and no fake:

```drics
import std.url

fn handle(req: http.Request) -> http.Response {
    if req.method == "GET" and url.path(req.url) == "/hello" {
        return http.respond(200, "hi")
    }
    http.respond(404, "not found")
}

fn main() -> Result<Unit, Str> uses Net {
    http.serve("127.0.0.1:8080", handle)
}

test "hello" {
    let resp = handle(http.request("GET", "/hello"))
    expect resp.status == 200
}
```

A request's `url` is its target (`/items/7?x=1`: `url.path` and `url.query` take it apart),
its header names are lowercase, and its `timeout_ms` is 0. The program handles **one request
at a time**, in the order they arrived; reading and writing bytes runs alongside, one thread
per connection, at most `max_conns`. `serve_state` threads a state value through the handler.

Listening needs `Net.listen:PORT` in a sandboxed run (the `Net` and `Net:HOST` grants are for
connecting only), and binds loopback: an address without a host, as `"8080"`, is
`127.0.0.1:8080`. Any other address, `0.0.0.0` above all, needs a `Net.listen:ADDR:PORT` grant
that names it, with or without `--allow` (R711). The run prints `http.serve: listening on
http://ADDR` on stderr. Requests are refused before the handler sees them when they break a
limit of `Limits` (414, 431, 413, 408, 503) or could smuggle a request (`content-length` with
`transfer-encoding`, two `content-length`s, bad chunks, bare CR or LF: 400). A response whose
header could inject another (CR, LF or NUL), or that sets `content-length`,
`transfer-encoding` or `connection`, is not sent: the client gets a 500, and stderr says why.
No TLS: put the server behind a proxy that terminates it. A signal (Ctrl-C, SIGTERM) ends the
process at once; `max_requests` ends `serve` cleanly with `Ok(())`. In a trace, each request
in (`http.next`) and response out (`http.reply`) is one event, with credential headers kept
only as their SHA-256, so `drics replay` runs a recorded session with no socket and compares
every response (R016).

Source: `src/std/http.drc`

## Contents

- [type `Request`](#type-request): A request to send. `timeout_ms` bounds the whole call.
- [type `Response`](#type-response): A response: any status. Header names are lowercase, in the order received.
- [fn `request`](#fn-request): A request with no headers, an empty body and a timeout of 30 seconds.
- [fn `with_json`](#fn-with_json): The request with `body` as its JSON body, and `content-type: application/json`.
- [fn `send`](#fn-send): Sends the request and follows its redirects: `Err` only if no response arrived.
- [fn `send_all`](#fn-send_all): Sends every request, up to 16 at a time; the results are in the order of the requests.
- [fn `get`](#fn-get): `GET url`, with the defaults of `request`.
- [fn `text`](#fn-text): The body of a response as text: strict UTF-8, `Err` naming the first byte that is not.
- [fn `json`](#fn-json): A body as UTF-8 JSON, decoded into any `Data` type: `let a: Answer = http.json(resp.body)?`.
- [fn `header`](#fn-header): The value of the first header named `name`, ignoring case.
- [type `Limits`](#type-limits): What a server takes before it refuses a request, and how long it waits.
- [fn `limits`](#fn-limits): The limits of `serve`: a request line of 8 KiB, a head of 64 KiB and 256 header lines, a body of 64 MiB, 30 seconds to read a request and to write a response, 5 seconds between kept-alive requests, 128 connections, 100 requests on a connection, and no end.
- [fn `serve`](#fn-serve): Serves `handler` on `addr` with the default limits, one request at a time, until the process ends.
- [fn `serve_with`](#fn-serve_with): `serve` with other limits; it returns `Ok(())` after `max_requests` exchanges, if not 0.
- [fn `serve_state`](#fn-serve_state): Serves a handler that threads a state: each request gets the state the last one left.
- [fn `serve_state_with`](#fn-serve_state_with): `serve_state` with other limits.
- [fn `respond`](#fn-respond): A text response: `content-type: text/plain; charset=utf-8`.
- [fn `respond_json`](#fn-respond_json): A JSON response: `content-type: application/json`.

<a id="type-request"></a>

## type `Request`

```drics
pub type Request {
    method: Str,
    url: Str,
    headers: List<Tuple<Str, Str>>,
    body: Bytes,
    timeout_ms: Int,
}
```

Line 99.

A request to send. `timeout_ms` bounds the whole call.

<a id="type-response"></a>

## type `Response`

```drics
pub type Response {
    status: Int,
    headers: List<Tuple<Str, Str>>,
    body: Bytes,
}
```

Line 108.

A response: any status. Header names are lowercase, in the order received.

<a id="fn-request"></a>

## fn `request`

```drics
pub fn request(method: Str, url: Str) -> Request
```

Effects: pure. Line 115.

A request with no headers, an empty body and a timeout of 30 seconds.

<a id="fn-with_json"></a>

## fn `with_json`

```drics
pub fn with_json<T: Data>(req: Request, body: T) -> Request
```

Effects: pure. Line 120.

The request with `body` as its JSON body, and `content-type: application/json`.

<a id="fn-send"></a>

## fn `send`

```drics
pub fn send(req: Request) -> Result<Response, Str> uses Net
```

Effects: Net. Line 140.

Sends the request and follows its redirects: `Err` only if no response arrived.

<a id="fn-send_all"></a>

## fn `send_all`

```drics
pub fn send_all(reqs: List<Request>) -> List<Result<Response, Str>> uses Net
```

Effects: Net. Line 145.

Sends every request, up to 16 at a time; the results are in the order of the requests.

<a id="fn-get"></a>

## fn `get`

```drics
pub fn get(url: Str) -> Result<Response, Str> uses Net
```

Effects: Net. Line 155.

`GET url`, with the defaults of `request`.

<a id="fn-text"></a>

## fn `text`

```drics
pub fn text(resp: Response) -> Result<Str, Str>
```

Effects: pure. Line 160.

The body of a response as text: strict UTF-8, `Err` naming the first byte that is not.

<a id="fn-json"></a>

## fn `json`

```drics
pub fn json<T: Data>(body: Bytes) -> Result<T, Str>
```

Effects: pure. Line 168.

A body as UTF-8 JSON, decoded into any `Data` type: `let a: Answer = http.json(resp.body)?`.

<a id="fn-header"></a>

## fn `header`

```drics
pub fn header(headers: List<Tuple<Str, Str>>, name: Str) -> Option<Str>
```

Effects: pure. Line 173.

The value of the first header named `name`, ignoring case.

<a id="type-limits"></a>

## type `Limits`

```drics
pub type Limits {
    max_line: Int,
    max_head: Int,
    max_headers: Int,
    max_body: Int,
    read_timeout_ms: Int,
    write_timeout_ms: Int,
    idle_timeout_ms: Int,
    max_conns: Int,
    max_keep_alive: Int,
    max_requests: Int,
}
```

Line 187.

What a server takes before it refuses a request, and how long it waits.

<a id="fn-limits"></a>

## fn `limits`

```drics
pub fn limits() -> Limits
```

Effects: pure. Line 203.

The limits of `serve`: a request line of 8 KiB, a head of 64 KiB and 256 header lines, a body
of 64 MiB, 30 seconds to read a request and to write a response, 5 seconds between kept-alive
requests, 128 connections, 100 requests on a connection, and no end.

<a id="fn-serve"></a>

## fn `serve`

```drics
pub fn serve(addr: Str, handler: Fn(Request) -> Response uses e) -> Result<Unit, Str> uses Net, e
```

Effects: Net, e. Line 236.

Serves `handler` on `addr` with the default limits, one request at a time, until the process
ends.

<a id="fn-serve_with"></a>

## fn `serve_with`

```drics
pub fn serve_with(addr: Str, l: Limits, handler: Fn(Request) -> Response uses e) -> Result<Unit, Str> uses Net, e
```

Effects: Net, e. Line 241.

`serve` with other limits; it returns `Ok(())` after `max_requests` exchanges, if not 0.

<a id="fn-serve_state"></a>

## fn `serve_state`

```drics
pub fn serve_state<S>(addr: Str, init: S, handler: Fn(S, Request) -> Tuple<S, Response> uses e) -> Result<Unit, Str> uses Net, e
```

Effects: Net, e. Line 269.

Serves a handler that threads a state: each request gets the state the last one left.

<a id="fn-serve_state_with"></a>

## fn `serve_state_with`

```drics
pub fn serve_state_with<S>(addr: Str, l: Limits, init: S, handler: Fn(S, Request) -> Tuple<S, Response> uses e) -> Result<Unit, Str> uses Net, e
```

Effects: Net, e. Line 278.

`serve_state` with other limits.

<a id="fn-respond"></a>

## fn `respond`

```drics
pub fn respond(status: Int, body: Str) -> Response
```

Effects: pure. Line 311.

A text response: `content-type: text/plain; charset=utf-8`.

<a id="fn-respond_json"></a>

## fn `respond_json`

```drics
pub fn respond_json<T: Data>(status: Int, body: T) -> Response
```

Effects: pure. Line 320.

A JSON response: `content-type: application/json`.
