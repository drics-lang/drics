# RFC 0010: A native backend through C

- **Status:** approved by Hardik on December 23, 2026; stage 1 built in 0.9.5, stage 2 (the memory
  model: the 0.9.6 row of Section 6, with the `drics_rt` static library made by `build.rs`) in 0.9.6, stage 3 (maps, heaps, BigInt, closures with effect masks, function values, generic functions specialized, `sort`, contracts by profile with `drics build --release`, and Perceus-style reuse: the 0.9.7 row) in 0.9.7. Every open
  question takes the recommended answer. Stage 1 (the 0.9.5 row of Section 6) is in the build as a
  new, additive command, `drics build`, for a subset of the language; the VM stays the default for
  `drics run` and `drics test`, and nothing else changed. The hand-written measurement prototype is
  in `target/rfc0010/` (not part of the build and not checked in). The stages were renumbered by
  one (0.9.5 to 0.9.9), since 0.9.4 was an errata release.
- **Codes:** E650–E699 are reserved for this RFC (RFC 0011 keeps E700 and up). Stage 1 uses E650 (no C compiler), E651 (construct not supported yet) and E652 (the C compiler failed: a Drics bug); stage 2 adds E653 (the run-time library `libdrics_rt.a` was not found).
- **Area:** tooling, runtime
- **Edition:** no. No program changes meaning. `drics run` keeps running the VM. The native backend
  is a new command, `drics build`, and it must agree with the VM on every program it accepts.
- **Trusted base touched** (AGENTS.md): this RFC proposes **changing a decision recorded in
  docs/PLAN.md, Section 5**: "Cranelift for debug builds, LLVM for release". It also proposes new
  diagnostic codes (the "no C compiler" error and its kin), and a security-relevant change: the
  sandbox and the effect checks start running in machine code. Hardik must approve all three.

## Summary

Drics 0.9.3 runs on a register VM that takes about **20 times as long as Rust** (geomean of
bench/perf, RESULTS.md). Gate G2 (PRODUCTION.md, Section 12) needs **3 times** at most, plus "no
backend mismatches in a week of fuzzing". This RFC compares five ways to produce native code and
recommends one: **emit C from the typed IR and call the system C compiler** (gcc, clang or MSVC)
as a subprocess. Drics already runs the z3 solver the same way (RFC 0008). The checks that need
exact Drics behavior live in a small runtime, and anything heavy (float formatting, strings, sort,
BigInt) can reuse the interpreter's own Rust code, built as a static library.

The hand-written prototype is the code such a backend would emit for five bench/perf programs:
fib, loop_sum, records, listops and map. It keeps every check: Int overflow, bounds, division,
depth and missing-key checks, all with the VM's exact messages, plus non-atomic reference counts,
copy-on-write and Perceus reuse. Compiled with `gcc -O2`, its geomean is **1.40 times Rust's time
on an efficient core and 1.45 times on a performance core**. That is 19 to 49 times faster than the
0.9.3 VM, except on `map`, which is 4 times faster. The worst program is `map`, at **2.7 to 3.4
times** Rust. The cause is the data structure: Drics's `Map` is ordered, and Rust's benchmark uses a
`HashMap`. Against Rust's own ordered `BTreeMap`, the prototype is faster (0.83 to 0.89). So G2 is
reachable with margin on four of the five programs. On `map`, 3 times is a decision about
data structures, not about code generation; see open question 1.

## Motivation

- G2 has a hard number, and the interpreter has almost run out of ways to reach it. 0.9.3 is
  already a register VM with fused instructions, pooled frames and interned effect sets (RESULTS.md,
  "What is left"). The best interpreters (LuaJIT's interpreter, CPython 3.14 with its JIT) are
  still 10 to 50 times slower than native code on loops and calls. Only native code gets to 3x.
- PRODUCTION.md §14 asks for "performance comparable to Go and Swift" at 1.0. Both compile ahead of
  time to optimized machine code, and Swift also uses reference counting, so the same holds.
- PLAN.md §1 promises "compiles ahead of time to native code or WebAssembly, with no virtual
  machine". The VM is the reference and the tool for scripts. It is not the product.
- The plan in PLAN §5 (Cranelift, then LLVM) was written before the prototype had zero dependencies,
  a std-only rule, and one maintainer. RESULTS.md shows how much each gain costs to verify: every
  gate (R codes, the journal, the sandbox, `--props`, the saved answers) had to be checked again for
  the VM. A backend that adds a large dependency, or that takes years to write, raises that cost.

## 1. The options

Each option is judged on compile speed, output speed, portability, debuggability, supply-chain
risk (PRODUCTION §6.2: reproducible, pinned and vendored dependencies, SBOM, SLSA L3), and the effort
for one developer working with AI agents. "Effort" is given relative to the other options and in
0.9.x steps (Section 6), not in team sizes.

### 1.1 Emit C, compile with the system C compiler (recommended)

The Drics compiler writes one C11 file per module, plus a small runtime header. It then runs `cc`
(gcc or clang; `cl`/`clang-cl` on Windows) and links in the runtime library. Koka does this (C11
output from Perceus-counted code, compiled with gcc or clang), and so do Nim, Lean 4 and Chicken
Scheme. Vala did it too.

- **Compile speed.** Measured (Section 4.4). One bench program takes 0.03 s at `-O0` and 0.04 to
  0.08 s at `-O2`. A synthetic 19,011-line C file of the shape the backend emits (1,000 functions
  with checked arithmetic, loops and bounds checks) takes 1.07 s at `-O0` and 6.4 s at `-O2` as one
  unit. Split into 12 units compiled in parallel, it takes **0.31 s at `-O0`** and 1.71 s at `-O2`.
  PLAN §8 targets a debug build of 10,000 lines in under 1 s, which fits if the C is emitted per
  module and compiled in parallel. Incremental builds under 100 ms need a cache per module (the
  C file's hash decides whether to recompile it), and they are realistic only for the module that
  changed.
- **Output speed.** As good as gcc's or clang's optimizer, which is as good as Rust's (rustc uses
  LLVM). Measured below: within 1.0 to 1.7 times Rust everywhere except the ordered map.
- **Portability.** The best of the five options. Linux has gcc or clang; macOS has clang through the
  Xcode command-line tools; Windows has MSVC, clang-cl or MinGW. Android's NDK and Apple's iOS
  toolchain are both clang. The web works through clang's `wasm32` target (wasi-sdk), Section 1.5.
  The cost is that **the user needs a C compiler installed**. A Go or Rust user does not need one for
  pure code. The Rust toolchain on Linux already invokes `cc` as its linker, so most developer
  machines have one. Containers and fresh Windows machines often do not (open question 3).
- **Debuggability.** Strong, and almost free. `#line N "file.drc"` directives (standard C) make the
  C compiler's DWARF or PDB point at Drics source lines. gdb and lldb then step through `.drc`
  files, and perf and sanitizers name Drics lines. Variables keep their names. ASan, UBSan and
  LeakSanitizer come with gcc and clang, which matches Phase 2's exit criterion "no leaks under a
  leak checker".
- **Supply chain.** No new crate: `Cargo.toml` keeps `[dependencies]` empty. The C compiler is
  an external tool the user already trusts. It is not vendored, so it does not enter Drics's own
  SBOM or reproducible build. The `drics` binary stays byte-for-byte reproducible. The binaries
  that users build are reproducible only for a fixed C compiler version. `drics build` records the
  compiler's version in its output, as Go records its toolchain.
- **Risks particular to C.** Undefined behavior: signed overflow, shifts, aliasing and
  uninitialized reads. The emitter must never produce UB. Every Int operation goes through
  `ckd_add`/`ckd_sub`/`ckd_mul` (C23 `<stdckdint.h>`, in GCC 14+ and Clang 18+) or the matching
  `__builtin_*_overflow`, which the prototype uses. Shifts are checked, and `-fno-strict-aliasing`
  is passed. The fuzzer runs with UBSan, so a UB-producing emitter bug shows up as a fuzz failure.
  Tail calls: C does not guarantee them, but Drics does not promise them either.
- **Effort.** Smallest of the native options. The emitter is a printer over the typed IR (C has
  structured control flow, `goto` and functions, so no instruction selection, register allocation
  or object-file writing is needed). Most of the work, under every option, is the runtime and the
  memory model (Sections 2 and 3), not the code generator.

### 1.2 Cranelift

A Rust code generator from the Bytecode Alliance, used by Wasmtime and by `rustc_codegen_cranelift`.

- **Compile speed.** Fast, and in-process with no external tool. The 2020 Cranelift paper's figures
  put it about 10 times faster than LLVM on CoreMark. The CGO 2024 study for the Umbra database
  found it only 20 to 35% faster than LLVM at `-O0`. In Rust builds, the 2025 and 2026 project goals
  report about 20% less code-generation time, or 5 to 15% of the whole build.
- **Output speed.** About as fast as unoptimized LLVM on Umbra's queries. Older Wasm measurements
  show 10% to 2 times slower than LLVM's optimized code. Cranelift does no inlining across
  functions and little loop optimization. On `fib`, the prototype's checked C at `-O1`, roughly the
  level Cranelift reaches, took 1.8 to 2.0 times Rust's time, against 1.7 at `-O2` (Section 4.2). That is
  probably enough for G2 but tight for §14.
- **Portability.** x86-64, aarch64, riscv64 and s390x on Linux, macOS and Windows. Object files come
  from the `cranelift-object` crate. A linker is still needed (the system `cc`/`ld`, or `link.exe`
  on Windows), so "no external tool" is only half true. There is no Wasm output: Cranelift consumes
  Wasm, it does not produce it.
- **Debuggability.** DWARF must be produced by Drics itself through `gimli`. rustc's Cranelift
  backend has partial debug info. No sanitizers.
- **Supply chain.** This would be **Drics's first crate dependency**. `cranelift-codegen` 0.139
  alone requires 15 crates (bumpalo, cranelift-assembler-x64, -bforest, -bitset, -codegen-shared,
  -control, -entity, hashbrown, libm, log, regalloc2, rustc-hash, smallvec, target-lexicon,
  wasmtime-internal-core) plus two build-time ones (cranelift-codegen-meta, cranelift-isle). Add
  `cranelift-frontend`, `-module`, `-object` and `-native`, and `object` and `gimli` with their own
  dependencies, and the count is likely 25 to 40 crates in `Cargo.lock`. This count is an estimate,
  to be confirmed with `cargo tree` before any decision. Each must be pinned, vendored, put in the
  SBOM and reviewed at each upgrade. Cranelift releases monthly with breaking API changes. The
  publisher is reputable and fuzzed continuously, but the "the toolchain has no dependencies" claim
  is lost, and `drics` grows by a few MB and its own build gets slower.
- **Effort.** Medium: SSA construction through `cranelift-frontend` is pleasant, but Drics then owns
  calling conventions, stack maps for nothing (no GC), DWARF, object and link driving per OS, and
  tracking API churn.

### 1.3 LLVM

- **Compile speed.** The slowest at `-O2`. Fine at `-O0`.
- **Output speed.** The best, equal to option 1.1 with clang.
- **Portability.** Every target, Wasm included. This is why PLAN §5 chose it for release builds.
- **Debuggability.** Full DWARF and PDB through `DIBuilder`, sanitizers included, but the backend
  must emit all of it.
- **Supply chain.** The heaviest option: a C++ code base of millions of lines, linked through
  `llvm-sys` or `inkwell`. The LLVM version is pinned to the crate, and LLVM's API changes every
  six months. Building it from source for reproducibility takes about an hour per target. It cannot
  be vendored in any practical sense. The `drics` binary grows by 50 to 100 MB if linked
  statically.
- **Effort.** Large, mostly in build and release engineering for one person. Emitting C and running
  clang gives the same optimizer with none of the linking: clang *is* LLVM, used as a subprocess.
  So option 1.1 subsumes "LLVM for release" for every target that clang supports.

### 1.4 A hand-written x86-64 and aarch64 backend

Go's compiler and Zig's self-hosted backend do this. Zig's x86-64 backend became the default for
debug builds in June 2025, after years of work. Mitchell Hashimoto reports faster builds of
Ghostty in every scenario he measured, but by late 2025 the backend could still not build and link
all of Ghostty, and a later commit turned it off by default for x86-64 macOS.

- **Compile speed.** Potentially the fastest of all.
- **Output speed.** Poor unless a great deal is invested. A simple backend lands at or below
  Cranelift's level, and QBE, a backend designed for "70% of the performance in 10% of the code",
  reached 63% of commercial compilers on plain CoreMark in its 1.3 release. Reaching 3 times Rust
  is uncertain, and "comparable to Go" means matching Go's own decades of compiler work.
- **Portability.** Each architecture and each object format (ELF, Mach-O, PE/COFF), plus DWARF, PDB
  and unwind tables, is its own project. There is no mobile or web output.
- **Supply chain.** None: everything is Drics's own code.
- **Effort.** By far the largest, and open-ended. It is also the riskiest kind of code for
  AI-written subtle bugs (PRODUCTION §13). Not a fit for one maintainer before 1.0.

### 1.5 WebAssembly as an extra target

Drics needs Wasm for the edge (WASI, 1.0) and the web (2.0). Three ways get there:

1. **Through C**: the same C, compiled by clang with `--target=wasm32-wasip2` (wasi-sdk ships a
   `wasm32-wasip2-clang` that emits WASI 0.2 components directly; WASI 0.3 toolchain support has not
   shipped yet, per wasi.dev). This costs no new emitter. It needs clang and wasi-sdk on the build
   machine (gcc has no Wasm target), and it gives LLVM-quality Wasm.
2. **A direct Wasm emitter** from the IR. The binary format is simple and structured, a few thousand
   lines with no dependencies, and Drics would not need wasi-sdk. But the runtime (RC, collections,
   formatting) then needs its own Wasm build too, which again means clang or Rust's `wasm32` target.
3. **Cranelift**: not possible, since it does not emit Wasm.

Recommendation: route 1 for 0.9.x, as a tier-3 target that works when wasi-sdk is installed. Route 2
is worth reconsidering in Phase 4, if requiring wasi-sdk hurts web users.

### 1.6 Summary

| | C via `cc` | Cranelift | LLVM | Hand-written | Wasm (extra target) |
|---|---|---|---|---|---|
| Compile speed | good at `-O0` (0.31 s for 19k C lines, parallel), slow at `-O2` | best in-process | slow at `-O2` | best possible | as C |
| Output speed | best (gcc/clang `-O2`) | about LLVM `-O0` to `-O1` | best | weak unless heavily invested | LLVM-level via clang |
| Linux / macOS / Windows | yes / yes / yes (MSVC, clang-cl, MinGW) | yes / yes / yes (needs a linker) | yes | one arch and format at a time | n/a |
| Mobile | yes (NDK, Xcode clang) | partial | yes | no | n/a |
| Web | through clang + wasi-sdk | no | yes | no | yes |
| Debugging | `#line` gives DWARF/PDB and sanitizers for free | DWARF by hand (gimli) | DWARF by hand (DIBuilder), sanitizers | everything by hand | source maps later |
| Supply chain | no crates; trusts the user's C compiler | first crates: ~25–40 to pin and vendor (estimate) | very large C++ dependency | none | wasi-sdk on the build machine |
| Effort (relative) | smallest | medium | large (build and release) | largest, open-ended | small on top of C |
| User must install | a C compiler | a linker | nothing (if bundled) | nothing | wasi-sdk |

## 2. The memory model in native code

The VM's `Value` is a 32-byte tagged union, with lists, maps, records and variants behind `Arc`.
Native code uses the static types instead: the checker knows every type before the program runs
(RFC 0001), so no tags are needed.

### 2.1 Representation by type

| Drics type | Native representation | Why |
|---|---|---|
| `Int`, `Float`, `Bool`, `Unit` | `int64_t`, `double`, `uint8_t`, nothing | unboxed, in registers |
| A record or tuple whose fields are all scalars, at most 4 words (`Point { x: Int, y: Int }`) | a flat C struct, passed and returned by value | values have no identity, so a copy is the value. Measured: **0.95x Rust** on `records`, against 1.51x boxed |
| A record or tuple with heap fields, at most 4 words | a flat struct whose heap fields are counted pointers | copying it increments those fields; no box |
| A larger record or tuple | a counted box `{rc, fields}`, copy-on-write | keeps copies cheap |
| An enum | a tag plus a union. A recursive or large payload is boxed. `Option<Box>` uses NULL for `None` | as Swift and Rust do |
| `Option<Int>`, `Result<Int, Str>` | `{tag, payload}` by value | `pop().unwrap_or(0)` compiles to two moves and a branch |
| `Str` | a counted UTF-8 buffer `{rc, len, bytes}` | as the VM, without the `Value` around it |
| `List<T>` | a counted header `{rc, len, cap, T*}` with **typed** items (`List<Int>` stores `int64_t`) | the "typed lists" step in RESULTS.md, for free |
| `Map<K, V>` | a counted, **ordered** B-tree with typed keys and values (linear search inside nodes of 31 keys; measured faster than binary search, 0.041 s against 0.061 s) | Drics maps print and iterate in key order (0.9.2) |
| `Fn(A) -> B uses e` | a counted closure `{rc, code, effect mask, captures}` | the mask is for R012 (Section 3.3) |
| `BigInt`, `Heap` | counted boxes; operations call the runtime | rare on hot paths |

Generic functions are monomorphized (one C function per set of type arguments), which makes all of
the above possible. PLAN §5 asks for "generics compiled once in debug builds" to keep debug
compiles fast. With C, the per-instance cost is C compile time, so the backend first
monomorphizes everything and measures. Open question 6 asks whether to keep that goal.

### 2.2 Reference counting, Perceus-style

The IR pass that inserts reference counts (PLAN §3.1, `drics_opt`) follows Perceus (Reinking, Xie,
de Moura, Leijen, PLDI 2021), with borrowed parameters as in Lean 4 ("Counting Immutable Beans",
Ullrich and de Moura, IFL 2019):

- **Owned by default, borrowed when only read.** A parameter that a function only reads (`fn len(xs:
  List<Int>)`) is borrowed: neither the caller nor the callee touches the count. A parameter that is
  stored, returned or changed is owned.
- **The last use is a move.** Liveness in the IR turns a variable's last use into a move, with no
  increment. `p = step(p, i)` moves `p` into `step`. Every other use increments.
- **A count drops to zero when its owner is done**, not at the end of a scope: Perceus is "garbage
  free". This differs from the VM, which drops at the end of a block (RESULTS.md, "Lowering"). Since
  no Drics program can observe when memory is freed (no finalizers, no weak references yet), the
  difference cannot be seen. The fuzzer checks it with the leak checker (Section 5).
- **Reuse.** When an owned value of the same size is dropped and a new one is built in the same
  function (`Point { x: p.y, ... }` after the last read of `p`), the new value is written into the
  old memory if the count was 1. Measured on boxed records: **1.22 to 1.33 times faster** than
  free plus malloc (0.0127 s against 0.0155 s; 0.0069 s against 0.0092 s).
- **Counts are plain, not atomic** (PLAN §4.4, review K2). Shared marking for tasks waits for Phase 3.
- **No cycles** can form (review L5), so no cycle collector is needed.
- **Large frees** go to the deferred queue of review K5 in a later step. Until then they free
  directly, as the VM does.

### 2.3 Copy-on-write, `let mut` and in-place updates

Value semantics stays exactly as the VM implements it: an assignment copies logically, and a write
copies physically only when the value is shared.

- `let mut xs = ...` declares a local that **owns** one reference.
- `xs[i] = v`, `xs.push(v)`, `xs.pop()`, `m[k] = v` and `p.x = v` (on a boxed record) compile to
  `xs = unique(xs)` followed by the write in place. `unique` checks that the count is 1. Otherwise
  it copies once, gives the copy to `xs` and decrements the original. The check is one load and a
  predicted branch. In `listops`, `let snapshot = stack` makes the count 2, the first `stack[j] = 0`
  copies 1.33 million items once, and the remaining 599,999 writes go in place. The whole program
  measured **1.06 to 1.08 times Rust**, whose version clones explicitly.
- Nested paths (`order.lines[i].qty += 1`) call `unique` at each step down, and each step copies at
  most once per sharing, as the VM's `navigate` does today.
- On a flat record, `p.x = v` is a plain store.
- `for x in xs` takes one increment at the start and one decrement at the end, so a write to `xs`
  in the body copies and the loop keeps reading the snapshot, which is the VM's behavior.
- Opt-in `own`, `borrow` and `inout` (PLAN §4.4, Phase 8) later remove the remaining checks in hot
  code. They are not needed for G2.

## 3. The checks in native code

Every run-time check of the VM exists in native code, fails at the same place, and prints the same
text. Each failure path is a branch, predicted not taken, to a cold, non-inlined runtime function.
That function gets the operands and a pointer to a static span (file, line, column and the source
line), and prints the VM's diagnostic. The prototype matches the VM **byte for byte, including the
exit code**, for R003, R004, R005 and R009 (`target/rfc0010/diag/check.sh`).

### 3.1 Int overflow (R003), division (R004), bounds (R005), missing keys (R013)

- `+ - *` use `ckd_*` or `__builtin_*_overflow` (one `jo` after the add on x86-64). `/` and `%`
  check for zero and for `MIN / -1`. When the divisor is a literal other than 0 and -1 (`i % 7`),
  both checks are dropped, as the VM's `BinK` does. Cost, measured: `loop_sum` takes 1.12 to 1.15
  times Rust, where Rust's `-O` build has **no** overflow checks. With `-C overflow-checks=on`, Rust
  is within 5% of the prototype.
- Bounds checks are one unsigned compare (`(uint64_t)i >= len` also catches negative indexes).
  Later, the IR removes checks that a dominating check or a loop bound already proves.
- `m[k]` on a missing key is R013. `if m.contains(k) { m[k] }` is two searches as written. Fusing
  them into one search was measured and gained nothing (the second search hits the cache), so the
  backend does not need to.

### 3.2 Calls: depth (R009) and the call path

- R009 ("calls nested more than 10000 deep") counts calls. It is not a stack-size limit, so native
  code must count too. The prototype measured three ways on `fib`: a thread-local counter (0.0157
  s), **the depth as a hidden argument** (0.0119 s), and the hidden argument plus a **shadow stack of
  call-site numbers** indexed by depth (0.0118 s; one 16-bit store per call). The third keeps the
  call path that traces print ("`main → load (line 5) → read_file (line 9)`") at no measurable
  cost, and it is recommended. Without the depth check at all, the time is 0.0090 s.
- Ten thousand frames must fit in the real stack: Windows gives the main thread 1 MiB. The runtime
  runs `main` on a thread with a reserved stack (256 MiB, committed lazily, with a guard page, as
  review K4 plans for tasks), so R009 always fires before the OS's stack overflow.
- `fib` is the one program where checks cost more than a few percent: **1.7 times Rust** at `-O2`,
  1.0 to 1.16 times Rust with overflow checks on, and 1.1 times at `-O3` for the thread-local version. Overflow checks stop gcc's
  recursion-to-loop rewrite, which Rust does without checks. Measured on an efficient core, without
  any checks, C takes 0.0053 s and Rust 0.0069 s.

### 3.3 Contracts and run-time effect checks (R012)

- **Contracts** compile to ordinary code at the start of the function (`requires`, R001, pointing at
  the caller) and before each return (`ensures`, R002), according to the build profile (PLAN §4.3).
  `debug` checks every contract. `release` checks only the `requires` of public functions. `drics
  build` defaults to `debug`, so that a native run checks what a VM run checks, and `--release` is
  a visible choice. Contracts are pure (CORE_CALCULUS, theorem 4), so the compiled check needs no
  capabilities.
- **R012.** Most effect checks are static (E003, E025), and native code drops them. Where the
  checker cannot know a function value's effects (Reference errata E37, the containers), each
  closure carries an 8-bit **effect mask** (one bit per label `Io` to `Unsafe`). Calling a function
  value checks `(f->mask & ~allowed) == 0`, where `allowed` is a compile-time constant of the calling
  function. In an effect-polymorphic function (`uses e`), `allowed` is a hidden argument, which is
  the capability elaboration of CORE_CALCULUS theorem 5. So the VM's run-time effect stack becomes
  one AND and one compare at the few sites that need it, and nothing elsewhere.

### 3.4 Effects as capabilities: the sandbox and the journal

PLAN §4.2 says "an effect is an implicit capability parameter". Native code implements that
literally. `main` receives a `Caps` table, a struct of function pointers, one per effectful
built-in (`print`, `eprint`, `read_file`, `write_file`, `now_ms`, `env_var`). Functions with effects
take it as a hidden argument, and pure functions do not receive it. The prototype passes `Caps` to
`main` and prints through it.

- **`--allow` (RFC 0007).** The static part (E440, E442) runs before code generation, unchanged.
  The dynamic part (R015) lives in the `Caps` functions. `drics build app.drc --allow File:./data`
  bakes the grant into the binary, whose `read_file` then refuses paths outside `./data` exactly as
  the VM's does. With no `Unsafe` and no FFI, Drics code can reach the outside world only through
  `Caps`. The trust now includes the backend and the runtime, though: a memory-safety bug in either
  is a sandbox escape. Hence the sanitizer fuzzing in Section 5, and the existing advice that `--allow`
  is no OS sandbox (README, RFC 0007).
- **The journal (`--record`, replay, `--fakes`).** Recording and replaying are two other `Caps`
  tables: one wraps the real functions and appends each call to the trace, and one answers each call
  from the trace and stops with R016 or R017. The trace format stays the same, so **a trace recorded
  natively replays on the VM and the other way round**, which doubles as a cross-engine test. How a
  native binary is told to record is open question 5. Until that is decided, `--record` and `drics
  replay` keep running on the VM.
- **`--props` (RFC 0008)** generates arguments, runs the function under a budget (R501: 200,000
  calls and loop iterations) and shrinks failures. It stays on the VM through 0.9.x. It explores
  inputs rather than running hot code, and the VM's budget counter would otherwise have to become a
  native fuel counter on every back-edge. If speed is ever wanted, the backend can emit a `--props`
  build with a fuel decrement at each loop back-edge and call, but not before the rest is done.
- **`drics test`** also stays on the VM at first. `drics test --native` (0.9.8) compiles each test
  into one binary as a function, which is the hook the fuzzer needs for tests (Section 5).

## 4. Prototype measurement

### 4.1 What was built

Everything is under `target/rfc0010/`. Nothing in `src/` or `tests/` changed.

- `rt.h`: the runtime as the backend would include it. It holds the checked Int arithmetic, the
  cold failure functions with the VM's exact messages, the depth check, the counted typed
  `List<Int>` with copy-on-write, and `Caps`.
- `c/*.c`: bench/perf's `fib`, `loop_sum`, `records` (flat and boxed, with and without reuse),
  `listops` and `map` (an ordered B-tree of `Int` to `Int`, with copy-on-write on its count),
  written as the emitter would write them. Every check of the VM is in them: R003 on every `+`, `-`
  and `*`, R004 where a divisor is not a literal, R005 on every index, R009 on every call, and R013
  on `m[k]`. The bench's constant inputs are read through `volatile`, just as Rust's versions read
  theirs through `black_box`. Every program prints the same output as `drics run` and as Rust.
- `diag/`: four failing programs (`o.drc` R003, `z.drc` R004, `b.drc` R005, `d.drc` R009), lowered
  by hand. `check.sh` diffs their stderr and exit code with the 0.9.3 VM's: **all four identical**.
- `rs/map_btree.rs`: Rust's `map.rs` with `BTreeMap`, the structure Drics's `Map` must be.
- `build.sh` (gcc 15.2 `-O2 -fno-omit-frame-pointer`; rustc 1.97.1 `-O`, and `-O -C
  overflow-checks=on`) and `time.py` (11 interleaved runs, pinned with `taskset`, CPU time from
  `wait4`). The results are in `results-cpu10.json` and `results-cpu2.json`.
- `gen_big.py` and `big/`: the synthetic program for compile times.

Tools: only `cc` (gcc 15.2.0) and `rustc` were used. Clang, tcc, Go and Swift are not installed, so
there is no Go or Swift comparison. Machine: the Core i7-1355U of RESULTS.md, load average 0.6 to
1.6. CPU 10 is an efficient core, as `ab.py` uses; CPU 2 is a performance core.

### 4.2 Results

Fastest CPU time (user + sys) of 11 runs, in seconds, start-up included. Ratios are over Rust `-O`,
which has **no** overflow checks. The "recommended" row of each program is the lowering this RFC
proposes.

| Program | Variant | E-core (cpu 10) | P-core (cpu 2) | / Rust (E) | / Rust (P) |
|---|---|---|---|---|---|
| fib | **C, depth argument + shadow stack (recommended)** | 0.0118 | 0.0078 | **1.71** | **1.70** |
| | C, thread-local depth counter | 0.0157 | 0.0099 | 2.28 | 2.11 |
| | C, no depth check (not valid: for cost only) | 0.0090 | 0.0079 | 1.30 | 1.68 |
| | C, no checks at all (not valid: for cost only) | 0.0053 | 0.0028 | 0.77 | 0.60 |
| | C, recommended, at `-O0` / `-O1` / `-O3` | 0.0405 / 0.0125 / 0.0033 | 0.0256 / 0.0093 / 0.0025 | 5.9 / 1.81 / (0.48) | 5.6 / 2.0 / (0.54) |
| | C, thread-local counter, at `-O3` | 0.0078 | 0.0051 | 1.13 | 1.09 |
| | Rust `-O` / with overflow checks | 0.0069 / 0.0115 | 0.0047 / 0.0070 | 1 / 1.67 | 1 / 1.49 |
| | Drics 0.9.3 VM | 0.3788 | 0.2459 | 54.9 | 52.3 |
| loop_sum | **C (recommended)** | 0.0058 | 0.0031 | **1.12** | **1.15** |
| | Rust `-O` / with overflow checks | 0.0052 / 0.0055 | 0.0027 / 0.0030 | | |
| | Drics 0.9.3 VM | 0.1290 | 0.1025 | 24.8 | 38.0 |
| records | **C, flat Point (recommended)** | 0.0080 | 0.0048 | **0.95** | **0.91** |
| | C, flat, the call kept (`noinline`) | 0.0079 | 0.0048 | 0.94 | 0.91 |
| | C, boxed, Perceus reuse | 0.0127 | 0.0069 | 1.51 | 1.30 |
| | C, boxed, free + malloc | 0.0155 | 0.0092 | 1.85 | 1.74 |
| | Rust `-O` | 0.0084 | 0.0053 | 1 | 1 |
| | Drics 0.9.3 VM | 0.3954 | 0.2953 | 47.1 | 55.7 |
| listops | **C (recommended)** | 0.0165 | 0.0109 | **1.08** | **1.06** |
| | Rust `-O` | 0.0153 | 0.0103 | 1 | 1 |
| | Drics 0.9.3 VM | 0.3177 | 0.2366 | 20.8 | 23.0 |
| map | **C, ordered B-tree, linear search (recommended)** | 0.0414 | 0.0308 | **2.72** | **3.38** |
| | C, ordered B-tree, binary search | 0.0610 | 0.0423 | 4.01 | 4.65 |
| | Rust `-O`, `HashMap` (the bench) | 0.0152 | 0.0091 | 1 | 1 |
| | Rust `-O`, `BTreeMap` (same semantics as Drics) | 0.0499 | 0.0348 | 3.28 | 3.82 |
| | Drics 0.9.3 VM | 0.1764 | 0.1272 | 11.6 | 14.0 |
| hello | C (dynamic glibc) / C (static) / Rust / VM | 0.0009 / 0.0007 / 0.0010 / 0.0013 | 0.0007 / 0.0006 / 0.0007 / 0.0010 | | |

**Geomean of the recommended rows, over Rust `-O`: 1.40 (E-core) and 1.45 (P-core).** The 0.9.3 VM
on the same five programs: 27 times. The recommended native code is 32x (fib), 22x (loop_sum), 49x
(records), 19x (listops) and 4.3x (map) faster than the VM on the E-core.

What the numbers say, and what they do not:

- **3x Rust is reachable with margin** on calls, loops, records and lists. Those are the programs
  where the VM is worst (20 to 55 times).
- **`map` is the exception, and the cause is semantics.** The C B-tree beats Rust's own `BTreeMap`
  by 11 to 17%. The bench compares an ordered map with a hash map. On a performance core that is
  3.4x, which fails G2 by itself unless the benchmark or the library changes (open question 1).
- **`fib` measures the checks.** Without overflow checks C is faster than Rust. With them, the 1.7x
  matches Rust's own cost of turning its checks on (1.5 to 1.7x). At `-O3`, the thread-local
  version takes 1.1x. The recommended version at `-O3` takes 0.0033 s, half of Rust's time, with
  every check kept and the right output. gcc gets there by rewriting the recursion, which cannot be
  relied on, so the bracketed ratios are left out of the geomean.
- **The measurement shows what is reachable. The first emitter will not match it.** The prototype
  is hand-written: it has perfect moves, flat records and no redundant counts. A real emitter
  produces worse code until its passes (moves, borrowing, reuse, flattening) are done. The 0.9.x
  plan measures each pass with `ab.py`, as RESULTS.md does for the VM.
- **Not covered**: strings, closures, sort, parser and spectral (5 of the 10 bench programs), Go and
  Swift (not installed), Windows and macOS. `strings` and `parser` depend on the runtime's string
  code. `closures` depends on inlining function literals into `map`, `filter` and `fold`, which C
  compilers do when the literal is visible.
- The rows for the recommended `fib` (shadow stack, at each `-O` level) come from a separate
  11-run measurement made minutes later with the same method. The other rows are in the two
  `results-*.json` files. Rerun `time.py` to get them all in one file.
- The fib timings are bimodal on this machine (0.0117 or 0.0185 s for the same binary, CPU time
  too, probably code or stack alignment), so the fastest of 11 runs is reported, as `ab.py` does.

### 4.3 Binary size

| Binary | Size |
|---|---|
| `c_fib` (dynamic glibc, unstripped) | 17,000 bytes (3.7 KB of code) |
| `c_hello_static` (static glibc) | 817 KB |
| `rs_hello` (Rust `-O`), unstripped / stripped | 4.35 MB / 343 KB |
| the 19k-line synthetic program, `-O2` | 450 KB |
| `drics` 0.9.3 itself (the VM) | 3.8 MB |

A native Drics binary is the program plus the runtime that it uses. If the runtime's heavy parts
reuse the interpreter's Rust code as a static library (Section 5.2), each binary gains whatever
Rust `std` code those parts pull in, likely 300 KB to 1 MB stripped. This must be measured in 0.9.6.
A static musl build was not possible here, since musl is not installed.

### 4.4 Start-up and compile time

- **Start-up**: a native hello takes 0.6 to 0.9 ms of CPU, about the same as Rust and the cost of
  creating a process. The VM is already at 1.0 to 1.3 ms. Running `main` on a thread with a
  reserved stack (Section 3.2) adds one `pthread_create`, a few microseconds.
- **Compile time** (gcc 15.2, wall time): one bench program takes 0.03 s at `-O0` and 0.04 to 0.08 s
  at `-O2`. The synthetic 19,011-line program (`gen_big.py`) takes:

| | one C file | 12 C files, 12 in parallel |
|---|---|---|
| `-O0` | 1.07 s | **0.31 s** |
| `-O1` | 3.45 s | 1.08 s |
| `-O2` | 6.39 s | 1.71 s |

## 5. One reference semantics, and differential fuzzing

### 5.1 Which engine is the reference

docs/PLAN.md §5 says the IR interpreter is the reference semantics. Today the tree-walker
(`interp.rs`) plays that role, and the VM is fuzzed against it (`tests/vm_fuzz.rs`, 50,000 programs,
0 mismatches). The native backend is compared against **both**:

- **Tree-walker = oracle**: it defines the meaning.
- **VM = fast oracle**: it is checked against the tree-walker and runs the long native campaigns,
  because it is faster.
- **Native = the product**: it must agree with both on every accepted program.

Neither engine is retired by this RFC. If the IR of 0.9.5 becomes what both the VM and the C
emitter consume, the VM becomes the IR interpreter that PLAN §5 describes. The tree-walker can then
be retired in a later RFC, once the VM has been fuzzed clean against it for long enough.

### 5.2 How native code is kept the same by construction

The VM gets the same messages "by construction" because it calls the tree-walker's helpers
(RESULTS.md, "The design"). Native code gets the same property two ways:

- **Hot, simple operations** are inline C in `rt.h`: Int arithmetic, comparisons, counts, `unique`,
  typed list get, set, push and pop, and Option. They are small enough to check by reading and by
  fuzzing.
- **Everything with subtle semantics reuses the interpreter's Rust code**, built as a static library
  (`drics_rt`, std-only, `crate-type = ["staticlib"]`, `panic = "abort"`) with `extern "C"`
  functions. That covers float formatting (Drics prints Rust's shortest round-trip form, plus `.0`
  for whole numbers, which C's `printf` cannot do), `Str` methods, `sort` and `sort_by` (Rust's
  stable sort), `BigInt`, map printing, `==` and `<` on composite values, diagnostic rendering, the
  journal's JSON, and the `--allow` path checks (symlink resolution). The lowering decides per
  operation which side handles it.

### 5.3 Extending `tests/vm_fuzz.rs`

The generator already makes well-typed programs over Int, Bool, Str, lists, records, Option,
Result, tuples, enums and closures, with overflow, division by zero, bounds errors, contracts and
tests, and every program passes the checker. The change:

1. `outcome(prog, Engine::Native)`: emit C for `main` and for each test (a test is a function, and
   a generated `main` runs them in order and prints each result in the format `outcome` already
   uses). Compile at `-O0` and `-O2`, run, and capture stdout, stderr and the exit code. Compare
   with the VM's **rendered** outcome (the text `drics run` prints, as `diff_engines.py` compares),
   since the native binary has no `Diag` value to compare.
2. **Batch for speed**: compile 50 to 100 generated programs into one C file, each in its own
   namespace (`p17_main`), with a driver that runs them one by one in a child process, so an abort
   cannot hide the next program. At about 0.05 s per compile this gives tens of thousands of programs
   per hour on 12 cores. Over a week, that is millions, enough for G2's "a week of fuzzing".
3. **Both optimization levels and the sanitizers**: `-O0`, `-O2`, and `-O1 -fsanitize=address,
   undefined` with LeakSanitizer. An emitter that produces UB shows up as a sanitizer report, and a
   count that is never released shows up as a leak. A program whose `-O0` and `-O2` results differ
   means UB was emitted.
4. `cargo test` runs a fixed set of seeds (as the 300 VM seeds today) only when `cc` is available,
   and says so when it is not. That does not count as skipping a test: the runner cannot run the
   test, and it reports it. The long campaign runs nightly (PRODUCTION §4.1, "Backend vs
   interpreter").
5. `diff_engines.py` gets a third engine: every `.drc` file in the repository, built and run
   natively, compared with the VM. The planted-bug check of RESULTS.md (a wrong `<=`, operands read
   in place) is repeated against the emitter to show the fuzzer can find bugs there.

The generator also needs new parts: deeper recursion to reach R009, `Map`, `Float` printing, and
sharing followed by mutation (for copy-on-write and reuse), since those are where the native
memory model differs most from the VM's.

## 6. Recommendation and staged plan

**Recommendation: emit C (option 1.1), with the hot runtime inline in a C header and the subtle
runtime reused from the interpreter's Rust code as a static library. Keep the VM for `drics run`,
`drics test`, `--props` and the REPL. Change PLAN §5 from "Cranelift for debug, LLVM for release"
to "C for every native target; Cranelift reconsidered only if requiring a C compiler proves to be a
real barrier".** LLVM is still used, as clang, for the targets where it is the C compiler.

The work comes in 0.9.x patch releases, one concern each, and each one ends with `ab.py` numbers
and a clean fuzz run:

| Version | Delivers | Exit check |
|---|---|---|
| **0.9.5** | The **typed IR**: lowering keeps each register's static type, and the VM runs from it unchanged. `drics build app.drc -o app` for Int, Bool, Float and Unit, functions, `if`, `while`, `for ... in range`, `return`, and printing them, with R003, R004 and R009. A clean error when no C compiler is found, and a clean refusal for programs that use what is not yet supported (whole program, no mixing with the VM in one binary). `Engine::Native` in `vm_fuzz.rs`, behind `DRICS_FUZZ_NATIVE=1`, with the generator limited to the supported subset. | `fib` and `loop_sum` within 2x Rust; 10,000 fuzz programs with no mismatch at `-O0` and `-O2` |
| **0.9.6** | The memory model: `Str`, typed `List<T>`, records and tuples (flat and boxed), enums, `Option`, `Result`, `match`, `?`; reference counts with moves and borrowed parameters; copy-on-write; the leak check at exit; the `drics_rt` static library with float formatting and `Str` methods. | `records`, `listops`, `strings` and `parser` within 3x; LeakSanitizer clean on the fuzz run |
| **0.9.7** | `Map`, `Heap`, `BigInt`, closures with effect masks (R012), `map`, `filter`, `fold` and the other list methods, `sort`; contracts by profile (R001, R002); Perceus reuse; the full fuzz generator. | **All 10 bench/perf programs measured; geomean within 3x Rust** (the G2 number) |
| **0.9.8** | `Caps`: `--allow` baked into the binary (R015), the journal through `Caps` with traces shared with the VM, `drics test --native`, call paths in traces, `#line` for gdb and lldb. | The journal and sandbox tests in `tests/engines.rs` pass natively too |
| **0.9.9** | macOS (clang) and Windows (MSVC or clang-cl, with checked-arithmetic shims where `<stdckdint.h>` is missing); Wasm through wasi-sdk as tier 3; the one-week fuzz campaign. | The G2 report in `docs/gates/G2.md`: speed, a week of fuzzing, leaks |

Cranelift, an in-process backend, `own`/`borrow` and the K5 deferred-free queue are not on this
list. Each needs its own RFC once G2's report shows a need.

## Checklist (all required before acceptance)

- [ ] **Principles:** visible over implicit: no change to the language. The compiler teaches: the
  new "no C compiler" error must say how to install one on each OS, and point out that `drics run`
  works without one.
- [ ] **Reference:** a chapter on `drics build`, the build profiles and what `release` removes, to
  be drafted in 0.9.5.
- [ ] **Proof:** no typing or effect rule changes. The mask check for R012 implements the existing
  rule (theorem 5's capability elaboration). Memory safety comes from testing, as CORE_CALCULUS §5
  says.
- [ ] **AI:** no syntax change, so DricsBench is unaffected. Agents gain `drics build`.
- [ ] **Compatibility:** none broken. `drics run` is unchanged.
- [ ] **Cost:** run time 1.4x Rust (prototype geomean). Compile time 0.31 s at `-O0` for 19k
  C lines in parallel. Binaries from 17 KB plus the runtime. No new crate.
- [ ] **Security:** native code enforces `--allow` and R012 itself, so backend or runtime bugs become
  sandbox escapes. The fuzzing runs under ASan and UBSan, the runtime gets Miri where it is Rust,
  and the README keeps telling people to use an OS sandbox for hostile code.

## Alternatives

- **Do nothing**: stay on the VM and tune it. RESULTS.md's remaining ideas (register windows,
  skipping effect checks between pure functions) are worth perhaps 1.5 to 2 times more, which leaves
  about 10 times Rust. G2 fails.
- **A JIT** in the VM: the same code-generation problem as Cranelift, plus deoptimization, and it
  is impossible on iOS (PLAN §4.8: "no JIT on iOS"). No.
- **Cranelift first, as PLAN §5 says.** It avoids requiring a C compiler. But it brings the first
  25 to 40 crates, gives slower code than gcc or clang `-O2`, needs hand-written DWARF, has no Wasm
  output, and still needs a system linker. It is the right second backend if users without a C
  compiler turn out to matter.
- **LLVM linked in.** The same output as clang through C, with a very large dependency to build,
  pin and ship.
- **Hand-written backends.** Years of work per architecture, and too risky for one maintainer.
- **QBE** (an SSA backend in C, about 63 to 70% of gcc's speed): small, but an external tool like
  gcc, slower than gcc, and without Windows support. It gains nothing over emitting C.
- **Transpiling to Rust** instead of C: rustc is slower to compile, and the borrow checker gets in the
  way of reference-counted code (generated `unsafe` everywhere). It does remove the UB worry, and it
  would let the runtime inline. It was not measured; C was chosen for compile speed and for
  portability to every platform's C toolchain.

## Open questions for Hardik

1. **`map` and the benchmark.** Drics's `Map` is ordered, and Rust's bench uses a `HashMap`. The
   prototype is 2.7 to 3.4 times Rust here, while it beats Rust's `BTreeMap`. Should G2 compare
   like for like (change `map.rs` to `BTreeMap`)? Or should Drics add an unordered map (a language
   and library change, its own RFC), or try a faster ordered structure first?
2. **Change PLAN §5?** Replace "Cranelift for debug builds, LLVM for release" with "C through the
   system compiler for all native targets". This is a recorded decision, so only Hardik can change
   it.
3. **Requiring a C compiler.** Is "install a C compiler to use `drics build`" acceptable for 1.0's
   users (servers and command-line tools)? Alternatives: bundle one (as Zig bundles clang: tens of
   MB per platform), use `zig cc` when present, or add Cranelift later as a fallback.
4. **The runtime in Rust or in C.** Reusing the interpreter's Rust code as a static library makes
   semantics identical by construction, but it adds Rust `std` to every binary and needs a prebuilt
   library per target, shipped next to `drics` as Rust ships its `std`. A runtime written entirely
   in C is smaller and inlines, but it duplicates float formatting, sort and strings. Which one?
5. **How a native binary records a journal.** An environment variable (`DRICS_JOURNAL=record:t.json`),
   a reserved flag that the program then never sees, or only a build-time choice (`drics build
   --record`)? Should a release build be able to record at all?
6. **Generics compiled once in debug builds** (PLAN §5). With C, monomorphizing everything is much
   simpler. Should that goal be dropped, or kept for later if debug compile times demand it?
7. **The default profile of `drics build`**: `debug` (every contract checked, as on the VM) or
   `release` (only public `requires`)? This RFC proposes `debug` by default.
8. **Should Wasm wait for Phase 4**, or be offered in 0.9.9 as tier 3 through wasi-sdk?

## Risks

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| The emitter produces C with undefined behavior, and gcc or clang "optimize" it into a wrong answer | Medium | High | Only checked builtins for arithmetic, `-fno-strict-aliasing`, UBSan in every fuzz run, and a compare of `-O0` against `-O2` |
| The first emitter's code is much slower than the hand-written prototype (extra counts, boxed records) | High | Medium | Measure each pass with `ab.py`; flat records and moves come first because the prototype shows they matter most (1.3 to 1.85 times on `records`) |
| No C compiler on the user's machine, especially on Windows | Medium | Medium | A clear error with the install steps; `drics run` still works; Cranelift as a later fallback (open question 3) |
| Differences between C compilers (MSVC lacks `__builtin_*_overflow` and older versions lack `<stdckdint.h>`) | Medium | Low | A small portability header with intrinsics per compiler; CI on each tier-1 platform |
| Native and VM disagree in ways the fuzzer does not generate (float printing, Unicode, very deep recursion) | Medium | High | Reuse the Rust runtime code for those (Section 5.2); add generators for them; run all 1,548 `.drc` files through `diff_engines.py` |
| Memory bugs in the runtime break the sandbox's promise | Low | High | ASan and LeakSanitizer fuzzing, Miri on the Rust part, a small C part, and an external audit before 1.0 (PRODUCTION §14) |
| Users' binaries are not reproducible, because they depend on the C compiler version | Medium | Low | Record the compiler version in the build output; document pinning; the `drics` toolchain itself stays reproducible |
| `map`-like workloads keep G2 above 3x | Medium | Medium | Open question 1 |

## Sources

- Perceus: A. Reinking, N. Xie, L. de Moura, D. Leijen, [Perceus: Garbage Free Reference Counting
  with Reuse](https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse/),
  PLDI 2021, and the [technical report](https://microsoft.com/en-us/research/uploads/prod/2020/11/perceus-tr-v4.pdf),
  which describes Koka's C11 output compiled with gcc or clang; [Koka](https://github.com/koka-lang/koka/).
- Borrowed parameters: S. Ullrich and L. de Moura, "Counting Immutable Beans: Reference Counting
  Optimized for Purely Functional Programming", IFL 2019 (cited from general knowledge; not
  fetched this session).
- Cranelift performance: [LWN on Cranelift in rustc](https://lwn.net/Articles/964735) (2024);
  the CGO 2024 Umbra study, [engelke/2403-cgo.pdf](https://home.cit.tum.de/~engelke/pubs/2403-cgo.pdf);
  the [TPDE paper](https://arxiv.org/pdf/2505.22610); the Rust project goals
  [production-ready cranelift (2025h2)](https://rust-lang.github.io/rust-project-goals/2025h2/production-ready-cranelift.html)
  and [improve cg_clif performance (2026)](https://rust-lang.github.io/rust-project-goals/2026/improve-cg_clif-performance.html);
  the [Bytecode Alliance Zulip thread comparing Cranelift and LLVM](https://bytecodealliance.github.io/zulip-archive/stream/217117-cranelift/topic/Comparisons.20between.20cranelift.20and.20LLVM.3F.html);
  [Using rustc_codegen_cranelift for debug builds](https://blog.rust-lang.org/inside-rust/2020/11/15/Using-rustc_codegen_cranelift/).
  The 2020 Cranelift paper (arXiv 2011.13127) is cited through the Zulip thread and was not fetched.
- Cranelift's dependencies: [cranelift-codegen 0.139.0 Cargo.toml on docs.rs](https://docs.rs/crate/cranelift-codegen/latest/source/Cargo.toml).
- Zig's own backend: [Zig devlog 2025](https://ziglang.org/devlog/2025/),
  [Mitchell Hashimoto, "Zig builds are getting faster"](https://mitchellh.com/writing/zig-builds-getting-faster),
  and the macOS default reversal on a [Codeberg mirror](https://codeberg.org/direct/zig) (not confirmed
  against the release notes).
- QBE: [c9x.me/compile](https://c9x.me/compile) and the [1.3 release notes](https://c9x.me/compile/release/qbe-1.3.html).
- C as a backend elsewhere: [Nim backends](https://nim-lang.org/docs/backends.html),
  [Making stand-alone programs with Lean 4](https://leanpub.com/read/learninglean4/making-stand-alone-programs-with-lean-4).
- Wasm from C: [wasi-sdk](https://github.com/webassembly/wasi-sdk),
  [Component Model: C tooling](https://component-model.bytecodealliance.org/language-support/c.html),
  [wasi.dev languages](https://wasi.dev/languages).
- C23 checked arithmetic (`<stdckdint.h>`) and the `#line` directive are from the C standard, cited
  from general knowledge.
- Drics: docs/PLAN.md §§1, 4.4, 5, 6 and 8; docs/PRODUCTION.md §§4, 6 and 12 to 14;
  docs/CORE_CALCULUS.md theorems 4 to 6; bench/perf/RESULTS.md and RESEARCH.md; RFC 0007 (sandbox and
  journal) and RFC 0008 (`--props`).
