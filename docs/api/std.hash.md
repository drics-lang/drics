[Index](index.md)

# Module `std.hash`

std.hash: cryptographic hashes (RFC 0011, 9.5; release 0.9.16). Pure. Every hash is the
vendored `ring` crate's, so none is written in the toolchain.

```drics
import std.hex

expect hex.encode(hash.sha256("abc".bytes()))
    == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
```

To compare a hash with one you were given, use `crypto.equal`, which takes constant time.
There is no MD5: no audited source of it is vendored, and none is written here.
`drics build` does not link ring yet, so native code refuses this module (E651).

Source: `src/std/hash.drc`

## Contents

- [fn `sha256`](#fn-sha256): SHA-256 (FIPS 180-4): 32 bytes.
- [fn `sha512`](#fn-sha512): SHA-512 (FIPS 180-4): 64 bytes.
- [fn `legacy_sha1`](#fn-legacy_sha1): SHA-1 (FIPS 180-4): 20 bytes, for git and old protocols. Collisions can be made, so it is not for security.

<a id="fn-sha256"></a>

## fn `sha256`

```drics
pub fn sha256(data: Bytes) -> Bytes
```

Effects: pure. Line 22.

SHA-256 (FIPS 180-4): 32 bytes.

<a id="fn-sha512"></a>

## fn `sha512`

```drics
pub fn sha512(data: Bytes) -> Bytes
```

Effects: pure. Line 31.

SHA-512 (FIPS 180-4): 64 bytes.

```drics
expect hash.sha512("".bytes()).len() == 64
```

<a id="fn-legacy_sha1"></a>

## fn `legacy_sha1`

```drics
pub fn legacy_sha1(data: Bytes) -> Bytes
```

Effects: pure. Line 37.

SHA-1 (FIPS 180-4): 20 bytes, for git and old protocols. Collisions can be made, so it is
not for security.
