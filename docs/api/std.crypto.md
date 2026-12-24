[Index](index.md)

# Module `std.crypto`

std.crypto: MACs, constant-time comparison and password hashes (RFC 0011, 9.5; release
0.9.16). Every function is a thin call into a vendored, audited crate (`ring`, `argon2`):
nothing here is written in the toolchain, and there are no raw ciphers to misuse.

```drics
let key = "k".bytes()
let tag = crypto.hmac_sha256(key, "body".bytes())
expect crypto.equal(tag, crypto.hmac_sha256(key, "body".bytes())) // constant time: never `==` for secrets
let stored = crypto.password_hash("pw")                            // uses Random, for its salt
expect crypto.password_verify("pw", stored)
expect not crypto.password_verify("other", stored)
```

`password_hash` is Argon2id with OWASP's parameters (19 MiB, 2 passes, 1 lane), a 16-byte
salt from the operating system and a 32-byte tag, as a PHC string:
"$argon2id$v=19$m=19456,t=2,p=1$<salt>$<tag>". The salt is a secret's: it never comes from
`--seed`, and a trace keeps the hash only as its SHA-256 and never the password (a replay
that needs it stops with R700). Only `drics test` draws it from its seed, so tests repeat.
For random secrets, use `random.token`. `drics build` refuses this module (E651).

Source: `src/std/crypto.drc`

## Contents

- [fn `hmac_sha256`](#fn-hmac_sha256): HMAC-SHA256 (RFC 2104): a 32-byte tag of `message` under `key`.
- [fn `equal`](#fn-equal): True when `a` and `b` are the same bytes, in a time that does not depend on where they differ: compare MACs, tokens and hashes with this, not `==`.
- [fn `password_hash`](#fn-password_hash): An Argon2id hash of `password`, with a fresh salt, to store.
- [fn `password_verify`](#fn-password_verify): True when `hash` is the Argon2id PHC string of `password` (in constant time). Any other string is false, and so is one that asks for more than 256 MiB, 16 passes or 16 lanes.

<a id="fn-hmac_sha256"></a>

## fn `hmac_sha256`

```drics
pub fn hmac_sha256(key: Bytes, message: Bytes) -> Bytes
```

Effects: pure. Line 30.

HMAC-SHA256 (RFC 2104): a 32-byte tag of `message` under `key`.

<a id="fn-equal"></a>

## fn `equal`

```drics
pub fn equal(a: Bytes, b: Bytes) -> Bool
```

Effects: pure. Line 41.

True when `a` and `b` are the same bytes, in a time that does not depend on where they
differ: compare MACs, tokens and hashes with this, not `==`.

```drics
expect crypto.equal("a".bytes(), "a".bytes())
expect not crypto.equal("a".bytes(), "b".bytes())
```

<a id="fn-password_hash"></a>

## fn `password_hash`

```drics
pub fn password_hash(password: Str) -> Str uses Random
```

Effects: Random. Line 46.

An Argon2id hash of `password`, with a fresh salt, to store.

<a id="fn-password_verify"></a>

## fn `password_verify`

```drics
pub fn password_verify(password: Str, hash: Str) -> Bool
```

Effects: pure. Line 52.

True when `hash` is the Argon2id PHC string of `password` (in constant time). Any other
string is false, and so is one that asks for more than 256 MiB, 16 passes or 16 lanes.
