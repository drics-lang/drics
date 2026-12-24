# Swift versions of the speed suite (not written yet)

Swift is not installed on the benchmark machine yet (`which swiftc` finds nothing), so this folder
only holds the plan. `run_perf.py` is already wired for it: once `swiftc` is on PATH (or `$SWIFTC`
names it) and this folder has a `.swift` file for `hello` and for every program asked for, Swift
joins the run like Go does, with no other change.

## What to add

One file per program, here in `bench/perf/swift/`, each a complete program with top-level code or a
`main()` call (built one file at a time, so no `@main` type is needed):

    hello.swift loop_sum.swift fib.swift sort.swift strings.swift map.swift
    records.swift closures.swift parser.swift spectral.swift listops.swift

Port each from `../progs/PROG.rs` and `../progs/PROG.go`: the same algorithm, sizes and
arithmetic, and **byte-identical output** (`run_perf.py` compares every language's output, with
runs of spaces and newlines folded, and stops if they differ). Notes per program:

- Integers are `Int` (64-bit). Swift traps on overflow, as Drics does; none of the programs
  overflows. Do not use `&+` and friends.
- `sort`: `var ys = xs; ys.sort()` (copy-on-write makes `ys` a real copy at the sort).
- `strings`: `"w\(i % 97)x"`, `joined(separator: ",")`, `split(separator: ",",
  omittingEmptySubsequences: false)`, and `.count` (characters, as Rust's `chars().count()`;
  every string here is ASCII, so characters, scalars and bytes agree).
- `map`: `[Int: Int]` is a hash table, like Rust's `HashMap` (map.rs) and Go's `map`. Swift's
  standard library has no ordered map, so, as for Go, there is no counterpart of `map_btree.rs`;
  say so in the results (Drics's `Map` is an ordered B-tree).
- `records`: a `struct Point { var x: Int; var y: Int }`, passed by value.
- `closures`: `xs.map { $0 * k + 1 }.filter { $0 % 3 != 0 }.reduce(0) { ($0 + $1) % 1_000_000_007 }`.
- `parser`: `parseField` returns `Result<Int, ParseError>` or throws; the error carries
  `"bad digit \(c)"`, as Rust's `format!` does. Split the line with `split(separator: " ",
  omittingEmptySubsequences: false)`; iterate the field's characters (or `utf8` bytes).
- `spectral`: `Double`; print `Int(vbv / vv * 1000000000.0)`.
- `listops`: an `[Int]` used as a stack (`append`, `popLast()`), `let snapshot = stack`.
- Print with `print(a, b, c)` (one space between, a newline after), as the other versions do.

## How it is built and run

`run_perf.py` builds each file with `swiftc -O -module-cache-path target/perf-swift/cache -o
target/perf/swift-PROG swift/PROG.swift` (build time not counted, as for Rust and Go) and times it
like the others; the Swift version goes in the results' `versions`. Delete `target/perf-swift/`
when done. The comparison for the 1.0 checklist ("performance comparable to Go and Swift",
docs/gates/G3.md, threshold proposed as a native geomean within 1.5× of each):

```sh
taskset -c 0-7 python3 -I bench/perf/run_perf.py --native -O2 --release --pin 0-7 --best \
    --runs 10 --summary --name VERSION-swift
```

The `SUMMARY:` line then ends with `Native/Swift = X.XX`. Write the results up beside `../GO.md`
(a `SWIFT.md`, the same method and caveats).
