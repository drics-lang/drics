# Drics against Swift (0.9.18)

For the 1.0 checklist item "Performance comparable to Go and Swift on the public benchmark set"
(docs/gates/G3.md, item 6, threshold **proposed** for Hardik's approval: Drics native geomean
within 1.5× of each). Go is in `GO.md`; this file covers Swift.

**Result: Drics native is 0.62× Swift (geomean of wall time, best of 10 runs; 0.71× in a second
run under heavier load), so "within 1.5× of Swift" is met.** It also holds without the two
programs where Swift is unusually slow (parser and strings: 0.90×). In the same run native is
0.89× Go and 1.53× Rust (1.35× with map against Rust's `BTreeMap`), so the proposed threshold is
met for both Go and Swift. The Drics VM is 8.5× Swift.

## Results

`results/0.9.18-swift.json`. Fastest wall time of 10 runs, in seconds, start-up included, every
run pinned to CPUs 0 to 7 (`taskset -c 0-7`); Drics native is `drics build FILE.drc -O2 --release`
from `target/release/drics` 0.9.18; Swift is `swiftc -O`, Swift 6.4.4:

| program | Drics VM | Drics native | Swift | Go | Rust | Python | JavaScript | **Native / Swift** | Native / Go | Native / Rust | VM / Swift |
|---|---|---|---|---|---|---|---|---|---|---|---|
| start-up (hello) | 0.003 | 0.002 | 0.005 | 0.002 | 0.002 | 0.025 | 0.044 | 0.31 | 0.73 | 0.88 | 0.66 |
| loop_sum | 0.181 | 0.006 | 0.009 | 0.007 | 0.005 | 0.363 | 0.072 | 0.67 | 0.84 | 1.07 | 20.9 |
| fib | 0.419 | 0.015 | 0.018 | 0.018 | 0.009 | 0.247 | 0.067 | 0.80 | 0.81 | 1.62 | 23.1 |
| sort | 0.246 | 0.099 | 0.134 | 0.148 | 0.034 | 0.502 | 0.443 | 0.73 | 0.67 | 2.89 | 1.83 |
| strings | 0.302 | 0.053 | 0.182 | 0.073 | 0.057 | 0.190 | 0.143 | 0.29 | 0.72 | 0.92 | 1.66 |
| map (Swift `Dictionary`, Go `map`, Rust `HashMap`) | 0.293 | 0.101 | 0.029 | 0.028 | 0.022 | 0.279 | 0.123 | 3.44 | 3.63 | 4.65 | 10.0 |
| map (Rust `BTreeMap`) | | | | | 0.077 | | | | | 1.31 | |
| records | 0.570 | 0.010 | 0.014 | 0.011 | 0.012 | 0.542 | 0.066 | 0.72 | 0.97 | 0.82 | 40.0 |
| closures | 0.255 | 0.018 | 0.039 | 0.029 | 0.009 | 0.303 | 0.102 | 0.47 | 0.63 | 2.07 | 6.55 |
| parser | 0.446 | 0.017 | 0.282 | 0.025 | 0.021 | 0.377 | 0.296 | 0.06 | 0.68 | 0.83 | 1.58 |
| spectral | 0.390 | 0.010 | 0.012 | 0.011 | 0.012 | 0.534 | 0.189 | 0.84 | 0.98 | 0.83 | 31.8 |
| listops | 0.803 | 0.093 | 0.081 | 0.146 | 0.034 | 1.211 | 0.268 | 1.15 | 0.64 | 2.72 | 9.87 |
| **geomean** (10 programs, not hello) | | | | | | | | **0.62** | **0.89** | **1.53** | **8.48** |

The `SUMMARY:` line: `geomean Drics/Python = 0.90, Drics/Rust = 21, Drics/Go = 12, Native/Rust =
1.53, Native/Go = 0.89, Native/Swift = 0.62`. Other geomeans from the same run: native / Rust with
map against `BTreeMap` 1.35; Swift / Go 1.44; Swift / Rust 2.48; native / Python 0.07; native /
JavaScript 0.18.

| Native / Swift geomean | wall, run 1 (saved) | wall, run 2 | CPU time (user + system), run 1 |
|---|---|---|---|
| all ten programs | 0.62 | 0.71 | 0.60 |
| without map (hash table against B-tree) | 0.51 | | |
| without parser and strings | 0.90 | | |

Run 2 (`--no-save`, Drics, Rust, Go and Swift only) had a load average of 16 to 21 and slower
times for every language; its other geomeans were native / Go 0.84 and native / Rust 1.63.

Where Swift is faster: map (3.4×: Swift's hash table against Drics's ordered B-tree, the same gap
as Go and Rust `HashMap`) and listops (1.15×). Where native Drics is faster: parser (16×), strings
(3.4×), closures (2.1×), and by 15 to 35% on sort, records, loop_sum, fib and spectral.

Why parser and strings are slow in Swift: `String` is Unicode-correct by default, so
`split(separator:)` on a `String` walks grapheme clusters, and string interpolation and `joined`
go through Swift's generic, ARC-managed string machinery. A byte-level parser
(`line.utf8.split(separator: UInt8(ascii: " "))` and iterating `UInt8`s, not kept in the suite)
took 0.093 s instead of 0.282 s, still 5× native Drics; the same change to strings' `split` made
no difference (0.210 s), so there the cost is building the 20,000 interpolated strings and joining
them. The suite keeps the plain, idiomatic `String` API, as the Go and Rust versions use theirs.

## Method

- **The Swift programs**, `progs/PROG.swift` (and `hello.swift`), standard library only (no
  Foundation), are ports of the Rust and Go versions: the same algorithm, sizes, 64-bit `Int`
  arithmetic (trapping on overflow, as Drics does; none overflows) and output, checked byte for
  byte by the runner. Each is top-level declarations plus a `func main()` called once, so the
  work runs on locals, not top-level globals. Idiomatic choices: arrays grown with `append` from
  `[]`; `var ys = xs; ys.sort()` (copy-on-write makes the copy; Swift's sort is a timsort-like
  merge sort); `"w\(i % 97)x"`, `joined(separator:)` and `split(separator:omittingEmptySubsequences:
  false)` in strings, with `unicodeScalars.count`, the exact counterpart of Rust's
  `chars().count()` and Go's `utf8.RuneCountInString` (every string is ASCII, so it equals
  `count`); a value `struct Point` in records; `map`, `filter` and `reduce` with trailing closures
  in closures; typed `throws(ParseError)` with an `enum ParseError: Error` carrying
  `"bad digit \(c)"` in parser, iterating the field's `unicodeScalars`; `Double` in spectral;
  `append` and `popLast()` on an `[Int]` with `let snapshot = stack` in listops.
- **Maps**: Swift's `[Int: Int]` (`Dictionary`) is a hash table, as Go's `map` and Rust's
  `HashMap` in map.rs. Swift's standard library has no ordered map, so, as for Go, there is no
  Swift counterpart of `map_btree.rs`; Drics's `Map` is an ordered B-tree, so map is not like for
  like against Swift (the "without map" row above).
- **`blackBox`**: where the Rust version uses `std::hint::black_box` (loop_sum, fib, records,
  spectral), the Swift version passes the same value through `@_optimize(none) func blackBox(_ x:
  Int) -> Int { x }`. Without it `swiftc -O` proved `fib(27)` pure and called it once instead of
  ten times (fib took 0.005 s; checked in the disassembly). `@_optimize(none)` is an underscored
  attribute; `@inline(never)` alone did not stop the hoisting. Go has no such optimization, so its
  version needs none.
- **Build**: `swiftc -O -module-cache-path target/perf-swift/cache -o target/perf/swift-PROG
  progs/PROG.swift`, with `TMPDIR` and `CLANG_MODULE_CACHE_PATH` under `target/perf-swift/`,
  deleted after the runs. Swift 6.4.4 (swiftly, `~/.local/share/swiftly/bin`), dynamically linked
  against the Swift runtime, not stripped. No `-Ounchecked` row: `-O` keeps overflow and bounds
  checks, as Drics `--release` does. Build time is not counted, for any compiled language.
- **Runs**: `taskset -c 0-7 python3 -I bench/perf/run_perf.py --native -O2 --release --pin 0-7
  --best --runs 10 --summary --name 0.9.18-swift` with the swiftly directory on PATH: each program
  10 times per language, every build and run pinned to CPUs 0 to 7, the fastest wall time kept
  (median and CPU times are saved too). Run 2 was the same command with `--no-save --langs
  Drics,Rust,Go,Swift`.
- **Runner changes** (`run_perf.py`): Swift's sources moved from the planned `swift/` folder to
  `progs/`, beside the other languages (`SWIFT_DIR`); `swiftc` runs with `TMPDIR` and
  `CLANG_MODULE_CACHE_PATH` under `target/perf-swift/` (`swift_env`); the docstring says Swift is
  in. Nothing else changed: Swift was already wired in.

## Caveats

- **Start-up of the Swift runtime.** `hello` takes 5 ms in Swift against 2 ms for native Drics, Go
  and Rust: the binary loads `libswiftCore.so` and the other runtime libraries dynamically and runs
  their initializers. That 3 ms is in every Swift time below, which matters for the programs that
  run in 10 to 20 ms (loop_sum, fib, records, spectral): subtracting start-up from every language
  would bring those ratios closer to 1.
- **ARC.** Swift retains and releases class-backed values (array and string buffers, closure
  contexts) with atomic reference counting; native Drics uses reference counting,
  Rust ownership, Go a tracing collector on other threads. Swift's cost shows in strings, parser
  and closures, where many short-lived buffers are made.
- **The programs are short.** Most run in 5 to 40 ms, so one or two milliseconds of noise moves a
  ratio a lot; the geomean moved from 0.62 to 0.71 between the two runs. The verdict (well within
  1.5×) held in both, and also without the two programs where Swift is weakest (0.90×).
- **A shared machine with two kinds of core** (CPUs 0 to 3 are the fast cores' hyper-threads, 4 to
  7 efficient cores), load average 9 to 17 during run 1 and up to 21 in run 2, from other work.
  The fastest of 10 favours the fast cores for every language alike.
- **Safety checks are comparable**: Swift `-O` traps on integer overflow and checks bounds, like
  native Drics with `--release`; Go wraps silently. This is a closer match than against Go.
- **The threshold is a proposal** (G3.md); Hardik decides whether 1.5× is the bar and whether this
  closes item 6.
