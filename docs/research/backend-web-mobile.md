# Research: backend services, web frontend, mobile apps and cloud

*December 22, 2026. Background for [RFC 0002](../../rfcs/0002-concurrency.md) (concurrency) and
[RFC 0003](../../rfcs/0003-web-and-ui.md) (web, UI and package capabilities). Claims with a link were
checked in web searches this session. Claims marked "general knowledge" were not, and should be
verified before they are quoted elsewhere.*

## 1. Summary

No language in 2026 is first in all four areas, and each leader pays for its lead somewhere:

- **Go** leads backend simplicity and deployment, and pays with unstructured goroutines that leak, and a
  hand-threaded `context.Context`.
- **Rust** leads performance, safety and Wasm, and pays with coloured `async`, `Send` bounds and
  cancellation bugs the compiler cannot see.
- **TypeScript** leads the web and full-stack reach, and pays with the npm supply chain and a runtime
  with ambient authority.
- **Elixir and Erlang** lead fault tolerance and live server-driven UI, and pay with a VM and, until
  recently, no static types.
- **Kotlin, Swift and Dart** lead mobile, each with a different cross-platform compromise.
- **Gleam, Roc and Unison** show where typed, effect-aware languages are heading, but have small
  ecosystems.

Drics's opening is that its two core decisions, **effects as capabilities** and **value semantics**,
directly address the weaknesses above: colouring, leaks, cancellation, data races, supply-chain attacks,
server and client code separation, and UI purity. The RFCs turn that into concrete features. Where
Drics cannot lead (ecosystem size, mobile UI polish in the first years, the BEAM's per-process isolation)
this document says so in Section 5.

## 2. Findings by topic

### 2.1 Concurrency models

| Model | Languages | Strength | Weakness (2026) |
|---|---|---|---|
| Green threads, no colour | Go; Java virtual threads | Write blocking code; scales to millions of tasks | Go: goroutine leaks are common enough that Go 1.26 added an experimental leak profile, made generally available in 1.27 ([Go 1.26 notes](https://go.dev/doc/go1.26), [Go 1.27 notes](https://go.dev/doc/go1.27)). Cancellation needs `ctx` threaded by hand (general knowledge) |
| `async`/`await` | Rust, TypeScript, Swift, Kotlin (`suspend`), Dart, Python | Explicit suspension points, no runtime stacks needed | Function colouring; Rust adds `Send`-bound futures and cancellation at any `.await` with no compiler check ([Oxide RFD 400](https://rfd.shared.oxide.computer/rfd/400), [Rust 2026 goals: "just add async"](https://goals.rust-lang.org/2026/roadmap-just-add-async.html)). Python developers still ask for colourless asyncio ([discuss.python.org, 2026](https://discuss.python.org/t/asyncio-without-function-colouring/106614.md?page=2)) |
| I/O as a passed interface | Zig 0.16 `std.Io` | Caller chooses threads or an event loop; no `async` keyword | Passing `Io` everywhere is itself a colour, critics say ([Zig's new async I/O](https://andrewkelley.me/post/zig-new-async-io-text-version.html), [HN discussion](https://news.ycombinator.com/item?id=46121539)) |
| Structured concurrency | Kotlin coroutines, Swift task groups, Java `StructuredTaskScope` (final in JDK 28 after seven previews) | Tasks cannot leak; cancellation propagates to children | Cancellation is cooperative and only at suspension points ([Kotlin docs](https://kotlinlang.org/docs/cancellation-and-timeouts.html)); Java took from JDK 19 to JDK 28 to settle the API ([InfoQ, JEP 543](https://www.infoq.com/news/2026/10/jep-543-jdk-28/)) |
| Actors and supervision | Erlang/OTP, Elixir, Gleam (`gleam_otp`) | "Let it crash" with supervision trees: the best fault tolerance in production ([supervisor docs](https://erlang.org/doc/man/supervisor)) | Needs per-process heaps and a VM. Gleam's typed OTP layer is younger and covers less of OTP (general knowledge, from community discussion) |
| Compile-time race freedom | Rust (`Send`/`Sync`), Swift 6 strict concurrency | Data races are compile errors | Swift migrations took months, and teams escape with `@unchecked Sendable` ([Esri's migration](https://www.esri.com/en-us/software-engineering/blog/articles/full-send-how-data-race-safety-was-added-to-the-arcgis-maps-sdk-for-swift), [kean.blog](https://kean.github.io/post/swift-6)) |
| Effects for distribution | Unison abilities (`Remote`) | Typed abilities decide where code may run ([SoftwareMill](https://softwaremill.com/trying-out-unison-part-4-from-the-edge-to-the-cloud), [Unison 1.0](https://www.unison-lang.org/unison-1-0/)) | Small adoption outside its company ([byteiota](https://byteiota.com/unison-1-0-content-addressed-code-hits-production/)) |
| Effects as capabilities | Effekt (research) | Effect types are the capabilities a computation needs ([Effekt](https://se.cs.uni-tuebingen.de/research/handlers/effekt/), [Effects as Capabilities](https://infoscience.epfl.ch/record/288487)) | Research language |

**Takeaway for Drics.** Nobody combines *no colour*, *structured lifetimes*, *automatic cancellation*
and *race freedom* without a VM. Drics can, because the compiler already knows from effects which
functions wait (review K1), and because a capability passed implicitly can carry the cancellation token
that Go makes programmers pass by hand. This is RFC 0002's core.

### 2.2 Web frameworks and their pain points

- **TypeScript/Node** dominates full-stack web. TypeScript 7.0 (July 2026) moved the compiler to Go and is
  8 to 12 times faster on full builds ([TypeScript 7.0](https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/)).
  The pain points are runtime and supply chain: React Server Components had a CVSS 10.0 remote-code
  execution bug through the protocol between server and client code, React2Shell
  ([CVE-2025-55182](https://react2shell.com/), [The Hacker News](https://thehackernews.com/2025/12/critical-rsc-bugs-in-react-and-nextjs.html?hl=en)).
- **Rust** full-stack frameworks such as Leptos offer server functions and fine-grained signals, compiled
  to Wasm ([Leptos docs](https://docs.rs/leptos)), with Rust's compile times and macro-heavy APIs.
- **Elixir's Phoenix LiveView** runs UI logic on the server and sends patches (general knowledge). Elixir 1.20
  (June 2026) is now gradually typed with set-theoretic types inferred across programs
  ([Elixir 1.20](https://elixir-lang.org/blog/2026/06/03/elixir-v1-20-0-released)).
- **Gleam** has Wisp on the server and Lustre, an Elm-style framework, in the browser, both typed
  ([Lustre](https://lustre.hexdocs.pm/), [Lustre announcements](https://lustre.hexdocs.pm/announcements.html)).
- **Go** has a strong standard `net/http`, with routes as strings and handlers that parse parameters by
  hand (general knowledge).

Common pain points across stacks: routes as untyped strings; validation written twice (client and
server); unclear separation between code that may run on the server and code that ships to the browser;
SQL and HTML injection prevented only by discipline or libraries.

### 2.3 WebAssembly and the Component Model

- **WASI 0.3** was ratified on June 11, 2026, with native `async func`, `stream<T>` and `future<T>` in the
  Component Model; Wasmtime 46 enables it by default ([Bytecode Alliance](https://bytecodealliance.org/articles/WASI-0.3),
  [wasi.dev](https://wasi.dev/releases/wasi-p3), [migration guide](https://component-model.bytecodealliance.org/design/migrating-to-p3.html)).
- **Browsers do not run components natively**, and the Component Model cannot reach 1.0 until two browser
  engines implement it ([the road to Component Model 1.0](https://bytecodealliance.org/articles/the-road-to-component-model-1-0)).
- **JSPI** (stack switching for Wasm through promises) ships in Chromium; Mozilla's intent to ship names
  Firefox 153, Safari had it in Technology Preview, and JSPI is part of Interop 2026
  ([Mozilla intent](https://groups.google.com/a/mozilla.org/g/dev-platform/c/8cOxM-dWaNs),
  [Interop 2026](https://webkit.org/blog/17818/announcing-interop-2026/),
  [caniuse](https://caniuse.com/wf-wasm-jspi)). Review K1's fallback (state machines for functions with
  `Wait`) is still needed for older Safari and Firefox versions.

**Takeaway.** A component's imports are its capabilities, which matches Drics's effects one to one: a
pure Drics package compiles to a component with no imports, and suspending functions export as WASI
0.3 `async func` (RFC 0003, B1).

### 2.4 UI models

| Model | Where | Strength | Weakness |
|---|---|---|---|
| Components with hooks | React | Huge ecosystem | Purity is a convention; memoization is manual or needs the React Compiler (general knowledge) |
| Declarative, state-driven views | SwiftUI, Jetpack Compose, Compose Multiplatform | Native feel; Compose for iOS stable since 1.8.0 (May 2025) ([JetBrains](https://blog.jetbrains.com/kotlin/2025/05/compose-multiplatform-1-8-0-released-compose-multiplatform-for-ios-is-stable-and-production-ready/)); 1.11.0 added opt-in native text input on iOS ([JetBrains, 2026](https://blog.jetbrains.com/kotlin/2026/05/compose-multiplatform-1-11-0)) | State is hidden in framework cells (`@State`, `remember`) (general knowledge) |
| Elm architecture | Elm, Lustre (Gleam) | Pure `view` and `update`; time travel; easy tests | Boilerplate for nested components (general knowledge) |
| Signals | Solid, Leptos, Angular; TC39 proposal | Fine-grained updates without diffing | Mutable cells read implicitly. The TC39 proposal is still at an early stage as of 2026, by most sources ([tc39/proposal-signals](https://relatedrepos.com/gh/tc39/proposal-signals)) |
| Own renderer | Flutter (Impeller) | Pixel-identical everywhere; stateful hot reload, on the web by default since 3.35 ([Flutter 3.35](https://flutter.dev/blog/whats-new-in-flutter-3-35)); Wasm builds ([Flutter Wasm](https://docs.flutter.dev/platform-integration/web/wasm)) | Reimplements native controls; Impeller still completing on Android in 2026 ([Flutter 2026 roadmap](https://flutter.dev/blog/flutter-darts-2026-roadmap)) |

**Takeaway.** Every framework is trying to get *pure views plus cheap change detection*. Drics gets the
first from the effect checker and the second from value semantics under reference counting: an unchanged
subtree of the model is the same shared object, so a pointer comparison skips it (RFC 0003, B4).

### 2.5 Mobile cross-platform

- **Kotlin Multiplatform** shares logic and, with Compose Multiplatform, UI; stable on iOS since 2025 (above).
- **Swift** is reaching Android: an official Android workgroup exists, and an SDK is in nightly preview
  ([Swift Android workgroup](https://www.swift.org/android-workgroup/), [swift.org blog](https://swift.org/blog/nightly-swift-sdk-for-android/), [Skip](https://skip.dev/blog/skip-2026/)).
- **Flutter** has the most complete single-codebase story, with its own renderer and a VM in debug builds
  for hot reload (above).
- **React Native** renders native widgets from JavaScript (general knowledge).

**Takeaway.** The approaches that won share business logic first and then UI. PLAN 4.7 already starts
with generated Swift and Kotlin bindings. RFC 0003 recommends native widgets through a host shell rather
than an own renderer, because it gets the platform's accessibility and text input for free.

### 2.6 Deployment, cold start and observability

- **Cold start:** ahead-of-time compiled Rust and Go start fastest on AWS Lambda; Java needs SnapStart,
  which only helps when initialization is slow
  ([AWS Lambda overview](https://en.wikipedia.org/wiki/AWS_Lambda), [classmethod SnapStart test](https://dev.classmethod.jp/en/articles/lambda-snapstart-container-benchmark/)).
  Published 2026 numbers vary widely by source; no authoritative benchmark was found.
- **Single binary:** Go's main deployment advantage (general knowledge). Drics plans static binaries and a
  bundled linker (review A6).
- **Observability:** OpenTelemetry's eBPF instrumentation reached 1.0 in 2026, and Go has both eBPF and
  compile-time instrumentation, because adding spans by hand is the main cost of tracing
  ([OBI 1.0](https://opentelemetry.io/blog/2026/obi-v1-release/index.md), [choosing Go instrumentation](https://opentelemetry.io/docs/zero-code/go/choosing-auto-instrumentation/)).

**Takeaway.** In Drics every `Net`, `Db` and `File` operation already goes through a runtime capability,
so spans can be recorded at that point with no agent and no code (RFC 0003, A2).

### 2.7 Security: capabilities and the supply chain

- **The threat is real and recurring:** the Shai-Hulud npm worm (September 2025) spread through stolen tokens
  and install scripts to hundreds of packages, with a second wave in November 2025
  ([Unit 42](https://unit42.paloaltonetworks.com/npm-supply-chain-attack/), [Krebs](https://krebsonsecurity.com/2025/09/self-replicating-worm-hits-180-software-packages/),
  [NCSC New Zealand](https://www.ncsc.govt.nz/alerts/widespread-supply-chain-compromise-impacting-npm-ecosystem/)).
- **Process-level permissions are not enough:** Node's permission model is stable, but per process, and
  its documentation says it is not a security boundary ([Node.js permissions](https://nodejs.org/api/permissions.html)).
- **Per-package authority exists only as add-ons:** LavaMoat sandboxes each JavaScript package at run time
  and disables install scripts ([LavaMoat](https://github.com/lavamoat/lavamoat)); Capslock analyses Go
  packages for privileged operations ([Capslock](https://security.googleblog.com/2023/09/capslock-what-is-your-code-really.html)).
  Austral builds capabilities into the language with linear types ([Austral](https://austral.github.io/tutorial/capability-based-security),
  [How capabilities work in Austral](https://borretti.me/article/how-capabilities-work-austral)).

**Takeaway.** Drics is the first language in its class where per-package authority falls out of the type
system that programmers already use daily, because effects are capabilities and there are no globals
(CORE_CALCULUS.md, Theorem 6). An upgrade that adds `Net` to a pure package fails the build (RFC 0003, E271),
which would have stopped the typical Shai-Hulud payload at the first `drics build`.

## 3. Where each language wins today

Ratings are this document's judgement from the sources above, on a scale of 1 (weak) to 5 (leader).
"Drics" is the projection *if RFCs 0001 to 0003 ship as designed*, not today's prototype.

| Area | Go | Rust | TS/Node | Elixir/Erlang | Kotlin | Swift | Dart/Flutter | Gleam | Roc | Unison | **Drics (projected)** |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Backend services (I/O, HTTP, DBs) | **5** | 4 | 4 | 5 | 4 | 3 | 2 | 3 | 2 | 3 | **5** |
| Concurrency model | 4 | 3 | 3 | **5** | 4 | 4 | 3 | 4 | 2 | 4 | **5** |
| Fault tolerance | 3 | 3 | 2 | **5** | 3 | 2 | 2 | 4 | 2 | 3 | **4** |
| Web frontend | 1 | 3 | **5** | 4 (LiveView) | 3 | 1 | 3 | 3 | 1 | 1 | **3** to **4** |
| Mobile apps | 1 | 2 | 4 (React Native) | 1 | **5** (Android, KMP) | **5** (iOS) | **5** | 1 | 1 | 1 | **3** |
| Cloud: cold start, single binary, Wasm/edge | **5** | **5** | 3 | 2 | 3 | 3 | 2 | 2 | 3 | 3 | **5** |
| Observability with no code | 4 | 3 | 4 | 4 | 4 | 3 | 2 | 3 | 1 | 3 | **5** |
| Supply-chain security | 3 | 3 | 1 | 3 | 3 | 3 | 3 | 3 | 4 (platforms) | 4 | **5** |
| Hot reload | 2 | 1 | 4 | **5** (code upgrade) | 3 | 3 | **5** | 3 | 2 | 4 | **4** |
| AI writes it correctly | **5** | 3 | **5** | 3 | 4 | 4 | 4 | 2 | 1 | 1 | **4** (measured on DricsBench, not on public benchmarks) |
| Ecosystem and libraries | 5 | 5 | **5** | 4 | 5 | 4 | 4 | 2 | 1 | 1 | **1** |

## 4. Design choices that would put Drics first, by area

### Backend services

1. **Typed routes checked against handlers** (E231, E232, E239), and handlers' `requires` as input
   validation that returns 400 (RFC 0003, A1).
2. **Server effects are the union of route effects**, so `drics effects` answers "which endpoints touch the
   network or the payments database?" (A2).
3. **SQL injection and HTML injection as type errors** (E237, E238).
4. **Per-request tasks whose capabilities are revoked on disconnect or deadline**, so abandoned requests
   stop their queries (RFC 0002, Section 4).
5. **Deterministic simulation testing** of whole services from a seed (RFC 0002, Section 8). This is the
   strongest single differentiator: no mainstream language offers it without a custom framework.

### Concurrency

1. **No colour, but the compiler knows the colour** (`Wait`, internal), so the web transform costs only
   functions that wait (RFC 0002, Section 1).
2. **Structured scopes with non-escaping handles** (E200): no leaks by construction, which Go needs a
   profiler to find.
3. **Cancellation as capability revocation**: impossible to forget, no unwinding, ordinary `Result`.
4. **Pure parallelism is pure** (Theorem 7): `par_map` needs no effect and gives deterministic results.
5. **Locks cannot be held across waits** (E202), from the same `Wait` information.

### Fault tolerance

1. **Supervision on `Err`**, with OTP strategies, and **restart from the last good state**, which only a
   language with cheap immutable snapshots can offer (RFC 0002, Section 7).
2. **Honest limit:** panics abort the process in 1.0 (review K3), so Drics cannot match the BEAM's
   per-process crash isolation until task isolation is revisited after 1.0.

### Web frontend

1. **Targets are capability sets** (E234): the compiler decides what can run in the browser.
2. **`#[server]` functions with contracts checked on both sides**: one validation rule, two enforcement
   points (RFC 0003, B2).
3. **Pure views and updates, with O(1) change detection from reference-counted sharing** (B4).
4. **State-preserving hot reload and replayable message logs**, from purity (B4).
5. **Honest limit:** the JavaScript ecosystem (component libraries, design systems, tooling) will stay far
   larger. Drics should interoperate (`extern "js"` behind `Unsafe`) and aim first at full-stack apps
   where shared types and server functions matter more than the widget ecosystem.

### Mobile apps

1. **Shared logic first** through generated Swift and Kotlin bindings (PLAN 4.7).
2. **Native widgets through a host shell**, driven by a pure `update` and `view` compiled ahead of time
   (RFC 0003, B5), which satisfies the iOS no-JIT rule and gets native accessibility.
3. **Steady memory and no collector pauses during animation** from reference counting (PLAN 4.8).
4. **Honest limit:** Swift on iOS and Kotlin on Android have the platform vendors' full support, and
   Flutter has years of polish. Drics cannot rank first in mobile in 2.0; it can rank first for apps that
   share most of their logic with a Drics backend.

### Cloud, edge and deployment

1. **Static native binaries with no VM**, for cold starts in the Go and Rust class.
2. **WASI 0.3 components whose imports are exactly the package's effects**, so a pure library is a
   component with no imports (RFC 0003, B1).
3. **Zero-code tracing at the capability boundary** (RFC 0003, A2).

### Security

1. **Package capabilities** with grants in `drics.toml`, narrowed to hosts, paths and names (E270, E274).
2. **Effect diffs on upgrade** (E271), the direct answer to the worm pattern.
3. **No install scripts; pure build-time code** (E272).
4. **`Unsafe` granted by name** (E273, review A2).

### Writable by AI

1. Every mistake in a route, a view, a command, a grant or a lock is a **check-time error with a fix**
   (E200 to E274), which is what DricsBench's feedback runs reward (bench/RESULTS.md).
2. **One way** to write each of them, close to forms models already know (Express-style routers, the Elm
   architecture, Go-style channels).
3. Resolve the open decision from bench/RESULTS.md, run 3: **infer the effects of a function literal**
   passed to an effect-variable parameter. Concurrency and UI code is full of literals, and both failing
   models expected inference.

## 5. Where Drics cannot rank first, honestly

- **Ecosystem.** TypeScript, Go, Rust, Kotlin and Swift have hundreds of thousands of packages. A new
  language with one maintainer and AI agents cannot close that gap; it can only make interop cheap (C FFI,
  `extern "js"`, generated bindings) and make the standard library cover the backend basics (HTTP, SQL,
  JSON, tracing).
- **Mobile UI polish.** Platform-vendor languages and Flutter will stay ahead on UI for years.
- **Crash isolation.** Without per-task heaps or unwinding, a panic takes down the process. The BEAM stays
  ahead here until review K3 is revisited.
- **Hot code upgrade in production.** Erlang can replace code in a running system. Drics's hot reload is
  for development.
- **AI fluency on public benchmarks.** Models have far more Go, Python and TypeScript in their training
  data. DricsBench shows models learn Drics from its README, but that is a different claim from parity on
  large real-world tasks, which PLAN Section 8 measures.
- **Maturity.** Every projected score in Section 3 depends on RFCs 0001 to 0003 shipping and on the runtime
  meeting PLAN's staged performance targets (review K8).

## 6. Ideas noted for later

- **Durable workflows.** A function whose only effects go through journaled capabilities can be replayed
  after a crash, as Temporal does with a framework and Unison plans for its cloud
  ([where Unison is headed](https://www.unison-lang.org/blog/where-unison-is-headed/)). Drics's
  capabilities make this a library on top of RFC 0002's simulation scheduler.
- **Effect-typed distribution.** Unison's `Remote` ability shows that a typed effect can decide where code
  runs. RFC 0003's targets are the static version of that idea.
- **Purity inference for application code**, as Roc does with platforms
  ([Roc purity inference](https://roc-lang.github.io/zulip-export/stream/231634-beginners/topic/Purity.20Inference.20and.20Testing.html)),
  for function literals only (Section 4, "Writable by AI").

## Sources

All links are cited inline above. Primary sources used most: [Go 1.26](https://go.dev/doc/go1.26) and
[1.27](https://go.dev/doc/go1.27) release notes, [WASI 0.3](https://bytecodealliance.org/articles/WASI-0.3),
[Component Model 1.0 roadmap](https://bytecodealliance.org/articles/the-road-to-component-model-1-0),
[TypeScript 7.0](https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/),
[Elixir 1.20](https://elixir-lang.org/blog/2026/06/03/elixir-v1-20-0-released),
[Erlang/OTP 29](https://www.erlang.org/blog/highlights-otp-29/),
[Compose Multiplatform 1.8.0](https://blog.jetbrains.com/kotlin/2025/05/compose-multiplatform-1-8-0-released-compose-multiplatform-for-ios-is-stable-and-production-ready/),
[Flutter 2026 roadmap](https://flutter.dev/blog/flutter-darts-2026-roadmap),
[Node.js permissions](https://nodejs.org/api/permissions.html),
[Kotlin cancellation](https://kotlinlang.org/docs/cancellation-and-timeouts.html),
[Effekt](https://se.cs.uni-tuebingen.de/research/handlers/effekt/),
[Austral capabilities](https://austral.github.io/tutorial/capability-based-security).
Secondary sources (news and blogs) are marked by their links above and were not cross-checked against
primary sources where none was found.
