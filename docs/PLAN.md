# Drics: language plan

*Draft 2, December 22, 2026, revised after the design review in [REVIEW.md](REVIEW.md), and updated the same day for prototype 0.5 (static types and generics). Drics is a language by Neodrics Technologies; it was called Neodra until December 22, 2026 (the command is `drics`, files end in `.drc`).*

*How Drics gets built, tested, secured and released is in [PRODUCTION.md](PRODUCTION.md). The formal model of effects is [CORE_CALCULUS.md](CORE_CALCULUS.md).*

## 1. Goal

One language for backend, frontend, mobile and desktop apps, command-line tools, AI and machine learning, and robotics (Section 4.8 says what each needs). **Drics 1.0 covers all of these fields**: backend and command-line tools, web frontend, mobile and desktop apps, AI and machine learning, IoT and robotics (Hardik's decision of December 26, 2026, which replaces review A4's servers-only 1.0; see "The 1.0 scope" below). Until every field is ready, releases stay small 0.9.x steps (0.9.26, 0.9.27, …), and there is no beta. The language is:

1. **Easy to read and write, for people and for AI.** It has a small grammar, one obvious way to do each thing, and no hidden behavior.
2. **Fast and light.** It compiles ahead of time to native code or WebAssembly, with no virtual machine, a small runtime, and no stop-the-world pauses.
3. **Safe by default.** Memory safety, no null, no exceptions, overflow checks, and side effects that are visible in every signature.
4. **Checkable.** Contracts state what code promises, and the toolchain checks them: at run time at first, and by proof where it matters.

### The 1.0 scope (decision of December 26, 2026)

Hardik's words: "we go in 1.0 when we have a all ready not only backend so till that do not enter in
beta also keep incression micro steps version". So:

- **One language for every field.** 1.0 ships only when Drics is usable for backend services, web
  frontends (the work people do today with React, Next.js or Blazor), mobile and desktop apps (today
  Swift, SwiftUI, Kotlin and Jetpack Compose), AI and machine learning, IoT and embedded devices, and
  robotics. Phases 1 to 7 below are all 1.0; only Phase 8 (self-hosting, proofs) comes after.
- **Few tokens.** Code and the messages between Drics and AI models (prompts, tool calls,
  diagnostics, model APIs) should take as few tokens as possible. DricsBench measures it (cost per
  task against Python and Go) and every field adds its own tasks.
- **Secure, compact, easy.** Effects and capabilities on every target, small binaries, one obvious
  way to do each thing, and a language that people from any of these communities can learn quickly.
- **Versions.** Every release is one small step: 0.9.26, 0.9.27, … (SemVer allows 0.9.100 and up).
  No 1.0.0-beta until every field above is ready and Hardik says so. Earlier decisions that named the
  G3 candidate 1.0.0-beta.1 wait for that point.
- **The language stays frozen** (no new syntax) except what the standard library or a new field needs
  and Hardik approves, field by field, through the RFCs: 0003 (web and UI), 0004 (embedded and
  real-time), 0005 (FFI and robotics), 0006 (Python interop and tensors).

### Non-goals

- Beating hand-tuned C or Rust in every benchmark. Targets are staged and measured: see Section 8.
- Kernels, firmware and other freestanding targets in 1.0. The library is layered so they stay possible later (Section 4.4).
- Supporting every programming paradigm. Drics is deliberately small.
- Full formal verification of every program. Proof is optional and for critical code, as in Section 4.6.

## 2. What the research says

### 2.1 Languages to learn from

| Language | What to take | What to avoid |
|---|---|---|
| **Go** | Fast compiler, one formatter, one toolchain, easy concurrency, small static binaries | GC pauses, `nil`, errors that are easy to ignore |
| **Rust** | Ownership, `Result` and `?`, exhaustive `match`, Cargo | Lifetime annotations and borrow-checker friction, slow compiles, macro complexity |
| **Swift** | Value semantics, automatic reference counting, generics that need not be monomorphized | Slow type checker on complex expressions, weak story off Apple platforms |
| **Kotlin Multiplatform, Dart/Flutter** | One codebase for all platforms, and Flutter's own renderer | A GC or VM on every platform |
| **Zig** | Fast debug backends alongside LLVM, data-oriented compiler design | Manual memory management |
| **Koka** | Effect types in signatures; Perceus reference counting, which reuses memory in place | Research-level complexity in its full handler system |
| **Mojo** | Python-like syntax with systems speed. Version 1.0 shipped and the compiler was fully open-sourced in August 2026 | It is focused on AI and GPUs, not apps |
| **Anthropic's Rattle (Dec 2026)** | `requires`/`ensures` contracts, `#[total]` and `#[never_panics]`, a Rust dialect that starts without proofs, specs kept separate from proofs | Proof effort on every operator, and only x86-64 Linux. It is a research preview, not maintained, and not for production |

### 2.2 Findings that shape the design

- **Reference counting can compete with garbage collection.** Koka's Perceus paper reports a purely functional tree benchmark within about 10% of in-place C++. A 2023 OCaml study notes that no same-compiler comparison with a GC existed yet, so this is promising but not settled. *Decision:* use Perceus-style reference counting with reuse, and keep measuring.
- **Effect systems are still mostly research.** Koka and OCaml 5 implement full handlers, but mainstream languages mostly *track* effects without user-defined handlers. Rattle's authors list "unify these with an effect system" as an open question. *Decision:* Drics tracks effects in signatures and implements each effect as an implicit capability parameter (Section 4.2). That gives test fakes and library sandboxing without algebraic handlers, which stay out of scope.
- **WebAssembly is ready for the web but split for servers.** WASI 0.3 (async) was ratified in June 2026, but browsers still reach the DOM through JavaScript glue, and the Component Model is not native in browsers. *Decision:* target core Wasm through LLVM with a thin JavaScript bridge for the web, and WASI components on servers and at the edge.
- **Stack switching on the web is not universal.** JavaScript Promise Integration (JSPI) ships in Chrome and Edge 137; Firefox and Safari support was not confirmed. *Decision:* the compiler uses effects to find the functions that can suspend, and turns only those into state machines where JSPI is missing (Section 4.5).
- **AI writes popular languages much better.** Multi-language benchmarks such as Multi-LCB (ICLR 2026) report large gaps between languages and overfitting to Python. A new language starts with no training data. *Decision:* keep the syntax close to Rust, Swift and Go so that knowledge transfers; ship a short reference and an agent skill with the toolchain, as Rattle does; and make every error carry a fix in JSON so an AI can learn from the compiler.
- **Verification scales only with small specs.** Rattle's zlib proves three implementations against one 500-line specification. *Decision:* proofs in Drics are opt-in per function, and contracts use normal Drics syntax, not a separate proof language.

## 3. Design principles

1. **Visible over implicit.** Effects, errors, mutability and conversions appear in the code.
2. **One way.** Each feature has one spelling. The formatter has no options.
3. **Local reasoning.** You can understand a function from its signature and body alone. There are no globals and no action at a distance.
4. **The compiler teaches.** Every error has a stable code, a location, an explanation and a fix, in text or JSON.
5. **Pay for what you use.** Safety checks are on by default, and contracts or proofs remove them where they are proven unnecessary.

## 4. The language

The prototype in this folder implements the core of 4.1 to 4.3: since 0.5 that includes static types with local inference and generics with the built-in bounds `Eq`, `Ord` and `Key` ([RFC 0001](../rfcs/0001-static-types.md)). The rest is the target design.

### 4.1 Syntax and types

- Braces and newlines, keywords `fn`, `let`, `mut`, `type`, `match`, `test`, `uses`, `requires`, `ensures`, and `and`/`or`/`not`. About 30 keywords in total.
- `Int` (= `I64`) and `Float` (= `F64`) for everyday code, plus `I8`–`I64`, `U8`–`U64`, `F32` and `Bytes` for binary data and FFI (review L4). All integer arithmetic is overflow-checked; narrowing returns `Option`, and wrapping math uses named methods.
- `Bool`, `Str` (UTF-8, with `byte_len()` in O(1) and `char_count()` in O(n), and no ambiguous `len`), `List<T>`, `Map<K, V>`, `Set<T>`, `Option<T>`, `Result<T, E>`.
- **Records** (`type`) and **enums** with data (`enum Shape { Circle(r: Float), Square(side: Float) }`).
- **Generics** (`fn max<T: Ord>(a: T, b: T) -> T`), **done in prototype 0.5** with a fixed set of built-in bounds, `Eq`, `Ord` and `Key`, joined with `+`; records and tuples derive `Ord` field by field (RFC 0001). **Traits** for shared behavior come later, as a separate decision once real programs show a need: one impl per trait and type, with Rust's orphan rule (review L6).
- **Type inference** inside functions, bidirectional and local, with no let-generalization; signatures are always written out, so both people and AI can read them. **Done in prototype 0.5**: every type is checked before running (E101–E106).
- **Closures** (`items.map(fn(i) { i.price })`), whose effects are part of their type, written `Fn(Item) -> Int uses Io`. Higher-order functions use **effect variables**: `fn map<T, U>(xs: List<T>, f: Fn(T) -> U uses e) -> List<U> uses e`, with `e` inferred at each call (review L1). Prototype 0.2 implemented this syntax without the generics; prototype 0.5 adds the generics, and every function value now has a static type, so its effects are known statically (W003 retired; Reference errata E37 lists the containers where this still fails). See README.md.
- **Modules**: one file is one module; `import shop.cart` for imports; `pub` for exports.

### 4.2 Effects

- The built-in effects are `Io`, `File`, `Net`, `Clock`, `Env`, `Random`, `Db` and `Unsafe` (foreign code and raw memory). A function without `uses` is pure.
- A caller must declare every effect of the functions it calls. The compiler reports a missing effect with a fix, and warns about unused ones.
- Contracts and `const` evaluation can only use pure code.
- **One mechanism (review L2): an effect is an implicit capability parameter.** `main` receives the real capabilities from the runtime and passes them down invisibly. Marker effects such as `Io` compile to nothing; effects with state such as `Db` cost one hidden pointer.
- **Test fakes** are just other capability values: `test "checkout" with Db = FakeDb.new() { ... }`. No mocking framework is needed.
- **Library sandboxing** is a static check: each package's manifest lists its effects, and the build fails if its code needs more. A dependency that uses `Unsafe` must be explicitly allowed by the application. This is the main defense against supply-chain attacks.

### 4.3 Errors and contracts

- `Result<T, E>` and `?`. `?` converts between error types only through an explicit `impl From<DbError> for AppError`, which the compiler can generate as a fix (review L3).
- `panic` is only for bugs, and **in 1.0 it aborts the process** with a stack trace; servers rely on process supervision (review K3).
- `requires` and `ensures` in plain Drics expressions, checked according to the build profile (review L8). `debug` checks every contract. `release` checks the `requires` of public functions, since callers in other packages are untrusted. `proved` functions have no runtime checks.
- Function guarantees `#[total]` (always returns, never panics) and `#[never_panics]`, taken from Rattle.
- Type invariants: `type Even { n: Int } invariant n % 2 == 0`.

### 4.4 Memory

- **Value semantics** everywhere, as in the prototype: assigning a list copies it, logically.
- **Perceus-style reference counting** makes copies cheap: values are shared until written, and a value with one owner is updated in place.
- **Cycles cannot form from values (review L5).** Shared values are immutable and copied when written, so only the one reference type, `Shared<T>`, could create a cycle. The compiler rejects a `Shared<T>` whose type can reach itself, and suggests `Weak<T>` or an arena with indices.
- **Thread-local counts (review K2).** Reference counts are plain, non-atomic increments by default. When a value is sent to another task, its graph is marked shared, and only shared objects use atomic operations.
- **Opt-in ownership** (`own`, `borrow`, `inout`) for hot code removes reference counting where it matters, without lifetime annotations, following Hylo's mutable value semantics.
- **No GC and no stop-the-world pauses (review K5).** Freeing costs time in proportion to what is freed, and frees of large structures go to a deferred queue that is drained in bounded steps.
- **Library layers (review K7):** `core` has no allocator, runtime or OS; `alloc` adds the collections; `std` adds the OS, tasks and I/O. This keeps kernels and firmware possible after 1.0.

### 4.5 Concurrency

- **Structured concurrency:** `task.spawn` inside a `scope { }` that waits for all of its tasks, so tasks cannot leak.
- **No function coloring for the programmer (review K1).** On native targets, the runtime schedules lightweight tasks M:N, as in Go, and a blocking call parks the task. Each task reserves a fixed stack, 256 KiB by default, that the OS commits lazily, with a guard page that turns overflow into a clean abort (review K4). Blocking system calls and FFI hand off the OS thread.
- **On the web**, the compiler knows from effects which functions can suspend. It uses JSPI where the browser has it, and otherwise turns exactly those functions into state machines. Only functions that can really wait pay the cost.
- **Data races are compile errors (review K6):** an auto-derived `Send` marker allows only immutable values and `Shared<T>` with a lock to cross between tasks. Safe code gets sequentially consistent and acquire/release atomics; relaxed atomics need `Unsafe`.
- **Channels** and a deadlock-avoiding lock ordering, following Rattle's leveled locks, as later work.

### 4.6 Proofs (optional, later)

- Mark a function `proved` and the compiler must prove its contracts instead of checking them at run time.
- The steps before that are [RFC 0008](../rfcs/0008-verified-contracts.md) (draft): property tests generated from contracts first, then type invariants, then an optional, tiered SMT check that reports each clause as proved, checked at run time, or a counterexample.
- Start with an SMT solver (Z3 or cvc5) for arithmetic, bounds and simple data, in the style of Dafny or Verus. Proofs the solver cannot find are written as `lemma` blocks in Drics syntax.
- Proofs cover the source and the Drics IR. They do not extend to machine code, as Rattle's do, because Drics uses LLVM; that trade-off is stated in the documentation.

### 4.7 Platforms

| Platform | Output | UI and access |
|---|---|---|
| Linux, macOS, Windows | Native executable through LLVM; Cranelift for debug builds | Standard library: files, processes, sockets, HTTP |
| Backend and edge | Native, or a WASI 0.3 component | `server` blocks, built-in HTTP and SQL clients |
| Web | Core Wasm through LLVM, plus a generated JavaScript bridge | A `view` UI layer that renders to the DOM |
| iOS, Android | Native library through LLVM | The same `view` layer mapped to SwiftUI and Jetpack Compose, or a custom renderer as in Flutter |

Every platform calls native code through a **C ABI foreign function interface**, which arrives in Phase 2 behind the `Unsafe` effect (review A2). The Swift, Kotlin and JavaScript bridges build on it.

The `view` layer comes last. Until then, Drics can share business logic with existing UI code through
generated Swift, Kotlin and TypeScript bindings, which is the approach that Kotlin Multiplatform proved.

### 4.8 Fields of use

No language wins in every field on day one, and each field below has a strong incumbent. Drics's plan is to
be good enough in each one, and better where its core design helps: effects, contracts, predictable memory
without a garbage collector, and one type system end to end.

| Field | What it needs | What Drics provides | Where Drics's design helps | Release |
|---|---|---|---|---|
| **Backend** | Fast I/O, concurrency, databases, HTTP, small deployments | Lightweight tasks, `server` blocks, SQL and HTTP clients, static binaries, WASI components | Effects show which code touches the database or network; capability sandboxing of dependencies | 1.0 |
| **Command-line tools** | Fast start-up, single binary, files and processes | Native binaries with no runtime to install | No garbage-collector or VM start-up cost | 1.0 |
| **Frontend (web)** | DOM access, small bundles, fast first load | Wasm through LLVM, generated JavaScript bridge, then the `view` layer | Types and validation shared with the backend, with no duplicated code | 1.0 |
| **App development (mobile, desktop)** | Native look, battery and memory efficiency, store rules (no JIT on iOS) | Ahead-of-time native code, Swift and Kotlin bindings, then `view` on mobile and desktop | Reference counting gives steady memory use and no collector pauses during animation | 1.0 |
| **AI and machine learning** | Tensors, GPUs, automatic differentiation, and above all the Python ecosystem | Python interop first (call PyTorch and NumPy, and export Drics functions to Python), then a `Tensor<F32, [B, N]>` type with shapes checked at compile time, automatic differentiation, and GPU kernels through LLVM's NVPTX and AMDGPU targets or MLIR | Shape errors become compile errors; effects keep model code pure and reproducible; production inference ships without a Python runtime | 1.0 |
| **Robotics** | Real-time control loops, determinism, embedded chips, ROS 2, sensor and unit safety | A real-time profile in which marked functions cannot allocate, lock or block; units of measure (`Meters`, `Seconds`, `Radians`) checked by the compiler; `core` on ARM Cortex-M and RISC-V; ROS 2 bindings through the C FFI | No collector pauses, frees are deterministic, and contracts on control code can be proved | 1.0 |
| **IoT** | Small devices, low power, secure updates, sensor protocols (MQTT, BLE) | `core` without an allocator on microcontrollers, WASI on gateways, compact messages | Effects show which code talks to the network or the hardware; a device firmware can be denied `Net` entirely | 1.0 |
| **AI agents and tool use** | Calling model APIs, sandboxing generated code | HTTP and JSON in `std`; effects and capabilities | Code an AI writes can be run with only the capabilities that you grant, such as no `Net` and no `File` | 1.0 |

Three features exist only for these fields, and each is added only when its field's phase starts:

- **Units of measure** (from F#): `let speed: F64<Meters / Seconds> = distance / time`. Adding meters to seconds is a compile error. They cost nothing at run time.
- **The real-time profile**: `#[realtime] fn control_step(...)` must not allocate, lock, block or call anything that might. It is checked with the same machinery as effects, so `Alloc` and `Block` become internal effects that the checker tracks.
- **Shape-checked tensors**: `Tensor<F32, [Batch, 784]>`, with dimensions as type-level values, and matrix multiplication checking that the inner dimensions agree.

**What Drics will not try to do:** replace PyTorch or the Python research ecosystem, or ROS 2 itself.
Drics calls into them and exports to them. The goal is to write the parts around them, such as production
inference, robot control code and data pipelines, in one safe, fast language.

## 5. Toolchain architecture

```
source ─► lexer ─► parser ─► AST ─► name resolution ─► type inference ─► effect check
                                                                              │
       ┌──────────────────── Drics IR (SSA, typed, contracts attached) ◄──────┘
       │
       ├─► IR interpreter ..... the reference semantics; tests, REPL, scripts
       ├─► Cranelift .......... fast native debug builds, hot reload
       └─► LLVM ............... release builds, and every other target: Wasm, iOS, Android
```

- **Two code generators, not three (review A1).** LLVM already targets Wasm, iOS and Android, so there is no separate Wasm encoder.
- **One reference semantics (review A3).** The Drics IR has defined semantics, the IR interpreter implements them, and continuous integration fuzzes each backend against the interpreter, as Rattle does for its backend.
- **Debuggable from the start (review A5):** DWARF line tables in the first native build, symbolized stack traces on abort, and Wasm source maps in Phase 4.
- **Packages as source (review A6):** no stable binary ABI, a lock file with hashes, reproducible builds, and a bundled LLD linker with target headers for cross-compiling, as in Zig.
- **Written in Rust** first. Rewrite in Drics once the language can comfortably host a compiler (Phase 8).
- **Incremental queries** (the `salsa` approach) from the start, so that the editor server and the compiler share one engine. Target: under 100 ms from an edit to an error.
- **Generics are compiled once in debug builds** (passing sizes and functions at run time, as Swift does) and specialized in release builds. This keeps debug compiles fast.
- **One command, `drics`**: `run`, `test`, `check`, `fmt`, `build --target web|ios|android|linux`, `add` for packages, and `lsp` for editors.
- **Every diagnostic in JSON**, with the fix as a text edit an editor or AI can apply.

## 6. Roadmap

Drics is built by Hardik with AI agents, so phases have no dates: each ends when its exit criteria are met
(see [PRODUCTION.md](PRODUCTION.md), Sections 11 and 12). The "Size" column compares phases with each other only. **Phases 1 to 7 are all Drics 1.0** (decision of December 26, 2026; review A4 had made 1.0
Phases 1 to 3 only). Phases 4 to 7 can overlap with each other; each ships in small 0.9.x steps.

| Phase | Deliverable | Exit criteria | Size |
|---|---|---|---|
| **0. Prototype** (done) | Interpreter: effects, contracts, `Result`/`?`, exhaustive `match`, tests, JSON errors | Examples run; 19 end-to-end tests pass | Done |
| **1. Real front end** (in progress) | Static types with inference, generics, enums, closures with effect variables (**all done in prototype 0.5**), then fixed-width integers, modules, formatter, basic editor server | The prototype's examples type-check with no type errors left for run time; a 2,000-line program can be written in it | Medium |
| **2. Native code** | Drics IR and its reference interpreter, Cranelift backend, thread-local reference counting with reuse, C FFI behind `Unsafe`, DWARF, `core`/`alloc`/`std` | Within 3x of Rust; no leaks under a leak checker; differential fuzzing finds no backend mismatch | Large |
| **3. Backend platform** | LLVM release builds, lightweight tasks with guard-paged stacks, structured concurrency, shared reference counts, HTTP server, SQL client, package manager with effect manifests | A REST API with a database, in production at a pilot user; comparable to Go and Swift on a public benchmark set | Large |
| **4. Web** | Wasm through LLVM, JSPI or the state-machine transform, JavaScript bridge, then the `view` layer for the DOM | A full-stack app sharing types between server and browser | Medium |
| **5. Mobile and desktop** | LLVM for iOS and Android, generated Swift and Kotlin bindings, then `view` on mobile | An app sharing its logic with the web version, installable on Android (APK and F-Droid, free) and running on iOS in the simulator and on a device with a free signing team; no paid store accounts (December 26, 2026) | Large |
| **6. AI and ML** | Python interop (both directions), `Tensor` with checked shapes, automatic differentiation, GPU kernels | A model trained in PyTorch served from a Drics binary with no Python; a small model trained in Drics on a GPU | Large |
| **7. Robotics, IoT and embedded** | `core` on ARM Cortex-M and RISC-V, the real-time profile, units of measure, ROS 2 bindings | A control loop that meets a 1 kHz deadline on a microcontroller with no allocation; a ROS 2 node in Drics | Large |
| **8. Mature** | `own`/`borrow` optimizations, `proved` functions with SMT, self-hosted compiler | The compiler compiles itself; a critical library has proven contracts; within 1.5x of Rust with `own`/`borrow` in hot code | Large |

### The next four weeks

1. Write a short formal grammar and a type-system sketch for Phase 1. The type system is now implemented (prototype 0.5); its bounded type abstraction is in CORE_CALCULUS.md draft 2, awaiting review.
2. Add `enum` types and `match` on them to the prototype, since this tests the design cheaply.
3. Add closures with effect variables (`fn map<T, U>(xs: List<T>, f: Fn(T) -> U uses e) -> List<U> uses e`), the riskiest part of the effect design, and model capability passing in the interpreter. **Done in prototype 0.2** (December 2026), without generics: effects are checked statically where they are known (E003, E025), with a warning (W003) and a runtime check (R012) where they are not. **Generics done in prototype 0.5** (December 22, 2026): static types give every function value known effects, so W003 is retired except where the prototype cannot infer a type.
4. Write down the Drics IR's semantics for integers, reference counts and panics, since three backends depend on them.
5. Write three real programs in the prototype, such as a JSON parser, a to-do API and a text adventure, and record every friction point.
6. Give the README and an agent skill to an AI model, have it write those programs from the descriptions alone, and measure how many tries it needs. Change the design where it fails.

## 7. Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| AI and people write it badly because there is no training data | High | Familiar syntax, a short reference, an agent skill, and errors with fixes; measure this in the next four weeks |
| Effect tracking feels like busywork | Medium | Built-in effects only, inference inside function bodies, and IDE quick-fixes that add `uses` |
| Reference counting is slow for some workloads | Medium | Reuse analysis, `own`/`borrow` for hot paths, and benchmarks from Phase 2 |
| Platform UI (`view`) is too large for one maintainer with AI | High | Ship logic-only bindings for Swift, Kotlin and TypeScript first, and build `view` only if there is demand |
| Scope creep from trying to cover every platform | High | Each phase must ship a usable release before the next starts |
| One maintainer: everything depends on Hardik | High | See PRODUCTION.md, Section 13 |
| Effect variables or capability passing turn out unsound or confusing | Medium | Prototype them first (next four weeks) and write a small mechanized model before Phase 1 ends |
| Web stack switching stays Chromium-only | Medium | The effect-driven state-machine transform works without it |
| Thread-local reference counts make sending large values slow | Medium | Mark-on-send is proportional to the value; measure in Phase 3 and allow freezing ahead of time |
| Trying to serve every field dilutes the language | High | Every field is in 1.0 (December 26, 2026), but they arrive in order, in small 0.9.x steps (backend, then web, then mobile, then AI/ML, IoT and robotics; docs/TASKS.md); field-specific features are added only when that field's phase starts, and each must pass the "one way" rule |
| AI/ML users stay in Python | High | Interop first: Drics succeeds in ML if it is the best way to ship Python-trained models, not if it replaces Python |
| Agent-first competitors ship first (Aver has allowlists and replay; Vera has benchmark evidence and Z3 proofs; Truss has attention) | High | Ship the sandbox, the journal and a cross-language benchmark in the prototype first ([PLAN-TO-RANK-1.md](research/PLAN-TO-RANK-1.md), Section 5); lead with effects as capabilities, not with proofs |
| The name "Drics" conflicts with an existing trademark | Low | Preliminary WIPO search found no software mark (docs/TRADEMARK_SEARCH.md); an attorney clearance is still needed before the first public release |

## 8. How we will know it works

- **For AI:** a current model writes correct Drics for benchmark tasks within 10% of its success rate in Go or Rust, given only the reference.
- **For people:** a developer who knows any mainstream language writes a working HTTP service in a day.
- **Speed:** the debug build of a 10,000-line project takes under 1 second, and an incremental rebuild under 100 ms.
- **Runtime, staged (review K8):** within 3x of Rust in Phase 2, comparable to Go and Swift in Phase 3, and within 1.5x of Rust with `own`/`borrow` in Phase 8, all on a public benchmark set.
- **Fields:** each phase's exit criterion is a real program in that field, such as a production API, a store app, a served model, or a 1 kHz control loop.
- **Safety:** no undefined behavior in safe code, and a fuzzing campaign finds no memory errors.

## Sources

- [Rattle repository](https://github.com/anthropics/rattle), with its [guide](https://github.com/anthropics/rattle/blob/HEAD/rattle/docs/GUIDE.md) and [threat model](https://github.com/anthropics/rattle/blob/HEAD/rattle/docs/THREAT_MODEL.md)
- [Perceus: Garbage Free Reference Counting with Reuse](https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse/), and [Exploring Perceus for OCaml](https://www.microsoft.com/en-us/research/?p=965088)
- [WASI 0.3](https://bytecodealliance.org/articles/WASI-0.3), [wasi.dev release notes](https://wasi.dev/releases/wasi-p3), and [the road to Component Model 1.0](https://bytecodealliance.org/articles/the-road-to-component-model-1-0)
- [Mojo is now open source](https://simonwillison.net/2026/Aug/18/mojo-is-now-open-source/) and [Mojo 1.0](https://modular.com/blog/modular-26-5-mojo-1-0-is-here)
- JSPI support: [Web Platform features explorer](https://web-platform-dx.github.io/web-features-explorer/features/wasm-jspi) and [caniuse](https://caniuse.com/wf-wasm-jspi)
- [Algebraic effect systems survey](https://sparkles-docs.pages.dev/research/algebraic-effects)
- Multi-LCB (ICLR 2026, found through search; link not confirmed) and [PROBE](https://arxiv.org/pdf/2607.13820) on code-generation accuracy across languages
- Hylo's mutable value semantics and Vale's generational references are cited from general knowledge; searches this session did not return current sources for them.
