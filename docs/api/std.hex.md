[Index](index.md)

# Module `std.hex`

std.hex: bytes as hexadecimal text, and back (RFC 0011, 9.4). Pure, and written in Drics,
so it behaves the same on every engine.

```drics
expect hex.encode("hi".bytes()) == "6869"
expect hex.decode("6869") == Ok("hi".bytes())
```

Source: `src/std/hex.drc`

## Contents

- [fn `encode`](#fn-encode): Two lowercase hex digits for each byte.
- [fn `decode`](#fn-decode): The bytes that pairs of hex digits spell, in either case.

<a id="fn-encode"></a>

## fn `encode`

```drics
pub fn encode(b: Bytes) -> Str
```

Effects: pure. Line 14.

Two lowercase hex digits for each byte.

```drics
expect hex.encode(Bytes.from_list([0, 255])) == "00ff"
```

<a id="fn-decode"></a>

## fn `decode`

```drics
pub fn decode(s: Str) -> Result<Bytes, Str>
```

Effects: pure. Line 35.

The bytes that pairs of hex digits spell, in either case.

```drics
expect hex.decode("FF") == Ok(Bytes.from_list([255]))
expect hex.decode("abc").is_err()
```
