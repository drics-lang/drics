# Swift versions of the speed suite (done, 0.9.18)

The Swift versions are written and timed. They live in `../progs/PROG.swift`, beside the Rust, Go,
Python and JavaScript versions, not in this folder (which only keeps this note). The results and
method are in `../SWIFT.md`, saved as `../results/0.9.18-swift.json`: Drics native is **0.62×
Swift** (geomean of wall time, best of 10), so the proposed G3 threshold "within 1.5× of Swift"
is met.

`run_perf.py` includes Swift whenever `swiftc` is on PATH (or `$SWIFTC` names it) and
`progs/PROG.swift` exists for `hello` and every program asked for. On the benchmark machine Swift
6.4.4 is installed with swiftly:

```sh
export PATH=$HOME/.local/share/swiftly/bin:$PATH
taskset -c 0-7 python3 -I bench/perf/run_perf.py --native -O2 --release --pin 0-7 --best \
    --runs 10 --summary --name VERSION-swift
rm -rf target/perf-swift   # swiftc's module cache and temporary files
```

Each program is built with `swiftc -O -module-cache-path target/perf-swift/cache -o
target/perf/swift-PROG progs/PROG.swift` (build time not counted). The `SUMMARY:` line ends with
`Native/Swift = X.XX`.

Notes for anyone changing the Swift versions: keep the output byte-identical to the others (the
runner checks); keep `Int` arithmetic without `&+`; keep the `blackBox` wherever the Rust version
has `std::hint::black_box` (without it `swiftc -O` hoists `fib(27)` out of its loop); `map` uses
`Dictionary`, a hash table, and Swift has no ordered map, so there is no counterpart of
`map_btree.rs`.
