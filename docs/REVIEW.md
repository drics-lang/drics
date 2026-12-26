# Design review of PLAN.md (draft 1)

*December 22, 2026. Reviewed from three angles: language design, system architecture, and runtime and
kernel-level design. Each finding has a severity and the change made in [PLAN.md](PLAN.md) draft 2.*

- **Blocker**: the design cannot work as written.
- **Major**: it would work, but badly, or it contradicts another part of the plan.
- **Minor**: unclear, or a smaller cost.

## Summary

The direction holds up: value semantics, tracked effects, contracts, and reference counting fit together
well. Draft 1 had three blockers. Higher-order functions had no effect story. There was no foreign function
interface, although every platform needs one. And "no async/await" could not be delivered on the web. It
also promised too many backends and platforms for the team size, and its runtime claims ("no pauses",
"faster than Go", "panic aborts the task") were not backed by a mechanism.

| # | Area | Severity | Finding | Change in draft 2 |
|---|---|---|---|---|
| L1 | Language | **Blocker** | No effect polymorphism | Effect variables on function parameters |
| L2 | Language | Major | Three undefined mechanisms for effects | One mechanism: implicit capabilities |
| L3 | Language | Major | `?` across different error types is undefined | Explicit conversions |
| L4 | Language | Major | Only `Int` and `Float` | Fixed-width integers, `F32`, `Bytes` |
| L5 | Language | Major | The memory model contradicts itself on cycles | Only `Shared<T>` can form cycles |
| L6 | Language | Minor | Named impls break collection coherence | Dropped from 1.0 |
| L7 | Language | Minor | `Str.len` is ambiguous and O(n) | `byte_len` and `char_count` |
| L8 | Language | Minor | Release-mode contract checking is vague | Three named build profiles |
| A1 | Architecture | Major | Four code generators | Two: Cranelift and LLVM |
| A2 | Architecture | **Blocker** | No foreign function interface | C ABI FFI in Phase 2, as an effect |
| A3 | Architecture | Major | Backends may disagree on semantics | IR semantics, reference interpreter, differential fuzzing |
| A4 | Architecture | Major | Roadmap too optimistic for every platform | 1.0 is server and CLI only |
| A5 | Architecture | Minor | No debugger or profiler support | DWARF and source maps in Phase 2 |
| A6 | Architecture | Minor | Packages, ABI and cross-compiling unstated | Source packages, bundled linker |
| K1 | Runtime | **Blocker** | "No function coloring" cannot work on the web | Effects drive a compiler transform |
| K2 | Runtime | Major | Atomic reference counts would be slow | Thread-local by default, atomic only when shared |
| K3 | Runtime | Major | "Panic aborts the task" needs unwinding | Panic aborts the process in 1.0 |
| K4 | Runtime | Major | Go-style growable stacks need pointer maps | Reserved stacks with guard pages |
| K5 | Runtime | Major | "No pauses" is not true for reference counting | Deferred freeing, and a corrected claim |
| K6 | Runtime | Minor | Race freedom needs a defined mechanism | Auto-derived `Send`, restricted atomics |
| K7 | Runtime | Major | Kernels and embedded systems were not addressed | `core` / `alloc` / `std` layers; freestanding later |
| K8 | Runtime | Major | Performance targets had no basis | Staged, measured targets |

## Language design

### L1. No effect polymorphism (Blocker)

Draft 1 gives closures effect types but no way to write `map`. A `map` over a list must have the effects of
the function passed to it. Without effect variables, `map` is either pure, so it can't take a printing
closure, or declares every effect, so every caller inherits them all. Every functional-style API hits this:
iterators, callbacks, retry helpers and `scope.spawn`.

**Status:** prototyped in 0.2 (December 2026); see README.md, "Enums, function values and maps".

**Change:** a function-typed parameter can name an effect variable, and the function inherits it:

```drics
fn map<T, U>(xs: List<T>, f: fn(T) -> U uses e) -> List<U> uses e
```

The compiler infers `e` at each call site as a set of effects. There are no effect rows to write, and
library authors write `uses e` only on higher-order functions. Koka shows that this is sound. The
restricted form, where sets are unions and there are no handlers, is simpler to check and explain.

### L2. Three undefined mechanisms (Major)

Draft 1 describes "handlers only for testing", "effect providers", and "capabilities that restrict
libraries" without saying how any of them work, or whether they are the same thing.

**Change:** there is one mechanism. **An effect is an implicit capability parameter.**

- `uses Io` means that the function receives a hidden `Io` value. `main` receives the real ones from the runtime.
- **Fakes for tests** are other values: `test "checkout" with Db = FakeDb.new() { ... }` passes a different `Db`.
- **Restricting libraries** is a static check: a package's manifest lists its effects, and the build fails if the code needs more.
- **Cost:** marker effects such as `Io` compile to nothing. Effects with state, such as `Db`, cost one hidden pointer.

This is the capability-passing approach used by Effekt and by Scala 3's capture checking. It gives
dependency injection and sandboxing without algebraic handlers, and with no runtime cost for marker effects.

### L3. `?` across error types (Major)

`?` on a `Result<T, DbError>` inside a function that returns `Result<T, AppError>` is undefined. In
practice this decides whether error handling feels easy or tedious.

**Change:** `?` converts errors only through an explicit `impl From<DbError> for AppError`. There are no
implicit conversions and no catch-all error type in 1.0. The compiler's fix suggestion generates the
`impl` or the enum variant.

### L4. Only `Int` and `Float` (Major)

A language that aims for Rust-like efficiency needs exact-width integers for binary formats, networking,
graphics, hashing and FFI. Without them, `Bytes`, `u8` buffers and C structs cannot be expressed.

**Change:** `I8` to `I64`, `U8` to `U64`, `F32` and `F64`. `Int` is `I64` and `Float` is `F64`, so
ordinary code is unchanged. Add `Bytes`. Conversions are explicit: widening always succeeds, and narrowing
returns `Option` (`n.to_u8()`). Wrapping arithmetic is available through named methods.

### L5. Cycles (Major)

Draft 1 says both "value semantics everywhere" and "records cannot reference themselves through strong
references", which are different models. Under pure value semantics, values are immutable once shared
and copied when written, so **cycles cannot form**. Recursive types such as trees are fine.

**Change:** only the one reference type, `Shared<T>` (mutable through a lock or a cell), can create a
cycle. The compiler rejects a `Shared<T>` whose type can reach itself, and suggests `Weak<T>` or an arena
with indices. Everything else is acyclic by construction, so reference counting never leaks.

### L6. Named impls (Minor)

Rattle allows several impls of a trait for one type. A `Map` built with one `Hash` impl and searched
with another silently fails, which is Haskell's coherence problem.

**Change:** 1.0 has one impl per trait and type, with Rust's orphan rule. Named impls are reconsidered
later, and only if the impl becomes part of the collection's type.

### L7. String length (Minor)

The prototype's `Str.len()` counts characters, which is O(n). Bytes would be O(1) but confusing for
non-English text.

**Change:** there is no `len` on `Str`. Instead `byte_len()` is O(1) and `char_count()` is O(n), so the
cost is in the name. The prototype will follow.

### L8. Contracts in release builds (Minor)

"Checked where not proven, configurable" doesn't say what ships.

**Change:** three profiles.

- `debug`: every contract is checked.
- `release`: `requires` of public functions is checked, since callers in other packages are untrusted, and internal contracts are off.
- `proved`: functions marked `proved` have no runtime checks.

## Architecture

### A1. Four code generators (Major)

Draft 1 plans an interpreter, Cranelift, LLVM and a custom Wasm encoder. LLVM already targets wasm32,
iOS and Android, and a second Wasm path doubles the testing for no gain.

**Change:** there are two code generators. **Cranelift** produces fast native debug builds. **LLVM**
produces release builds and every other target, including Wasm. The interpreter runs on the same IR.

### A2. No foreign function interface (Blocker)

No platform works without calling C, and through it Swift and Kotlin: system calls on Windows and macOS,
SQLite, TLS, graphics, and the OS UI toolkits. Draft 1 never mentions FFI. It also undermines the
capability story, because foreign code can do anything.

**Change:** a C ABI FFI arrives in Phase 2, behind a new effect, **`Unsafe`**. Any function or package that
calls foreign code declares `uses Unsafe`, so the restriction in L2 also covers FFI, and an application
must explicitly allow a dependency's `Unsafe`. Swift, Kotlin and JavaScript bridges build on the C ABI.

### A3. Backends may disagree (Major)

With an interpreter and two compilers, a program can behave differently in tests and in production.

**Change:** semantics are defined on the Drics IR, and the IR interpreter is the reference. Continuous
integration runs differential fuzzing of each backend against the interpreter, the technique that Rattle
uses for its backend.

### A4. Roadmap (Major)

Draft 1 estimates 27 to 43 months for a compiler, a runtime, backend, web and mobile, and a UI layer, with
2 or 3 engineers. Go, Swift, Kotlin and Rust each took 5 or more years and much larger teams to reach that
breadth.

**Change:** **Drics 1.0 targets servers and command-line tools only** (Phases 1 to 3, about 18 to 24
months). Web and mobile are 2.0. The `view` UI layer is a separate project that starts only if 1.0 has users.

**Superseded on December 26, 2026** by Hardik's decision that 1.0 covers every field (backend, web,
mobile and desktop, AI/ML, IoT, robotics), with no beta until then and small 0.9.x releases meanwhile
(PLAN.md, "The 1.0 scope"). The risk this review named, breadth for a very small team, still holds:
the answer is many small releases, each with its tests, rather than a shorter list.

### A5. Debugging (Minor)

There is no mention of debuggers, stack traces or profilers.

**Change:** DWARF line tables from the first native build in Phase 2, symbolized stack traces when a program
aborts, and Wasm source maps in Phase 4.

### A6. Packages and cross-compiling (Minor)

**Change:** packages are distributed as source, with no stable binary ABI, as in Go and Cargo. A lock file
records hashes, and builds are reproducible. The toolchain bundles LLD and the target headers, so
cross-compiling needs no system toolchain, as in Zig.

## Runtime and kernel-level design

### K1. "No function coloring" on the web (Blocker)

Draft 1 relies on an M:N scheduler with lightweight stacks, so a blocking call simply parks the task. On
native platforms this works. In the browser, the main thread can't block, and switching Wasm stacks needs
JavaScript Promise Integration (JSPI). JSPI ships in Chromium (Chrome and Edge 137, May 2025). Firefox
and Safari support was **not confirmed** in this review: reports mention a Firefox intent to ship and a
Safari beta, but neither was checked against official sources.

**Change:** effects make the coloring automatic. The compiler already knows which functions can suspend:
those that use `Net`, `File`, `Clock.sleep` or task waits, directly or through `uses e`. On targets without
stack switching, the compiler turns exactly those functions into state machines, as Kotlin does for
`suspend` functions. Where JSPI exists it uses that instead. The programmer never writes `async`, and the
cost falls only on functions that can actually wait.

### K2. Atomic reference counting (Major)

If any value might cross threads, every count must be atomic, which costs several times more than a
plain increment on every copy.

**Change:** reference counts are **thread-local and non-atomic by default**. When a value is sent to
another task, the runtime marks its graph as shared, and only shared objects use atomic operations. This
is Koka's approach, and it is safe because shared values are immutable.

### K3. Panics (Major)

"Panic aborts the task" requires unwinding the task's stack to release reference counts and locks.
Draft 1 plans no unwinding, and unwinding adds code size and blocks some optimizations.

**Change:** **in 1.0, a panic aborts the process** with a stack trace, as in Rattle. Servers rely on
process supervision. Isolating tasks, for example by giving each task its own memory region, is
reconsidered after 1.0.

### K4. Task stacks (Major)

Go's small, growable stacks work by copying stacks and rewriting pointers with precise stack maps. Drics's
`borrow` and `inout` references can point into stacks, which makes copying hard.

**Change:** each task reserves a fixed virtual range, 256 KiB by default and configurable, which the OS
commits lazily, with a guard page. On 64-bit systems, a million tasks need only address space. A stack
overflow hits the guard page and aborts with a message. Blocking system calls and FFI hand off the OS
thread, as Go does.

### K5. "No pauses" (Major)

Reference counting has no global pauses, but dropping the last reference to a large structure frees all of
it at once, which takes O(n) time.

**Change:** large frees go to a deferred queue that is drained in bounded steps. The claim is now **no
global, stop-the-world pauses**. A free costs time in proportion to what is freed, and is deferred when large.

### K6. Data races (Minor)

**Change:** a `Send` marker is auto-derived. A value is `Send` if it is immutable, or a `Shared<T>` with a
lock. Safe code gets only sequentially consistent and acquire/release atomics; relaxed atomics need `Unsafe`.

### K7. Kernels and embedded systems (Major, scope)

The original goal was "every platform". Draft 1 assumes an OS, an allocator and a scheduler everywhere.

**Change:** the standard library has three layers, as in Rust. **`core`** has no allocator, runtime or OS.
**`alloc`** adds reference-counted collections. **`std`** adds the OS, tasks and I/O. Freestanding targets
such as kernels and firmware are **not a 1.0 goal**, but the layering keeps them possible, and robotics in Phase 7 depends on it. A later
`#[no_alloc]` check would let interrupt handlers prove that they don't allocate.

### K8. Performance targets (Major)

"Within 1.5x of Rust and faster than Go" was not justified. Reference counting, overflow checks and
bounds checks all cost time, and Swift, which uses automatic reference counting, is often slower than Go.

**Change:** targets are staged and measured. Phase 2: within 3x of Rust. Phase 3: comparable to Go and
Swift on a public benchmark set. Phase 8: within 1.5x of Rust using `own`/`borrow` in hot code.

## What the review did not cover

- **No formal proofs** were attempted. The soundness of `uses e` inference and of the capability encoding
  rests on Koka's and Effekt's published results, and Drics's restricted version still needs its own proof
  or a mechanized model.
- **No benchmarks** were run. The memory and performance numbers come from published papers, not from
  Drics.
- **Browser support for JSPI** in Firefox and Safari needs checking against the browsers' official sources.

## Sources

- [JSPI on Web Platform features explorer](https://web-platform-dx.github.io/web-features-explorer/features/wasm-jspi), [caniuse](https://caniuse.com/wf-wasm-jspi), [Chromium intent to ship](https://groups.google.com/a/chromium.org/g/blink-dev/c/w_jCD4gf7Bc), [Mozilla intent to ship](https://groups.google.com/a/mozilla.org/g/dev-platform/c/8cOxM-dWaNs), [WebKit bug 283054](https://bugs.webkit.org/show_bug.cgi?id=283054)
- [Rattle threat model](https://github.com/anthropics/rattle/blob/HEAD/rattle/docs/THREAT_MODEL.md), on panics that abort and fuzzing the backend against an interpreter
- [Perceus](https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse/), on reference counting with reuse
- Effekt, Scala 3 capture checking, Go's runtime and Kotlin coroutines are cited from general knowledge, not from sources checked during this review.
