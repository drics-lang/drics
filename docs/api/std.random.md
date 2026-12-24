[Index](index.md)

# Module `std.random`

std.random: random numbers (RFC 0011, 9.5; release 0.9.14). Every function but the `Rng`
ones uses the `Random` effect, so a function that draws says so in its signature, and a
pure function, a contract or `--props` never sees a draw.

```drics
let die = random.int(1, 7)                 // 1 to 6
expect die >= 1 and die <= 6
let x = random.float()                     // 0.0 <= x < 1.0
expect x >= 0.0 and x < 1.0
expect random.shuffle([1, 2, 3]).len() == 3
expect random.uuid().len() == 36           // "1b4e28ba-2fa1-41d2-883f-0016d3cca427"
let g = random.seeded(42)                  // pure: the same numbers on every run
let (n, g2) = random.next_int(g, 0, 100)
expect random.next_int(random.seeded(42), 0, 100).0 == n
```

Every draw is one journal event (`random.int`, ...), so `drics replay` gives the same numbers
again. Without a seed, every draw comes from the operating system's CSPRNG (through the
vendored `ring` crate; since 0.9.16). `--seed N` on `run` and `test` makes the draws the same
on every run, from ChaCha20 (RFC 8439) keyed by the seed, and `drics test` seeds them with 1
unless told otherwise: seeded numbers are not for secrets. `token` is for secrets, so it is
never seeded: it comes from the operating system even under `--seed`, and a trace keeps it
only as its SHA-256 (a replay that needs it stops with R700). Only `drics test` draws tokens
from its seed, so tests repeat. `drics build` does not compile this module (E651).

Source: `src/std/random.drc`

## Contents

- [type `Rng`](#type-rng): A seeded generator, as a value: each draw gives the next generator back. It is opaque: only `seeded` makes one, and it cannot be compared or encoded; it prints as `<random.Rng>`.
- [fn `int`](#fn-int): A uniform Int with lo <= n < hi, with no modulo bias.
- [fn `float`](#fn-float): A uniform Float with 0.0 <= x < 1.0 (53 random bits).
- [fn `bytes`](#fn-bytes): `n` random bytes (at most 16 MiB).
- [fn `shuffle`](#fn-shuffle): The items of `xs` in a uniformly random order.
- [fn `pick`](#fn-pick): One item of `xs`, each as likely as the others; `None` for an empty list (and no draw).
- [fn `uuid`](#fn-uuid): A random UUID, version 4 (RFC 9562), in lower case: "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".
- [fn `token`](#fn-token): `n_bytes` random bytes from the operating system as URL-safe base64 without padding (RFC 4648, 5): 16 bytes give 22 characters. For secrets: never seeded (see the top of this module).
- [fn `seeded`](#fn-seeded): A generator that gives the same numbers for the same seed, on every run, engine and machine. `seeded(n)` gives the numbers that `--seed n` gives `random.int` and `random.float`.
- [fn `next_int`](#fn-next_int): A uniform Int with lo <= n < hi, and the generator to draw the next number from.
- [fn `next_float`](#fn-next_float): A uniform Float with 0.0 <= x < 1.0, and the generator to draw the next number from.

<a id="type-rng"></a>

## type `Rng`

```drics
pub type Rng {

}
```

Line 48.

A seeded generator, as a value: each draw gives the next generator back. It is opaque: only
`seeded` makes one, and it cannot be compared or encoded; it prints as `<random.Rng>`.

<a id="fn-int"></a>

## fn `int`

```drics
pub fn int(lo: Int, hi: Int) -> Int uses Random
    requires lo < hi
```

Effects: Random. Contracts: 1 `requires`, 0 `ensures`. Line 51.

A uniform Int with lo <= n < hi, with no modulo bias.

<a id="fn-float"></a>

## fn `float`

```drics
pub fn float() -> Float uses Random
```

Effects: Random. Line 58.

A uniform Float with 0.0 <= x < 1.0 (53 random bits).

<a id="fn-bytes"></a>

## fn `bytes`

```drics
pub fn bytes(n: Int) -> Bytes uses Random
    requires n >= 0
```

Effects: Random. Contracts: 1 `requires`, 0 `ensures`. Line 63.

`n` random bytes (at most 16 MiB).

<a id="fn-shuffle"></a>

## fn `shuffle`

```drics
pub fn shuffle<T>(xs: List<T>) -> List<T> uses Random
```

Effects: Random. Line 70.

The items of `xs` in a uniformly random order.

<a id="fn-pick"></a>

## fn `pick`

```drics
pub fn pick<T>(xs: List<T>) -> Option<T> uses Random
```

Effects: Random. Line 76.

One item of `xs`, each as likely as the others; `None` for an empty list (and no draw).

<a id="fn-uuid"></a>

## fn `uuid`

```drics
pub fn uuid() -> Str uses Random
```

Effects: Random. Line 84.

A random UUID, version 4 (RFC 9562), in lower case: "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".

<a id="fn-token"></a>

## fn `token`

```drics
pub fn token(n_bytes: Int) -> Str uses Random
    requires n_bytes >= 0
```

Effects: Random. Contracts: 1 `requires`, 0 `ensures`. Line 90.

`n_bytes` random bytes from the operating system as URL-safe base64 without padding (RFC
4648, 5): 16 bytes give 22 characters. For secrets: never seeded (see the top of this module).

<a id="fn-seeded"></a>

## fn `seeded`

```drics
pub fn seeded(seed: Int) -> Rng
```

Effects: pure. Line 98.

A generator that gives the same numbers for the same seed, on every run, engine and machine.
`seeded(n)` gives the numbers that `--seed n` gives `random.int` and `random.float`.

<a id="fn-next_int"></a>

## fn `next_int`

```drics
pub fn next_int(g: Rng, lo: Int, hi: Int) -> Tuple<Int, Rng>
    requires lo < hi
```

Effects: pure. Contracts: 1 `requires`, 0 `ensures`. Line 103.

A uniform Int with lo <= n < hi, and the generator to draw the next number from.

<a id="fn-next_float"></a>

## fn `next_float`

```drics
pub fn next_float(g: Rng) -> Tuple<Float, Rng>
```

Effects: pure. Line 115.

A uniform Float with 0.0 <= x < 1.0, and the generator to draw the next number from.

```drics
let (x, _) = random.next_float(random.seeded(1))
expect x >= 0.0 and x < 1.0
```
