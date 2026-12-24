# Drics against Go (0.9.18)

For the 1.0 checklist item "Performance comparable to Go and Swift on the public benchmark set"
(docs/gates/G3.md, item 6, threshold **proposed** for Hardik's approval: Drics native geomean
within 1.5× of each). This file covers Go; Swift is not installed yet (`swift/README.md`).

**Result: Drics native is 0.99× Go (geomean of wall time, best of 10 runs; 0.92× in a second
full run), so "within 1.5× of Go" is met**, with a wide margin. For reference, native is 1.74×
Rust (1.54× with map against Rust's `BTreeMap`; 1.62× and 1.42× in the second run). The Drics VM
is 14.5× Go.

## Results

`results/0.9.18-go.json`. Fastest wall time of 10 runs, in seconds, start-up included, every run
pinned to CPUs 0 to 7 (`taskset -c 0-7`); Drics native is `drics build FILE.drc -O2 --release`
from `target/release/drics` 0.9.18:

| program | Drics VM | Drics native | Go | Rust | Python | JavaScript | **Native / Go** | Native / Rust | VM / Go |
|---|---|---|---|---|---|---|---|---|---|
| start-up (hello) | 0.003 | 0.002 | 0.003 | 0.002 | 0.032 | 0.052 | 0.67 | 1.07 | 1.12 |
| loop_sum | 0.206 | 0.007 | 0.005 | 0.006 | 0.432 | 0.064 | 1.35 | 1.25 | 38.5 |
| fib | 0.430 | 0.015 | 0.019 | 0.010 | 0.275 | 0.077 | 0.81 | 1.53 | 23.0 |
| sort | 0.284 | 0.119 | 0.123 | 0.039 | 0.579 | 0.513 | 0.97 | 3.08 | 2.31 |
| strings | 0.284 | 0.061 | 0.107 | 0.077 | 0.234 | 0.199 | 0.57 | 0.80 | 2.64 |
| map (Go `map`, Rust `HashMap`) | 0.356 | 0.135 | 0.044 | 0.031 | 0.424 | 0.170 | 3.07 | 4.33 | 8.09 |
| map (Rust `BTreeMap`) | | | | 0.103 | | | | 1.31 | |
| records | 0.724 | 0.012 | 0.015 | 0.013 | 0.743 | 0.090 | 0.84 | 0.94 | 49.0 |
| closures | 0.297 | 0.018 | 0.031 | 0.010 | 0.365 | 0.116 | 0.58 | 1.86 | 9.44 |
| parser | 0.531 | 0.019 | 0.012 | 0.008 | 0.345 | 0.138 | 1.58 | 2.46 | 44.7 |
| spectral | 0.264 | 0.006 | 0.006 | 0.003 | 0.239 | 0.067 | 1.03 | 1.86 | 46.4 |
| listops | 0.494 | 0.030 | 0.051 | 0.019 | 0.498 | 0.131 | 0.59 | 1.56 | 9.74 |
| **geomean** (10 programs, not hello) | | | | | | | **0.99** | **1.74** | **14.5** |

Other geomeans from the same run: native / Rust with map against `BTreeMap` 1.54; native / Python
0.06; native / JavaScript 0.19; VM / Python 0.93; VM / Rust 26. The `SUMMARY:` line:
`geomean Drics/Python = 0.93, Drics/Rust = 26, Drics/Go = 14, Native/Rust = 1.74, Native/Go = 0.99`.

| Native / Go geomean | wall, run 1 (saved) | wall, run 2 | CPU time (user + system), run 1 |
|---|---|---|---|
| all ten programs | 0.99 | 0.92 | 0.88 |
| without map (hash table against B-tree) | 0.87 | | 0.77 |

Where Go is faster: map (3.1×: Go's hash table against Drics's ordered B-tree, the same gap as
Rust `HashMap`), parser (1.6×) and loop_sum (1.35×, a 2 ms difference that was 0.67× in run 2).
Where native Drics is faster: strings, closures and listops (0.57 to 0.59×; Go's allocation and
garbage collector on many short-lived slices and strings), fib and records.

## Method

- **The Go programs**, `progs/PROG.go` (and `hello.go`), standard library only, `gofmt`-clean, are
  ports of the Rust and Python versions: the same algorithm, sizes, integer arithmetic (`int64`)
  and output, checked byte for byte by the runner (it stops if any language's output differs).
  Idiomatic choices: slices grown with `append` from empty (as Rust's `Vec::new()` and `push`),
  `slices.Clone` and `slices.Sort` (pdqsort; Rust's `sort` is a stable merge sort, Drics's a stable
  merge sort), `fmt.Sprintf` where Rust has `format!`, `strings.Join` and `strings.Split`,
  `utf8.RuneCountInString` for Rust's `chars().count()`, `strings.SplitSeq` (lazy, like Rust's
  `split`) and `(int64, error)` with `errors.New`/`fmt.Errorf` in parser, a value `struct` in
  records, and in closures small generic `mapSlice`, `filter` and `fold` helpers taking function
  literals (Go's standard library has no `Map`/`Filter` on slices; `mapSlice` reserves its length,
  as Rust's `collect` does from an exact-size iterator).
- **Maps**: Go's `map[int64]int64` is a hash table, as Rust's `HashMap` in map.rs. Go's standard
  library has no ordered map, so there is no Go counterpart of `map_btree.rs`; Drics's `Map` is an
  ordered B-tree, so map is not like for like against Go (the "without map" row above).
- **Build**: `go build -o target/perf/go-PROG progs/PROG.go` with Go 1.27.5's defaults (not
  stripped, as Rust's `rustc -O` binaries are not), `GOPROXY=off`, `GOTOOLCHAIN=local`, and
  `GOCACHE`, `GOPATH` and Go's config/telemetry directory under `target/perf-go/`, deleted after the
  run. Build time is not counted, for any compiled language.
- **Runs**: `taskset -c 0-7 python3 -I bench/perf/run_perf.py --native -O2 --release --pin 0-7
  --best --runs 10 --summary --name 0.9.18-go`: each program 10 times per language, every run
  pinned to CPUs 0 to 7, the fastest wall time kept (median and CPU times are saved too). Run 2 was
  the same command with `--no-save`.
- **Runner changes** (`run_perf.py`): Go as a language (on by default when `go` is on PATH or `$GO`
  names it), `--pin CPUS`, `--best`, `--name NAME`, `--native ... --release`, the Go (and, when
  present, Swift) version in the results, `Drics/Go`, `Native/Rust` and `Native/Go` appended to the
  `SUMMARY:` line (its first two fields are unchanged, for `bench/stage_check.py`), and Swift
  wired in but off until `swiftc` and `swift/*.swift` exist.

## Caveats

- **The programs are short.** Native Drics, Go and Rust run most of them in 5 to 30 ms, with 2 to 3
  ms of start-up included, so one or two milliseconds of noise moves a ratio a lot: Go's loop_sum
  was 0.005 s in one run and 0.011 s in the other. The geomean moved from 0.99 to 0.92 between the
  two full runs; the verdict (well within 1.5×) held in both. Longer inputs would give tighter
  numbers but would change the public set.
- **A shared machine with two kinds of core.** The load average was 12 to 14 from other work. CPUs
  0 to 3 are the two fast cores' hyper-threads (5.0 GHz), 4 to 7 four efficient cores (3.7 GHz);
  a run lands on either, and the fastest of 10 favours the fast cores for every language alike.
- **Go's garbage collector runs on other threads** (GOMAXPROCS is 8, from the CPU mask), so for
  sort, strings, closures and listops Go's CPU time is above its wall time; by CPU time native Drics
  is 0.88× Go. Drics native and Rust use reference counting or ownership and one thread.
- **Safety checks differ**: Drics native checks integer overflow on every operation (`--release`
  keeps those; it drops `ensures` and non-`pub` `requires`), Go wraps silently, both check bounds.
- **The threshold is a proposal** (G3.md), and the checklist item needs Swift as well, so item 6
  stays open until Swift is installed and `swift/` is filled in.
