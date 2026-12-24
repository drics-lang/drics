# Speed suite results

Ten CPU-bound programs, each written with the same algorithm in Drics, Python, Rust and JavaScript
(`progs/`), timed by `run_perf.py`. Results by version are in `results/<version>.json`. The research
behind the changes is in [RESEARCH.md](RESEARCH.md).

| Program | What it does |
|---|---|
| `loop_sum` | a `while` loop of 3 million steps with `%`, `*` and `+=` |
| `fib` | recursive `fib(27)`, ten times |
| `sort` | 200k pseudo-random Ints built with `push`, sorted with the built-in sort, four times |
| `strings` | build 20k short strings with `+` and `to_str`, `join`, `split`, `len`, twenty times |
| `map` | 200k inserts of pseudo-random keys into a `Map<Int, Int>`, then 200k lookups |
| `records` | 1.5 million calls that take and return a two-field record |
| `closures` | `map`, `filter` and `fold` with function literals over 200k Ints, five times |
| `parser` | a `Result`-returning digit parser with `?`, over 1000 lines, 100 times |
| `spectral` | the spectral-norm numeric kernel, n = 150, on `List<Float>` |
| `listops` | 2 million `push`/`pop`, then a copy of a 1.3-million-item list changed while the original is read (value semantics) |

Machine: a 13th-gen Intel Core i7-1355U laptop (2 fast and 8 efficient cores), Linux 7.0, Python
3.14.7, rustc 1.97.1 (`-O`), Node 26.7.0. The machine was shared with other work, so every number
below says how it was taken.

## 0.9.7: `drics build`, maps, closures and generic functions (RFC 0010, stage 3)

0.9.7 builds the 0.9.7 row of [RFC 0010](../../rfcs/0010-native-backend.md): `Map<K, V>` (a
B-tree of order 16, in key order like the VM's), `Heap<T>`, `BigInt` (the interpreter's own,
through `drics_rt`), function literals that capture variables and named functions as values (a
counted `Q` struct: the code, a free function and an effect mask; R012 is checked against the
running code's mask), effect variables, the list methods that take a function, `.sort()` and
`.sort_by()` (stable merge sorts), generic functions (one C function for each set of type
arguments, never boxed), contracts by profile (a debug build checks every `requires` and
`ensures`; `drics build --release` checks only the `requires` of `pub` functions), and
Perceus-style reuse (a record or enum built when a dead value of its type has a count of one
takes that value's memory). **All ten programs are now in the subset.**

Median wall time of 5 runs, in seconds, start-up included (load average 7 to 11 from other work
on the machine), with `results/0.9.7-native.json`:

| program | Drics VM | Native (`drics build`, `-O2`) | Python | Rust | JavaScript | **Native / Rust** | VM / Native |
|---|---|---|---|---|---|---|---|
| loop_sum | 0.164 | 0.008 | 0.297 | 0.009 | 0.054 | 0.95 | 20.2 |
| fib | 0.392 | 0.014 | 0.222 | 0.011 | 0.072 | 1.30 | 27.6 |
| sort | 0.228 | 0.083 | 0.438 | 0.033 | 0.346 | 2.53 | 2.7 |
| strings | 0.212 | 0.041 | 0.152 | 0.049 | 0.119 | 0.82 | 5.2 |
| map (Rust `HashMap`) | 0.227 | 0.074 | 0.213 | 0.022 | 0.104 | 3.31 | 3.1 |
| map (Rust `BTreeMap`) | | | | 0.070 | | 1.06 | |
| records | 0.457 | 0.013 | 0.432 | 0.010 | 0.057 | 1.25 | 35.1 |
| closures | 0.195 | 0.025 | 0.287 | 0.010 | 0.098 | 2.45 | 7.8 |
| parser | 0.413 | 0.022 | 0.238 | 0.009 | 0.111 | 2.54 | 18.7 |
| spectral | 0.176 | 0.006 | 0.176 | 0.005 | 0.045 | 1.34 | 29.0 |
| listops | 0.349 | 0.023 | 0.398 | 0.022 | 0.118 | 1.01 | 15.4 |
| **geomean** (map against `HashMap`) | | | | | | **1.57** | **11.9** |
| **geomean** (map against `BTreeMap`) | | | | | | **1.40** | |

- **G2, all ten programs native and within 3 times Rust (geomean), is met**: 1.57 with map
  against Rust's `HashMap`, 1.40 like for like against `BTreeMap` (`progs/map_btree.rs`, the
  same program with an ordered map, as Drics's `Map` is ordered). Every native output is
  byte-identical to the VM's (`run_perf.py` stops otherwise). The slowest, map against `HashMap`
  (3.31), is a B-tree against a hash table; against a B-tree it is 1.06.
- Native against JavaScript (Node): 0.23 geomean; against Python: 0.08.
- **Fuzzing**: `SubsetGen` (tests/vm_fuzz.rs) now also makes programs with `Map<Str, Int>`
  (index, assignment, `.insert()`, `.remove()`, `.get()`, `.contains()`, `.keys()`, `for`),
  `Heap<Int>`, `BigInt` arithmetic and comparison, function literals that capture one or more
  variables, named functions as values (one and two parameters), `.map()`, `.filter()`,
  `.fold()`, `.any()`, `.all()`, `.find()`, `.count()`, `.sort()`, `.sort_by()` (with ties),
  Option and Result `.map()`, generic functions with one and two type parameters used at many
  types, contracts that the caller breaks (R001) and that the function breaks (R002), and an
  effect variable called with a literal that prints. `DRICS_FUZZ_NATIVE=1 cargo test --release
  --test vm_fuzz native` built 10,000 random programs (seeds 0 to 9,999; 9,681 checked) at `-O0`
  and `-O2`, ran them with the leak check on, and compared stdout, stderr and the exit code with
  the VM's: **no mismatch, no refusal, no leak**, in 1,402 s on 12 busy cores. 2,747 stopped with
  a run-time error (R003 928, R004 776, R005 435, R013 218, R002 164, R001 133, R010 86, R009 7).
- **Sanitizers**: with `DRICS_FUZZ_SANITIZE=1`, 2,000 more seeds (20,000 to 21,999; 1,937
  checked) also built with `-fsanitize=address,undefined` (LeakSanitizer on): **clean**, no
  mismatch, in 530 s. The ten bench programs are clean under the same flags, with the same
  output as the VM.
- **Planted bugs**, each removed after: a map lookup that misses in nodes of two keys (2 of 300
  programs differ), every Int capture of a closure read from the first slot (2 of 300), the
  arguments of a named function used as a value passed in reverse (2 of 300), one instance for
  all type arguments of a generic function (22 of 300), `.sort()` in descending order (6 of 300),
  `.sort_by()` unstable on ties (54 of 300), and `requires` never checked (5 of 300).
- **`.sum()` of an empty `List<Float>`** is now `0.0` on the VM, the tree-walker and native
  code (it was the Int `0` on both interpreters): the checker records which `.sum()` calls are
  on a `List<Float>` and the engines use it. A `List<Float>` sum starts at `-0.0`, as Rust's
  does, so `[-0.0].sum()` is `-0.0`.

## 0.9.6: `drics build`, the memory model (RFC 0010, stage 2)

0.9.6 builds the 0.9.6 row of [RFC 0010](../../rfcs/0010-native-backend.md): `Str`, typed
`List<T>`, records and tuples (flat C structs up to four words, boxed and counted above that or
when a type holds itself), enums, `Option`, `Result`, `match` and `?`. Values are reference
counted as the VM's registers own them: a copy counts one more reference, a last use moves
(liveness over the lowered code), parameters are borrowed, and a change in place first copies a
shared value (copy-on-write), so value semantics hold exactly. Text work that must match the
interpreter (float formatting, `.upper()`, `.words()`, `.replace()`, the run-time error messages)
is the interpreter's own Rust code, `src/text.rs` and `src/rt.rs`, built by `build.rs` into the
static library `libdrics_rt.a` with `std` only, and linked into every binary. Six programs of the
suite are now in the subset (sort, map and closures still need `.sort()`, `Map` and function
values); `run_perf.py --native` builds them, and hello, into `target/perf/native-PROG`.

Median wall time of 5 runs, in seconds, start-up included (load average about 6 from other work
on the machine), with `results/0.9.6-native.json`:

| program | Drics VM | Native (`drics build`, `-O2`) | Python | Rust | **Native / Rust** | VM / Native |
|---|---|---|---|---|---|---|
| loop_sum | 0.106 | 0.005 | 0.197 | 0.006 | 0.99 | 19.5 |
| fib | 0.281 | 0.012 | 0.169 | 0.007 | 1.81 | 22.8 |
| strings | 0.141 | 0.029 | 0.097 | 0.032 | **0.91** | 4.8 |
| records | 0.332 | 0.007 | 0.317 | 0.009 | **0.82** | 45.9 |
| parser | 0.262 | 0.012 | 0.174 | 0.006 | **1.87** | 22.2 |
| spectral | 0.139 | 0.005 | 0.135 | 0.003 | 1.43 | 29.6 |
| listops | 0.269 | 0.016 | 0.261 | 0.015 | **1.05** | 16.6 |
| **geomean** | | | | | **1.21** | **19.5** |

- **The target of the stage, records, listops, strings and parser within 3 times Rust, is met**:
  0.82, 1.05, 0.91 and 1.87. On a busier machine (load average 20), the minimum of 40
  interleaved runs gave 0.92, 1.26, 0.81 and 2.51.
- What it took for parser, from 9.8 times Rust at the first build: `.split()`, `.chars()` and
  `.code()` in C instead of calls into `drics_rt` (byte-exact on UTF-8); a list's first items
  in the same allocation as its header; a `for` over a string, `.chars()` or `.split()` that
  walks the string with no list; a free list for strings of up to 23 bytes; and Str literals used
  in place, with no variable to set and drop, where they are only compared or read.
- Binaries: 17 KB for records (no `drics_rt` code is used, and `--gc-sections` drops it all),
  445 KB for parser (Rust's `std` comes with `drics_rt`; `-Wl,-S` leaves its debug information
  out). A build takes 0.08 s (records) to 0.2 s (parser) at `-O2`.
- **Fuzzing**: `SubsetGen` (tests/vm_fuzz.rs) now makes programs with strings, lists of Int
  and Str, a flat record, a boxed one, an enum with a payload, tuples, Option, Result, `match` on
  each, `if let`, `?`, pushes, item and field assignments, `pop`, `insert`, `remove`, `for` over
  lists and strings, and copies that are changed and then shown with the original.
  `DRICS_FUZZ_NATIVE=1 cargo test --release --test vm_fuzz native` built 10,000 random programs
  (seeds 0 to 9,999; 9,737 checked) at `-O0` and at `-O2`, ran them with the leak check on, and
  compared stdout, stderr and the exit code with the VM's: **no mismatch, no refusal, no leak**, in
  1,376 s on 12 busy cores. 2,791 stopped with a run-time error (R003 1,203, R004 877, R005 611,
  R010 89, R009 11).
- **Sanitizers**: with `DRICS_FUZZ_SANITIZE=1`, 2,000 more seeds (20,000 to 21,999; 1,959
  checked) were also built with gcc 15.2's `-fsanitize=address,undefined` (LeakSanitizer on), and
  the 1,347 that end normally ran under them: **clean**, no mismatch. (A run that stops on an
  error exits at once, with no cleanup, so LeakSanitizer is not asked about those; the small
  string free list is off under AddressSanitizer, so it sees every string.) The bench programs
  are clean under the same flags.
- Planted bugs: copy-on-write that never copies made 5 of 400 programs differ (at `-O0` and at
  `-O2`), one of them among the 48 seeds that `cargo test` runs; strings that are never freed
  made the leak check fail (exit 3) in 2 of those 48.
- A VM quirk kept, not copied: `.sum()` of an empty `List<Float>` is the Int 0 on the VM, so
  `drics build` refuses `.sum()` on anything but `List<Int>` (E651) rather than guess.

## 0.9.5: `drics build`, native code through C (RFC 0010, stage 1)

0.9.5 adds `drics build`, the first stage of [RFC 0010](../../rfcs/0010-native-backend.md): the VM's
own lowered code, with the static type of every register write kept (the typed IR), is printed as
C and compiled by the system C compiler (gcc 15.2 here, `-O2`). Every check stays: R003 on every
`+`, `-`, `*`, `/`, `%` and negation, R004 on every divisor that is not a literal, R009 on every
call (the depth is a hidden argument), and R010 on every range. Only two programs of the suite are
in the subset it compiles so far, fib and loop_sum. `run_perf.py --native` builds them into
`target/perf/native-PROG` (build time not counted, as for Rust) and times them with the others.

Median wall time of 11 runs, in seconds, start-up included, on a quiet machine (load average
falling from 8 to 2 after the fuzz campaign; CPU time within 0.0002 s of wall time), with
`results/0.9.5-native.json`:

| program | Drics VM | Native (`drics build`, `-O2`) | Python | Rust | Native / Rust | VM / Native | Native / Python |
|---|---|---|---|---|---|---|---|
| loop_sum | 0.103 | 0.0052 | 0.194 | 0.0051 | **1.02** | 19.9 | 0.027 |
| fib | 0.246 | 0.0089 | 0.155 | 0.0068 | **1.30** | 27.7 | 0.058 |
| **geomean** | | | | | **1.15** | **23.5** | 0.040 |

- **The target of the stage, within 2 times Rust, is met** on both: 1.02 and 1.30. Rust's `-O`
  build has no overflow checks, and the native one checks every operation. fib's 1.3 is the cost
  of the checks and the depth argument, as the hand-written prototype of the RFC measured (1.7
  there, on an efficient core).
- At `-O0` (5 runs, the build to debug with), the same two take 0.008 s and 0.019 s, 2 to 3.5
  times Rust.
- The binaries are about 21 KB (dynamic glibc, unstripped). Building one takes about 0.05 s at `-O2`.
- **Fuzzing**: `DRICS_FUZZ_NATIVE=1 cargo test --release --test vm_fuzz native` built 10,000
  random programs of the subset (seeds 0 to 9,999) at `-O0` and at `-O2`, ran them and compared
  stdout, stderr and the exit code with the VM's, byte for byte: **no mismatch** in 387 s on 12
  cores. 5,265 of them stopped with a run-time error (R003 2,627, R004 2,495, R010 125, R009 18).
  A planted bug (`<=` emitted as `<`) gave 330 mismatches in the same 10,000 seeds, and 2 in
  the 48 seeds `cargo test` runs.

## 0.9.3: the register VM

0.9.3 runs programs on a bytecode VM (`src/interp/lower.rs`, `src/interp/vm.rs`), the step that
the 0.9.2 plan below proposed. The tree-walker stays, as the reference semantics: docs/PLAN.md
section 5 asks for one reference semantics, and section 6, phase 2, for differential fuzzing between
the engines. `DRICS_ENGINE=tree` selects the tree-walker; the default is the VM.

Median wall time of 5 runs (0.9.1: 3), in seconds, start-up included, all taken one after another on
a quiet machine (load average 0.3): 0.9.3 and the other languages with `run_perf.py`, then
`bin/drics-0.9.2` and `bin/drics-0.9.1` with `--langs Drics`. `results/0.9.3.json` is the later run
of `bench/stage_check.py`, minutes after: geomean Drics/Python 0.97, Drics/Rust 21. The
ratios are Drics's time over the other language's.

| program | Drics 0.9.1 | Drics 0.9.2 | Drics 0.9.3 | 0.9.3 speed-up over 0.9.2 | Python | Rust | JavaScript | 0.9.2 / Python | 0.9.3 / Python | 0.9.3 / Rust | 0.9.3 / JavaScript |
|---|---|---|---|---|---|---|---|---|---|---|---|
| start-up (`hello`) | 0.001 | 0.001 | 0.001 | | 0.014 | 0.001 | 0.026 | | 0.08 | 1.2 | 0.04 |
| loop_sum | 0.697 | 0.355 | 0.102 | **3.48x** | 0.190 | 0.005 | 0.039 | 1.87 | 0.54 | 20 | 2.6 |
| fib | 2.228 | 0.676 | 0.248 | 2.73x | 0.154 | 0.007 | 0.038 | 4.39 | 1.61 | 35 | 6.5 |
| sort | 0.430 | 0.214 | 0.135 | 1.59x | 0.263 | 0.019 | 0.230 | 0.81 | 0.51 | 7 | 0.6 |
| strings | 0.296 | 0.181 | 0.119 | 1.52x | 0.088 | 0.030 | 0.066 | 2.06 | 1.35 | 4 | 1.8 |
| map | 47.478 | 0.203 | 0.132 | 1.54x | 0.136 | 0.011 | 0.067 | 1.49 | 0.97 | 12 | 2.0 |
| records | 2.000 | 0.581 | 0.295 | 1.97x | 0.298 | 0.006 | 0.037 | 1.95 | 0.99 | 49 | 8.0 |
| closures | 0.811 | 0.258 | 0.131 | 1.97x | 0.173 | 0.006 | 0.060 | 1.49 | 0.76 | 22 | 2.2 |
| parser | 1.019 | 0.397 | 0.237 | 1.68x | 0.161 | 0.005 | 0.061 | 2.47 | 1.47 | 47 | 3.9 |
| spectral | 0.786 | 0.309 | 0.122 | 2.53x | 0.126 | 0.003 | 0.035 | 2.45 | 0.97 | 41 | 3.5 |
| listops | 1.332 | 0.723 | 0.241 | **3.00x** | 0.242 | 0.012 | 0.069 | 2.99 | 1.00 | 20 | 3.5 |
| **geomean** | | | | **2.11x** (8.0x over 0.9.1) | | | | **2.01** | **0.95** | **20** | **2.8** |

- **Drics is now about as fast as CPython** (geomean 0.95 of its time): faster on loop_sum, sort,
  closures, and level on map, records, spectral and listops. It is slower on fib (1.6 times), parser
  (1.5) and strings (1.35). Rust is 4 to 49 times faster; Node is 1.8 to 8 times faster, except on sort, where Drics is.
- **The 3x target was not reached on every call- and loop-heavy program.** loop_sum (3.5x) and
  listops (3.0x) reach it; spectral (2.5x wall, 2.96x CPU in `ab.py` below), fib (2.7x) and
  closures (2.0x wall, 2.1x CPU) do not. What is left in fib is the cost of a call itself (about
  60 ns: argument checks, the effect stack, the call path for traces, a frame from the pool), not
  dispatch; see "What is left" below.
- 0.9.2's own table (further down) was taken on another day, with the machine busier: its 0.9.2
  times are up to 1.5 times longer than today's.

### Why a register VM

RESEARCH.md weighed a stack VM (CPython, QuickJS) against a register VM (Lua 5.0 and later).
Registers were chosen for three reasons:

1. **Fewer instructions.** Shi, Casey, Ertl and Gregg ("Virtual Machine Showdown: Stack Versus
   Registers", VEE 2005) measured register code to run 1.15 to 1.48 times faster than stack code,
   by executing about 47% fewer instructions, at the cost of about 25% larger code. Lua 5.0's paper
   reports the same trade when Lua moved from a stack to registers. For an interpreter whose
   dispatch is a Rust `match`, which has no threaded code, fewer dispatches matter most.
2. **Drics already has the slots.** The checker resolves every name, so each variable becomes a
   register in its function's frame, with no push and pop around it. `x += 1` is one instruction that
   writes `x`'s register, and `if i < n` is one fused compare-and-branch (`CmpBranchK`) with no Bool
   made.
3. **The same order of evaluation is easier to keep.** Each operand has a register named at compile
   time, so the lowering decides, operand by operand, whether a variable can be read in place or
   must be copied first, because a later operand assigns it (`x + { x = 10; 5 }` is 6, as on the
   tree-walker). A stack VM makes the same decision but hides it in the stack's order.

### The design

- **Lowering** (`lower.rs`), once per function on its first call: variables to registers, chosen
  by scope (a block's registers are cleared when it ends, so values are dropped when the tree-walker
  drops them); calls of program functions to function numbers; calls of built-ins to their names,
  resolved once; enum variants, `Ok`, `Err` and `Some` to direct constructors; `for i in range(a, b)`
  (when `range` is the built-in) to a counting loop; field reads by position search in the shape;
  constants inlined. Each instruction keeps the span that the tree-walker reports for its failure.
- **The VM** (`vm.rs`): one `match` loop over `Op`s, with fast paths for Int arithmetic, with the
  overflow check (`Bin`, `BinK` with a constant), Int comparisons fused with branches, register
  copies and moves, `len`, `to_str`, `unwrap_or`, `contains`, `push`, `pop`, list indexing, and
  `map`, `filter`, `fold`, `any`, `all`, `find` and `count` that call function literals without
  leaving the VM. Anything else falls through to the tree-walker's own code for that operation
  (`method`, `call_builtin`, `binary_values`, `navigate`), so messages are the same by construction.
- **Calls** do the tree-walker's checks in its order: argument types (by the value's tag when the
  type is a scalar, else in full), `requires`, effects and depth (R012, R009), fuel (R501), then the
  body, the return type and `ensures`. Contracts are evaluated by the tree-walker. Frames are
  `Vec<Value>`s from pools kept by size; a scalar in a register is released without a drop call.
  Each function's fixed effect set is interned, so a call usually only bumps a count on the effect
  stack (now run-length encoded) and the code table is passed by reference, with no reference
  counting per call.
- **Fallback, per function**: lowering can refuse a function, which then runs on the tree-walker;
  calls between the engines work both ways. Two constructs are refused, and the checker rejects
  both (E029, and `break` outside a loop), so only unchecked code reaches the fallback.
  `test` bodies and contracts always run on the tree-walker; the functions they call run on the VM.
  A call with the wrong number of arguments (only in unchecked code) also goes to the tree-walker,
  which reports it.

### Coverage

Every function lowered. Running `run` and `test` with `DRICS_VM_REPORT=1` on every program in
`examples/`, `programs/`, `bench/reference/`, `bench/perf/progs/` and `tests/` gave 292 lowerings and
no fallback. The fallback is tested (`tests/engines.rs`, through the library on unchecked code).

### Differential testing and fuzzing

- `diff_engines.py` runs `check`, `run` and `test` on every `.drc` file in the repository under both
  engines (1548 files, 4644 runs each) and compares exit code, stdout and stderr; it runs the
  tree-walker twice to catch nondeterminism; then it runs `bench/run_all.py --json` on the reference
  answers and the saved answers of each model. Result: **4644 identical, 0 different,
  0 nondeterministic; every bench set identical** (tier 1 40/40, tier 2 15/15; haiku 40/40 and 14/15,
  sonnet and opus 40/40 and 15/15).
- `tests/engines.rs` (8 tests): a representative set of files under both engines; a program written
  to pin down evaluation order and value semantics (`tests/engines/order.drc`); R001 to R005, R008
  to R010, R013 and R014 from checked programs; R006, R007, R011, R012 and R018 from unchecked ones;
  the journal and the sandbox (R015, R016, R017, and the recorded traces byte for byte); `--props`;
  the fallback; `DRICS_ENGINE`.
- `tests/vm_fuzz.rs`: a random program generator (splitmix64, std only) over Int, Bool, Str,
  `List<Int>`, a record, `Option`, `Result`, a tuple, an enum and `Fn(Int) -> Int`: arithmetic
  that overflows or divides by zero, out-of-bounds indexes, `if`, `while`, `for`, `match`, `if let`,
  `break`, `continue`, `return`, `?`, compound assignment into lists and records, closures that
  capture, a bounded recursive function, contracts and tests with `expect`. Every program it makes
  passes the checker. 300 fixed seeds run in `cargo test`. The long run (`DRICS_FUZZ_SEEDS=50000
  DRICS_FUZZ_START=1000000`): **50000 programs, 0 rejected, 0 mismatches**; 15038 stopped with a
  run-time error (R005 9186, R003 4508, R004 1137, R001 93, R009 81, R002 33), each with the same
  diagnostic on both engines.
- **Bugs found**: none in either engine by the fuzzer or the file comparison. To check that the
  tests can find them, two bugs were planted: reading operands in place even when a later operand
  assigns them (caught by `order.drc`: `y 15` instead of `y 6`), and `<=` wrong for one value in
  the VM's Int comparisons (the fuzzer caught it at seed 294 of 300).

### Each step and its measured gain

`ab.py`, 5 interleaved runs, pinned to an efficient core (`--cpu 10`), fastest CPU time of each.

| Step | Change | Geomean | Largest gains | Losses |
|---|---|---|---|---|
| 1 | The VM as first complete: lowering, the dispatch loop with Int fast paths, fused compare-and-branch, the counting `for`, per-function fallback; interned effect sets, a run-length effect stack, and the code table passed by reference (the last two took fib from 0.53 to 0.28 s user time while building it) | **2.11x** over 0.9.2 | loop_sum 4.31x, listops 3.41x, spectral 2.65x, fib 2.21x | closures 1.06x: `map`, `filter` and `fold` still left the VM for each item |
| 2 | Frames pooled by size; a scalar register released without a drop call (the profile showed 26% of fib in `Vec::clear`'s drop calls) | 1.04x | fib 1.16x, spectral 1.11x, records 1.08x | |
| 3 | `map`, `filter`, `fold`, `any`, `all`, `find`, `count` run in the VM; function values called with their arguments in a slice, not a new `Vec` | 1.17x on closures, listops, map and sort | closures 1.93x (1.42x from the methods, the rest from the slices) | |
| rejected | A short call path for functions without contracts, the rest moved out of line | 0.98x | | fib 0.95x, parser 0.95x: reverted |
| all | 0.9.2 to 0.9.3, same method | **2.33x** | loop_sum 4.34x, listops 3.30x, spectral 2.96x, fib 2.62x | none |

| all, per program | loop_sum | fib | sort | strings | map | records | closures | parser | spectral | listops |
|---|---|---|---|---|---|---|---|---|---|---|
| CPU s, 0.9.2 | 0.559 | 1.007 | 0.327 | 0.269 | 0.302 | 0.863 | 0.357 | 0.590 | 0.457 | 1.048 |
| CPU s, 0.9.3 | 0.129 | 0.385 | 0.179 | 0.161 | 0.178 | 0.394 | 0.173 | 0.320 | 0.154 | 0.318 |
| speed-up | 4.34x | 2.62x | 1.82x | 1.67x | 1.70x | 2.19x | 2.06x | 1.84x | 2.96x | 3.30x |

The step binaries are under `target/perf/bins/` (`drics-vm-step1`, `drics-vm-step2-frames`,
`drics-vm-step3-each`); `bin/drics-0.9.2` is the frozen 0.9.2 release.

### What is left

- **Calls.** A call costs about 60 ns: the argument check, the effect stack, the call path kept for
  traces (`stack`), fuel, and a frame. The next gains are frames as windows of one register stack
  (Lua's design, which needs the VM to own its registers rather than borrow a slice), effect checks
  skipped when a pure function calls a pure function, and the call path kept as a parallel array
  of instruction positions.
- **Records and strings** still go through the tree-walker's shared code for field updates
  (`navigate`) and most string methods; inline caches of field positions and typed `List<Int>`
  storage (RESEARCH.md) come next.
- **Test bodies and contracts** run on the tree-walker. Lowering them is straightforward but was
  not needed for speed.

## 0.9.2: before and after, four languages

Median wall time of 5 runs, in seconds, start-up included; the ratios are Drics's time over the
other language's. Both tables were taken minutes apart on a quiet machine (load average about 3):
the 0.9.1 binary (`bin/drics-0.9.1`, copied before any change) then 0.9.2.

| program | Drics 0.9.1 | Drics 0.9.2 | 0.9.2 speed-up | Python | Rust | JavaScript | 0.9.1 / Python | 0.9.2 / Python | 0.9.2 / Rust | 0.9.2 / JavaScript |
|---|---|---|---|---|---|---|---|---|---|---|
| start-up (`hello`) | 0.002 | 0.002 | | 0.021 | 0.001 | 0.033 | 0.08 | 0.08 | 1.7 | 0.05 |
| loop_sum | 1.318 | 0.524 | 2.5x | 0.258 | 0.004 | 0.047 | 4.47 | 2.03 | 127 | 11.1 |
| fib | 3.285 | 0.925 | 3.6x | 0.200 | 0.007 | 0.053 | 11.57 | 4.62 | 136 | 17.6 |
| sort | 0.657 | 0.299 | 2.2x | 0.352 | 0.025 | 0.302 | 1.42 | 0.85 | 12 | 0.99 |
| strings | 0.449 | 0.265 | 1.7x | 0.117 | 0.042 | 0.091 | 3.36 | 2.26 | 6.4 | 2.9 |
| map | 57.509 | 0.286 | 201x | 0.192 | 0.018 | 0.086 | 334.8 | 1.49 | 16 | 3.3 |
| records | 2.403 | 0.755 | 3.2x | 0.360 | 0.012 | 0.056 | 6.66 | 2.09 | 65 | 13.6 |
| closures | 0.986 | 0.356 | 2.8x | 0.199 | 0.008 | 0.070 | 4.33 | 1.79 | 42 | 5.1 |
| parser | 1.208 | 0.494 | 2.4x | 0.183 | 0.007 | 0.079 | 5.88 | 2.70 | 73 | 6.3 |
| spectral | 0.938 | 0.390 | 2.4x | 0.145 | 0.004 | 0.044 | 5.48 | 2.69 | 105 | 8.8 |
| listops | 1.597 | 0.932 | 1.7x | 0.315 | 0.020 | 0.081 | 5.51 | 2.96 | 47 | 11.4 |
| **geomean** | | | **3.8x** (2.4x without `map`) | | | | **7.29** | **2.15** | **43** | **6.2** |

The Python, Rust and JavaScript columns are from the 0.9.2 run. In the 0.9.1 run, minutes earlier,
they were up to 60% slower (Python's `fib` took 0.284 s), because the machine's load changed; that
run's own ratios are in the `0.9.1 / Python` column, which is why it and the speed-up column do not
multiply exactly.

- **The recorded baseline** (`results/0.9.1.json`, taken first, as asked) ran while the machine was
  at a load average of 11 on 12 threads: every language was 2 to 4 times slower then, and `map`
  took 215 s. Its geomeans were Drics/Python 8.56 and Drics/Rust 260. The table above re-ran it on a
  quiet machine for a fair comparison; `results/0.9.2.json` is the 0.9.2 run in the table.
- **Drics is now faster than CPython on `sort`** (the sort itself is native) and within 1.5 to 3
  times of it elsewhere, except `fib` (4.6 times), where every call still does much more work than a
  CPython call. Rust is 6 to 136 times faster; Node is 1 to 18 times faster.
- **Start-up** is 2 ms, ten times faster than CPython's and twenty times faster than Node's.

## 0.9.2: each change and its measured gain

Each row compares the binary before and after one change with `ab.py`: 5 interleaved runs of each
(A, B, A, B, ...) pinned to one efficient core (`--cpu 10` or `11`), and the fastest CPU time of
each. Interleaving and pinning were needed because the machine was busy and has two kinds of core;
the remaining noise is about ±7%, so gains below 1.07x are not distinguishable from zero.

| Step | Change | Geomean | Largest gains | Losses |
|---|---|---|---|---|
| 0 | User functions shadow built-in functions (language change, below) | none expected | | |
| 1 | Cheaper calls: each function's fixed effect set is computed once and shared (`Arc<[String]>`), the call path stores `&str` instead of copying the name, the "`name`" text for R012/R009 is built only on failure, parameter types are not copied into each call's variables, arguments are moved, not copied, when there are no contracts | 1.02x | fib 1.30x, spectral 1.29x | none beyond noise |
| 2 | **Variables in a flat list per call**, newest last, with names borrowed from the AST: no `HashMap` per block, no SipHash, no `String` per variable | **1.76x** | spectral 2.25x, fib 2.07x, parser 1.85x | none |
| 3 | **`Map` as a B-tree** (`BTreeMap<MapKey, Value>`, same order and printing) instead of a sorted array: insert and remove were O(n) | map **181x** (133.6 s to 0.74 s CPU) | | none beyond noise |
| 4 | Fast paths: `==` on two Ints, Floats, Bools or Strs without making type names; `sort` checks types without allocating; `for i in range(a, b)` counts without making the list (when `range` is the built-in); `for` reads a list in place instead of copying it; record literals without a `HashMap`; a smaller `Var` (its type borrowed) | 1.09x | closures 1.39x, listops 1.15x, records 1.12x | |
| 5 | **Records, variants and BigInts behind `Arc`**: a record is a shared shape (type and field names, one per type) and an `Arc<[Value]>`; `Value` shrinks from 80 to 32 bytes | 1.19x | records 1.71x, sort 1.26x, closures 1.21x | |
| 6 | The error in `Flow::Fail` boxed, so every `Result` an evaluation returns is small | 0.97x | | none beyond noise: no measurable gain |
| 7 | Variables and field chains read in place (`p.x`, `s.len()`, `s[i]`, `a == b`) when the rest of the expression cannot change them | 0.97x | records 1.23x, closures 1.13x | loop_sum 0.85x, fib 0.88x: the purity check walked every right operand |
| 8 | A cheaper rule for step 7 (in place only beside a literal or another variable, and at most 8 nodes checked), reuse of each call's variable list, the effect cache keyed by address | 1.15x | fib 1.40x, spectral 1.31x, listops 1.22x | |
| all | 0.9.1 to 0.9.2, same method, without `map` | **2.49x** | records 3.41x, fib 3.34x, closures 3.19x | |

The step binaries were kept under `target/perf/bins/` while working; `ab.py OLD NEW` reproduces a row.

## Profile

`perf` is not allowed on this machine (`kernel.perf_event_paranoid` is 4), so the profile comes from
a sampling profiler built on gdb (`profile/`): it interrupts the interpreter every 3 ms and records
the stack, with source lines, from a release build with debug information. No instrumentation was
added to the interpreter. Numbers are shares of samples on 0.9.1's code.

| Hot spot | Where | Share |
|---|---|---|
| Variable lookup: a `HashMap` per scope, SipHash on every read and write | `lookup`, `lvalue`, `assign` | 28 to 47% of samples in `HashMap` code and 7 to 24% hashing, in 9 of the 10 programs (loop_sum 47% and 24%) |
| Allocation per call: the effect list (`Vec<String>`), the "`name`" message text, the name copied onto the call path, the parameter types copied, a `HashMap` per block | `call_user`, `enter`, `exec_block` | malloc and free 13 to 31% (fib 31%, of which `format!` 6%); 44% of fib's samples were in `call_user` itself |
| Map insert: `Vec::insert` into a sorted array moves half the map | `lvalue` on `m[k] = v` | 95% of `map` (memmove) |
| Copies on read: a record read copied its type name, field names and values; `s.len()` copied the string | `eval` of `Var`, `Field`, `Method` | records 18%, listops 10%, closures 10% |
| `type_name()` allocations: `sort` checks each item's type by making its name; `==` and map keys too | `sort_values`, `binary`, `map_find` | 15% of sort |
| Effect-stack bookkeeping | `enter`, `leave`, `func_effects` | inside the per-call allocations above; the checks themselves were cheap |
| Span handling | | not visible: a span is one `usize` |

After 0.9.2 no single hot spot is left. In `fib`, the largest shares are the function lookup by name
(8%), the argument list's allocation (5%), the effect stack's reference counts (5%) and the dispatch in
`eval` and `exec`; in `loop_sum`, the linear search for a variable by name (13%) and dispatch. That is
the cost of walking a tree and finding names at run time, which the next step removes.

## The plan in 0.9.2 for a register VM

Built in 0.9.3 (above), except typed lists, Perceus reuse and superinstructions (item 4), and with
frames in per-size pools rather than one stack. As written in 0.9.2: not built in 0.9.2: it is a large change, and every gate (R-codes, the journal, the sandbox,
`--props`, saved answers) would have to be re-verified against it. The design:

1. **Lower the checked program to the Drics IR** (docs/PLAN.md section 6), one function at a time:
   every variable a slot in its frame, numbered by the checker's scopes; every call resolved to a
   function index, a built-in or a closure; every field access to its index in the record's shape;
   every method to its implementation for the receiver's static type; integer and float arithmetic
   selected by static type (`ADD_INT` with its overflow check, `ADD_FLOAT`), with the generic form
   kept for type parameters.
2. **Run it on a register VM**: instructions `op a b c` over a frame of `Value` slots, frames in one
   growable stack (no allocation per call), the effect set of each function precomputed and pushed as
   an index, contracts and the R006 boundary checks as explicit instructions so that the interpreter
   and the VM fail in the same places with the same codes and spans. Lua 5 and CPython 3.11 show the
   shape; Shi et al. measured 1.15 to 1.48 times over a stack VM.
3. **Keep one reference semantics**: run every test, the saved answers and the programs on both the
   tree-walker and the VM, and compare outputs and diagnostics, until the VM can replace the
   tree-walker (PLAN's differential testing between backends, applied to the interpreter first).
4. Then typed lists (`List<Int>` as `Vec<i64>`), Perceus-style reuse of uniquely owned values, and
   superinstructions for the pairs the VM's profile shows.

Expected: CPython's speed or better on loops and calls, since Drics knows every type before it runs
and CPython must guess them.

## Reproducing

```sh
python3 -I bench/perf/run_perf.py                       # target/release/drics, all four languages
python3 -I bench/perf/run_perf.py --drics bench/perf/bin/drics-0.9.1 --no-save
python3 -I bench/perf/run_perf.py --summary             # what bench/stage_check.py records
python3 -I bench/perf/ab.py OLD_BINARY NEW_BINARY --runs 5 --cpu 11
python3 -I bench/perf/diff_engines.py                   # both engines on every .drc file and bench set
DRICS_FUZZ_SEEDS=50000 DRICS_FUZZ_START=1000000 cargo test --release --test vm_fuzz -- --nocapture
```
