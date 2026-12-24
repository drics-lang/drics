[Index](index.md)

# Module `std.base64`

std.base64: bytes as base64 text (RFC 4648), and back (RFC 0011, 9.4). Pure, and written in
Drics, so it behaves the same on every engine.

```drics
expect base64.encode("hi".bytes()) == "aGk="
expect base64.decode("aGk=") == Ok("hi".bytes())
expect base64.encode_url(Bytes.from_list([251, 255])) == "-_8"
```

`decode` takes the standard alphabet with its `=` padding, and `decode_url` the URL-safe one
with or without it. Both are strict: a character outside the alphabet, a wrong length, or
padding that leaves bits set is an error (RFC 4648, 3.3 and 3.5).

Source: `src/std/base64.drc`

## Contents

- [fn `encode`](#fn-encode): Base64 text with the standard alphabet and `=` padding.
- [fn `encode_url`](#fn-encode_url): Base64 text with the URL-safe alphabet (`-` for `+`, `_` for `/`) and no padding.
- [fn `decode`](#fn-decode): The bytes of base64 text with the standard alphabet and `=` padding.
- [fn `decode_url`](#fn-decode_url): The bytes of base64 text with the URL-safe alphabet; the `=` padding may be left out.

<a id="fn-encode"></a>

## fn `encode`

```drics
pub fn encode(b: Bytes) -> Str
```

Effects: pure. Line 50.

Base64 text with the standard alphabet and `=` padding.

<a id="fn-encode_url"></a>

## fn `encode_url`

```drics
pub fn encode_url(b: Bytes) -> Str
```

Effects: pure. Line 55.

Base64 text with the URL-safe alphabet (`-` for `+`, `_` for `/`) and no padding.

<a id="fn-decode"></a>

## fn `decode`

```drics
pub fn decode(s: Str) -> Result<Bytes, Str>
```

Effects: pure. Line 115.

The bytes of base64 text with the standard alphabet and `=` padding.

<a id="fn-decode_url"></a>

## fn `decode_url`

```drics
pub fn decode_url(s: Str) -> Result<Bytes, Str>
```

Effects: pure. Line 125.

The bytes of base64 text with the URL-safe alphabet; the `=` padding may be left out.

```drics
expect base64.decode_url("-_8") == Ok(Bytes.from_list([251, 255]))
expect base64.decode_url("aGk").is_ok()
```
