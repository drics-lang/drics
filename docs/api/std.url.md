[Index](index.md)

# Module `std.url`

std.url: URLs (RFC 0011, 7.2; release 0.9.19). Pure.

```drics
let u = url.parse("https://api.example.com/v1/items?city=S%C3%A3o+Paulo#top")?
expect u.host == "api.example.com"
expect u.query == [("city", "São Paulo")]
expect url.format(u) == "https://api.example.com/v1/items?city=S%C3%A3o+Paulo#top"
expect url.encode_query([("q", "a&b c")]) == "q=a%26b+c"
expect url.escape("a b/c") == "a%20b%2Fc"                // for one path segment
expect url.unescape("a%20b") == Ok("a b")
```

`parse` follows the WHATWG URL Standard for the schemes http, https, ws, wss and ftp: the
scheme and host are lowercased, `\` is `/`, an IPv4 address in any of its forms (`0x7f.1`,
`2130706433`) becomes four decimals, an IPv6 address its shortest form, a default port is
dropped (`port` is None), the path's `.` and `..` are resolved, and the path and fragment are
kept percent-encoded, as the standard keeps them. The query is decoded into pairs, as a form
is (`+` is a space). The parser is the one the `Net` sandbox uses to read a URL's host, in
Rust, so the two never disagree about where a URL goes. It is stricter than the standard in
three ways: a host that is not ASCII is refused (write its `xn--` form), a URL with
credentials (`user:pass@`) is refused, and other schemes are refused. `format(parse(s)?)`
parses back to the same `Url`. `drics build` does not compile this module yet (E651).

Source: `src/std/url.drc`

## Contents

- [type `Url`](#type-url): A parsed URL. `port` is None for the scheme's default port; `path` and `fragment` are percent-encoded; `query` is decoded.
- [fn `parse`](#fn-parse): The parts of the absolute URL `s`, or why it is not one.
- [fn `format`](#fn-format): The URL as text: the inverse of `parse` for every `Url` that `parse` gave.
- [fn `query`](#fn-query): The pairs of a query, decoded as a form is (`+` is a space, `%XX` a byte; text that is not UTF-8 becomes U+FFFD): from `"a=1&b=x%20y"`, `"?a=1"`, a request target `"/p?a=1"` or a whole URL. A pair without `=` has the value `""`; empty pairs are skipped.
- [fn `path`](#fn-path): The path of a request target: `"/items/7?x=1"` gives `"/items/7"`.
- [fn `encode_query`](#fn-encode_query): Pairs as a query, encoded as a form is: `[("q", "a b"), ("n", "1")]` gives `"q=a+b&n=1"`.
- [fn `escape`](#fn-escape): `s` percent-encoded for one path segment: every byte but the unreserved `A-Z a-z 0-9 - . _ ~` becomes `%XX`, so `/`, `?` and `#` can never end the segment.
- [fn `unescape`](#fn-unescape): `s` with each `%XX` decoded: the inverse of `escape`. A `%` without two hex digits after it, or bytes that are not UTF-8, are an error. `+` stays `+` (use `query` for forms).

<a id="type-url"></a>

## type `Url`

```drics
pub type Url {
    scheme: Str,
    host: Str,
    port: Option<Int>,
    path: Str,
    query: List<Tuple<Str, Str>>,
    fragment: Option<Str>,
}
```

Line 28.

A parsed URL. `port` is None for the scheme's default port; `path` and `fragment` are
percent-encoded; `query` is decoded.

<a id="fn-parse"></a>

## fn `parse`

```drics
pub fn parse(s: Str) -> Result<Url, Str>
```

Effects: pure. Line 38.

The parts of the absolute URL `s`, or why it is not one.

<a id="fn-format"></a>

## fn `format`

```drics
pub fn format(u: Url) -> Str
```

Effects: pure. Line 45.

The URL as text: the inverse of `parse` for every `Url` that `parse` gave.

<a id="fn-query"></a>

## fn `query`

```drics
pub fn query(s: Str) -> List<Tuple<Str, Str>>
```

Effects: pure. Line 60.

The pairs of a query, decoded as a form is (`+` is a space, `%XX` a byte; text that is not
UTF-8 becomes U+FFFD): from `"a=1&b=x%20y"`, `"?a=1"`, a request target `"/p?a=1"` or a
whole URL. A pair without `=` has the value `""`; empty pairs are skipped.

```drics
expect url.query("a=1&b=x+y") == [("a", "1"), ("b", "x y")]
```

<a id="fn-path"></a>

## fn `path`

```drics
pub fn path(target: Str) -> Str
```

Effects: pure. Line 80.

The path of a request target: `"/items/7?x=1"` gives `"/items/7"`.

```drics
expect url.path("/items/7?x=1") == "/items/7"
```

<a id="fn-encode_query"></a>

## fn `encode_query`

```drics
pub fn encode_query(pairs: List<Tuple<Str, Str>>) -> Str
```

Effects: pure. Line 92.

Pairs as a query, encoded as a form is: `[("q", "a b"), ("n", "1")]` gives `"q=a+b&n=1"`.

<a id="fn-escape"></a>

## fn `escape`

```drics
pub fn escape(s: Str) -> Str
```

Effects: pure. Line 98.

`s` percent-encoded for one path segment: every byte but the unreserved `A-Z a-z 0-9 - . _ ~`
becomes `%XX`, so `/`, `?` and `#` can never end the segment.

<a id="fn-unescape"></a>

## fn `unescape`

```drics
pub fn unescape(s: Str) -> Result<Str, Str>
```

Effects: pure. Line 110.

`s` with each `%XX` decoded: the inverse of `escape`. A `%` without two hex digits after it,
or bytes that are not UTF-8, are an error. `+` stays `+` (use `query` for forms).
