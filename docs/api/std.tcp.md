[Index](index.md)

# Module `std.tcp`

std.tcp: byte streams over TCP (RFC 0011, 7.4; release 0.9.21). Every function uses `Net`.

```drics
fn echo() -> Result<Bytes, Str> uses Net {
    let c = tcp.connect("example.com", 7)?
    tcp.write(c, "hello\n".bytes())?
    let reply = tcp.read(c, 4096)? // empty: the peer closed
    tcp.close(c)
    Ok(reply)
}
```

**Handles are names.** A `Conn` and a `Listener` are opaque: copying one copies the name,
and both copies are the one connection. Using a handle after `close` is an `Err`; when the
last copy is dropped, it is closed.

**Connecting** follows `http.send`'s rules, with the same code: in a sandboxed run the host
and port must be granted (`Net:HOST:PORT`, else R015); the name is resolved once, and every
address it gives must be public: loopback, private, link-local (the cloud metadata service),
unique-local, multicast and unspecified addresses are refused (R703) unless a
`Net:HOST:PORT` grant names that address, or `localhost`, and that port. The connection goes
to the address that was checked. `connect_tls` speaks TLS 1.2 or 1.3 (`rustls`) and always
checks the certificate against the `webpki-roots` store.

**Listening** needs `Net.listen:PORT` in a sandboxed run (`Net` and `Net:HOST` grants are for
connecting only) and binds loopback: `"8080"` and `":8080"` are `127.0.0.1:8080`, and port 0
lets the system choose (`local_addr` says which). Any address that is not loopback, such as
`0.0.0.0:8080`, needs a `Net.listen:ADDR:PORT` grant that names it, with or without
`--allow` (R711).

**Limits.** Every connect, read, write and accept waits at most 30 seconds (the `_timeout`
forms take another, up to an hour), and is then an `Err`. One read gives at most `max` bytes,
at most 16 MiB; one write sends at most 64 MiB; a run holds at most 1,024 open handles.

**The journal.** Each call is one event (`tcp.connect`, `tcp.read`, ...), handles appear as
`{"$handle":["tcp.Conn",1]}`, numbered in order, so `drics replay` runs with no socket.
`--fakes` answers a connection by its host, port and TLS, then its reads in order; a read
past the recorded ones is the peer closing. The bytes are recorded as they are: nothing in
them is redacted. `drics test` denies `Net` unless `--allow` grants it or `--fakes` answers
it. `drics build` refuses this module (E651).

Source: `src/std/tcp.drc`

## Contents

- [type `Conn`](#type-conn): A connection. It is opaque: only `connect`, `connect_tls` and `accept` make one.
- [type `Listener`](#type-listener): A listening socket. It is opaque: only `listen` makes one.
- [fn `connect`](#fn-connect): A plain TCP connection to `host` and `port`, within 30 seconds.
- [fn `connect_tls`](#fn-connect_tls): A TLS connection to `host` and `port`, its certificate checked, within 30 seconds.
- [fn `connect_timeout`](#fn-connect_timeout): `connect` or `connect_tls`, within `timeout_ms`.
- [fn `read`](#fn-read): At most `max` bytes, as soon as some arrive, within 30 seconds; empty when the peer closed.
- [fn `read_timeout`](#fn-read_timeout): `read`, within `timeout_ms`.
- [fn `write`](#fn-write): All of `data`, within 30 seconds.
- [fn `write_timeout`](#fn-write_timeout): `write`, within `timeout_ms`.
- [fn `close`](#fn-close): Closes the connection, for every copy of the handle. A second close does nothing.
- [fn `listen`](#fn-listen): A listener on `addr` (loopback unless it names another address; see above).
- [fn `accept`](#fn-accept): The next connection, within 30 seconds.
- [fn `accept_timeout`](#fn-accept_timeout): `accept`, within `timeout_ms`.
- [fn `local_addr`](#fn-local_addr): The address the listener is bound to, as `127.0.0.1:41234`: the port the system chose for 0.

<a id="type-conn"></a>

## type `Conn`

```drics
pub type Conn {

}
```

Line 43.

A connection. It is opaque: only `connect`, `connect_tls` and `accept` make one.

<a id="type-listener"></a>

## type `Listener`

```drics
pub type Listener {

}
```

Line 46.

A listening socket. It is opaque: only `listen` makes one.

<a id="fn-connect"></a>

## fn `connect`

```drics
pub fn connect(host: Str, port: Int) -> Result<Conn, Str> uses Net
```

Effects: Net. Line 63.

A plain TCP connection to `host` and `port`, within 30 seconds.

<a id="fn-connect_tls"></a>

## fn `connect_tls`

```drics
pub fn connect_tls(host: Str, port: Int) -> Result<Conn, Str> uses Net
```

Effects: Net. Line 68.

A TLS connection to `host` and `port`, its certificate checked, within 30 seconds.

<a id="fn-connect_timeout"></a>

## fn `connect_timeout`

```drics
pub fn connect_timeout(host: Str, port: Int, tls: Bool, timeout_ms: Int) -> Result<Conn, Str> uses Net
```

Effects: Net. Line 73.

`connect` or `connect_tls`, within `timeout_ms`.

<a id="fn-read"></a>

## fn `read`

```drics
pub fn read(c: Conn, max: Int) -> Result<Bytes, Str> uses Net
```

Effects: Net. Line 78.

At most `max` bytes, as soon as some arrive, within 30 seconds; empty when the peer closed.

<a id="fn-read_timeout"></a>

## fn `read_timeout`

```drics
pub fn read_timeout(c: Conn, max: Int, timeout_ms: Int) -> Result<Bytes, Str> uses Net
```

Effects: Net. Line 83.

`read`, within `timeout_ms`.

<a id="fn-write"></a>

## fn `write`

```drics
pub fn write(c: Conn, data: Bytes) -> Result<Unit, Str> uses Net
```

Effects: Net. Line 88.

All of `data`, within 30 seconds.

<a id="fn-write_timeout"></a>

## fn `write_timeout`

```drics
pub fn write_timeout(c: Conn, data: Bytes, timeout_ms: Int) -> Result<Unit, Str> uses Net
```

Effects: Net. Line 93.

`write`, within `timeout_ms`.

<a id="fn-close"></a>

## fn `close`

```drics
pub fn close(c: Conn) uses Net
```

Effects: Net. Line 98.

Closes the connection, for every copy of the handle. A second close does nothing.

<a id="fn-listen"></a>

## fn `listen`

```drics
pub fn listen(addr: Str) -> Result<Listener, Str> uses Net
```

Effects: Net. Line 103.

A listener on `addr` (loopback unless it names another address; see above).

<a id="fn-accept"></a>

## fn `accept`

```drics
pub fn accept(l: Listener) -> Result<Conn, Str> uses Net
```

Effects: Net. Line 108.

The next connection, within 30 seconds.

<a id="fn-accept_timeout"></a>

## fn `accept_timeout`

```drics
pub fn accept_timeout(l: Listener, timeout_ms: Int) -> Result<Conn, Str> uses Net
```

Effects: Net. Line 113.

`accept`, within `timeout_ms`.

<a id="fn-local_addr"></a>

## fn `local_addr`

```drics
pub fn local_addr(l: Listener) -> Str uses Net
```

Effects: Net. Line 118.

The address the listener is bound to, as `127.0.0.1:41234`: the port the system chose for 0.
