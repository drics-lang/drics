# What Drics can learn from .NET, and whether it should target the CLR (December 22, 2026)

*The language was called Neodra until December 22, 2026; it is now **Drics** (`drics` command, `.drc` files).*

This report answers two questions:

- **Part A:** which ideas from .NET (the CLR, C#, F#, Roslyn, NuGet and the wider platform) Drics should
  adopt, adapt or avoid;
- **Part B:** whether Drics should compile to .NET IL, instead of LLVM or alongside it.

It builds on [PLAN.md](../PLAN.md), [REVIEW.md](../REVIEW.md), [PLAN-TO-RANK-1.md](PLAN-TO-RANK-1.md), the
accepted [RFC 0001](../../rfcs/0001-static-types.md) and the draft RFCs 0002–0007.

**How facts are marked.** A fact about 2025–2026 carries a source number, such as [S1], from the list at
the end. Anything marked *(general knowledge)* comes from background knowledge and was not checked against a
current source this session. Rankings and recommendations are judgements, not measurements.

## Summary

- **Part A.** .NET's most useful lessons for Drics are about tooling and security, not syntax. Roslyn's
  fix model (stable diagnostic IDs, fix-all scopes, a command-line fixer) is a ready-made template for
  `drics fix`. The history of Code Access Security (CAS), together with the fact that Roslyn analyzers,
  source generators and MSBuild targets run unsandboxed with developer privileges, is the strongest outside
  evidence so far for Drics's static package capabilities and pure build-time code (RFC 0003, E270–E273).
  .NET's abandoned green-threads experiment names exactly the problems RFC 0002 will meet (native calls,
  Windows CET shadow stacks). F# confirms RFC 0004's units-of-measure design, and shows what happens to a
  good language whose host's main language can copy its features.
- **Part B.** **Do not target the CLR, either as the main backend or as an extra one.** Instead, in
  Phase 3, generate **C# bindings over the C ABI** (`drics bind csharp`), next to the Swift, Kotlin and
  TypeScript bindings that PLAN 4.7 already plans, so that .NET applications can call Drics libraries.
  The three strongest reasons: (1) effects cannot be enforced across .NET calls, so every NuGet package
  would be an `Unsafe` grant and the supply-chain story would disappear for exactly the code that the CLR
  was supposed to bring; (2) the CLR's garbage collector conflicts with Perceus reference counting, value
  semantics with in-place reuse, `#[no_alloc]` and the real-time profile, so a CLR Drics would be a second
  language with different semantics; (3) for one maintainer, a third backend breaks review A1, and history
  (IronPython, Boo, Nemerle, Fantom's .NET backend) shows that guest languages on the CLR wither unless they
  are funded like F#, which is still niche.

---

# Part A: ideas to adopt

## A.1 Ranked table

Ranked by value to Drics per unit of work, in the same style as PLAN-TO-RANK-1 Section 4. "Now" means it
can be built or decided in the prototype interpreter today.

| # | Idea (from .NET) | What Drics should do | RFC | Cost | Now? |
|---|---|---|---|---|---|
| 1 | **Roslyn code fixes, Fix All and `dotnet format analyzers`** | Give every fix a stable ID and an *equivalence key*, support fix-all by file, package and workspace, and add `drics fix --code E003 --scope package` and `--verify-no-changes` for CI | 0007 | small | **yes** |
| 2 | **Analyzers, source generators and MSBuild targets run unsandboxed** (lesson) | Keep E272 (build-time code must be pure) and extend it: third-party lints and code generators are pure Drics functions, so they are harmless by construction | 0003, 0007 | small to decide, medium to build | **decide now** |
| 3 | **CAS was withdrawn as a security boundary** (lesson) | Check grants statically, never by run-time stack walks; count and audit every `unsafe` block in `std`; state exactly what E440 guarantees, and pair it with an OS sandbox for hostile code | 0007, 0005, 0003 | small | **yes** |
| 4 | **Compiler as a service** (Roslyn's syntax and semantic model APIs) | One query engine behind the compiler, the editor server and `drics mcp`; lossless syntax trees, so fixes and the formatter keep comments | 0007, PLAN 5 | medium | partly |
| 5 | **NuGet trusted publishing and short-lived keys** | Design the registry with OIDC trusted publishing from day one, no long-lived tokens, hashes in the lock file, and no build scripts | 0003 | small (design) | design now |
| 6 | **The .NET green-threads experiment and Runtime Async** | Add its known failure points to RFC 0002: native-to-Drics callbacks that cannot yield, Windows CET and other shadow stacks, yield cost; make real call stacks a stated goal | 0002 | small (design) | **yes** (RFC text) |
| 7 | **F# units of measure** | Keep RFC 0004's F# design (inference over an abelian group, erased at run time), and keep units in `Wire` schemas and generated bindings, since erasure otherwise loses them | 0004 | medium | after 0001 |
| 8 | **`ref struct`, `Span<T>` and the late `allows ref struct`** | Design RFC 0001's generics so that a non-escaping kind (`borrow`, stack-only views) can be added later without a new anti-constraint; `#[no_alloc]` already goes further than .NET | 0001, 0004, PLAN 4.4 | medium | design now |
| 9 | **Records, `with`, C# 15 unions and closed hierarchies** | Settle the open record-update syntax (`r with { x: 1 }` versus `R { ..r, x: 1 }`), and add list and nested record patterns | 0001 follow-up | small | **yes** |
| 10 | **Native AOT and trimming** (lesson) | No run-time reflection, ever; derive `Wire` at compile time; set a code-size budget for release-mode specialization; remove proven-redundant overflow checks in the IR | PLAN Phase 2, 0003 | medium | no |
| 11 | **Nullable reference types** (lesson) | No opt-in safety modes and no "forgiving" operator; foreign values enter as `Option` or `Result`; every new check ships as an error with a machine fix | 0001, 0005, 0006 | small | **yes** (policy) |
| 12 | **LINQ providers** (lesson) | Translate pure lambdas to SQL at compile time, with an error, not at run time as Entity Framework does | 0003 (`sql`) | large | no |
| 13 | **Hot reload and "rude edits"** | Classify each edit (body only, signature, type layout) and report the class in JSON; restart automatically on a rude edit, as `dotnet watch` can | 0003 part B | medium | partly |
| 14 | **.NET Aspire** | Make Drics services work as Aspire resources, and derive the service graph from effect grants | 0003 | small | after HTTP |
| 15 | **F# type providers** (lesson) | Generate types from checked-in schema files, purely, instead of letting the compiler reach a database or URL | 0005, 0003 | medium | later |

**Not to adopt:** F# computation expressions, LINQ query syntax, Hindley–Milner inference across a whole
module, CAS-style run-time permission checks, a MAUI-style cross-platform widget abstraction, and a
Blazor-style runtime shipped to the browser. The sections below say why.

## A.2 Roslyn: code fixes and the compiler as a service

**What .NET does.** Roslyn analyzers report diagnostics with stable IDs (such as `CA1831` or `IDE0005`). A
`CodeFixProvider` turns a diagnostic into an edit, and a `FixAllProvider` applies the same fix to every
occurrence in a document, project or solution; fixes are grouped by an *equivalence key* so that "fix all"
applies one kind of fix and not a mixture [S20]. The `dotnet format` command applies them in batch:
`dotnet format analyzers --diagnostics CA1831 --severity warn` fixes one rule, `--verify-no-changes` exits
with an error in CI if anything would change, and `--report` writes JSON [S19]. Behind this is the
*compiler as a service*: Roslyn exposes immutable, full-fidelity syntax trees (comments and whitespace kept
as "trivia") and a semantic model, and Visual Studio, Rider's partial use, `dotnet format` and analyzers all
use the same engine *(general knowledge)*.

**How well it works.** It is the most mature fix ecosystem of any mainstream language *(general knowledge)*.
Two weaknesses matter for Drics. Fix-all support is uneven: `dotnet format` logs a warning and skips a fixer
that offers no fix-all action [S20], and Roslynator notes its fix-all provider does not work in all
scenarios [S20]. And there is demand that Roslyn's own tools do not meet: in 2026 at least nine community
MCP servers wrap Roslyn for AI agents on NuGet (RoslynSense, SharpLensMcp with 91 tools, RoselineMCP, and
others) [S33]. Agents want the semantic model, and every vendor rebuilt the bridge.

**What Drics should do (RFC 0007).**

1. **Fix model (idea 1, now).** RFC 0007 already has `applicability` (`machine`, `likely`, `manual`), taken
   from rustc. Add three things from Roslyn: a stable **fix ID** per fix kind (so `drics fix --only
   add-uses` is possible), **fix-all scopes** (file, package, workspace), and the CI pair
   `drics fix --check` / `--verify-no-changes`. Today the prototype's fixes are prose strings
   (`with_fix(...)` in `src/checker.rs`), so the first step is structured text edits.
2. **One engine, exposed (idea 4).** Plan the `drics mcp` tools (RFC 0007) and the editor server as thin
   views over the incremental query engine of PLAN 5, not as separate programs. What the Roslyn MCP servers
   rebuild (symbols, references, the type and **effects** at a position, the call chain of an effect) should
   ship in the toolchain. Drics can offer one thing Roslyn cannot: "which effects reach this line, and
   through which calls".
3. **Lossless syntax trees.** A fix that deletes a comment is not machine-applicable. Roslyn's trivia model
   (or rust-analyzer's `rowan`, *general knowledge*) should be the parser's target in Phase 1, since both
   `drics fmt` and `drics fix` depend on it.

## A.3 Build-time code: analyzers, source generators and MSBuild targets

**What .NET does.** Source generators and analyzers are .NET assemblies loaded into the compiler. NuGet
packages can also carry `build/*.props` and `build/*.targets` files, which MSBuild imports and runs during
the consumer's build. None of these is sandboxed: analyzers "run inside the compiler process and can do
anything they want" [S21]; generators execute "with developer privileges" [S21]. Malicious NuGet packages
have abused MSBuild targets for code execution, and generator packages have been typosquatted [S21].
Microsoft's own documentation for `dotnet format` warns that it "may restore, compile, and run analyzers
... Only invoke the tool against trusted code" [S19]. The mitigations are procedural: package source
mapping, excluding analyzer assets per package, and reviewer sign-off for new generators [S21].

**What this means for Drics (idea 2, RFC 0003 and 0007).** This is outside evidence that RFC 0003's E272
("build-time code must be pure") is the right call, and it suggests extending it:

- **Third-party lints and code generators are pure Drics functions**, `fn(Module) -> List<Diagnostic>` or
  `fn(Schema) -> Module`, with no `uses`. The effect checker then proves they cannot touch files, the
  network or the environment. No other ecosystem can say that about its compiler plugins.
- **No build scripts at all**, which RFC 0003 already says, and no manifest hook that runs code on install
  or restore.
- **Running the toolchain on untrusted code is safe** if this holds, unlike `dotnet format`. That matters
  for AI agents and CI, which run tools on code nobody has reviewed.

## A.4 Code Access Security: why .NET removed it, and what that means for package capabilities

**What .NET did.** .NET Framework's CAS granted permissions to assemblies by origin and checked them at run
time by walking the call stack; security transparency separated sandboxed from critical code. Modern .NET
dropped both. Microsoft's porting guide (updated June 2026) says sandboxing is not supported because "CAS is
no longer treated as a security boundary, because there are too many cases in .NET Framework and the runtime
where an elevation of privileges occurs. Also, CAS makes the implementation more complicated and often has
correctness-performance implications for applications that don't intend to use it." It recommends OS
boundaries instead: "virtualization, containers, or user accounts" [S14]. AppDomains are gone too; for
isolation it says "use separate processes or containers" [S14]. A community project, CasCore, reimplements
CAS for game modding [S15], with no evidence of adversarial testing.

**Why CAS failed, and why Drics is different** *(analysis)*:

| CAS | Drics package capabilities (RFC 0003, E270–E273) |
|---|---|
| Checked at **run time** by stack walks, on every sensitive call | Checked at **compile time** from signatures; nothing to bypass at run time in safe code |
| Retrofitted onto a huge library written without it; every `Assert` was a possible elevation | Every effect is in the signature from the start; the only elevation is an `unsafe` block, granted by name (E273, RFC 0005) |
| Reflection, serialization and native code made holes everywhere | No run-time reflection; native code needs `Unsafe` |
| Costly even for programs that did not use it | Marker effects compile to nothing (PLAN 4.2) |
| Policy was complex and rarely configured correctly *(general knowledge)* | Grants are a short list in `drics.toml`, and E271 shows the diff on upgrade |

**What Drics should take from it (idea 3).**

1. **The elevation points are the risk.** CAS died of "too many cases ... where an elevation of privileges
   occurs". In Drics those are the `unsafe "reason"` blocks in `std` and in granted packages. Keep a count,
   list them in `drics effects --unsafe`, and treat each new one in `std` as a trusted-base change.
2. **State the claim precisely.** E440 and E270 are a static guarantee about safe Drics code
   (CORE_CALCULUS Theorem 6), not a sandbox for hostile native code. For code from an unknown author, RFC
   0007's plan to let the same grants drive an OS sandbox (seccomp, Landlock, WASI) should be the default,
   not an option. This is what Microsoft concluded, and Drics's docs should say it before anyone else does.
3. **Never add run-time permission checks** as the mechanism. Attenuated capabilities that return `Err`
   (RFC 0007) are values, not stack walks, so they keep the static design.

## A.5 The .NET model for running untrusted code today, compared with Drics's effect sandbox

**Today:** there is no in-process sandbox in .NET 6 and later. `AssemblyLoadContext` loads and unloads code
but is not a security boundary; the official advice is processes, containers, virtualization or user
accounts [S14]. In practice, platforms that run untrusted .NET code (online judges, plugin hosts, AI code
runners) put it in a container or VM *(general knowledge)*.

**Drics (RFC 0007):** `drics run --allow Io,File.read=data/` rejects a program that needs more before it
starts (E440), shows the call chain, and the grants can also configure an OS sandbox. That gives two things
.NET cannot: a **reason** before running ("this program needs `Net` because `fetch` calls `http.get`"), and
a precise, per-path grant that the program's own types respect. The OS layer is still needed for `Unsafe`
code and for bugs in the runtime. Drics's advantage is that the static layer makes the OS policy *derivable*
from the program, rather than written by hand.

## A.6 C# nullable reference types, and what their gradual rollout taught

**What .NET did.** C# 8 (2019) added nullable reference types as an opt-in, flow-analysis feature that
produces warnings, not errors *(general knowledge)*. Microsoft's migration guide says enabling it on an old
project produces many warnings at once and recommends phases: warnings first, annotations later [S16].
The null-forgiving operator `!` "has no effect at run time" and only silences flow analysis [S16]; a 2025
JetBrains guide calls it an anti-pattern except during migration, and says the realistic goal is "a safety
net rather than zero nulls" [S16]. Enabling it can even change database schemas through EF Core [S16].

**Lessons for Drics (idea 11).** Drics has no null, so the feature itself is not needed. The *rollout*
lessons apply to Drics's own new checks and to its foreign boundaries:

- **No opt-in safety modes.** A check that can be switched off per project becomes a dialect. RFC 0001 is
  right to make static types simply part of the language, with no "strict" flag.
- **No forgiving operator.** If Drics ever needs an escape hatch, it should be visible and counted, as
  `unsafe "reason"` is, not a one-character suffix.
- **Foreign values enter as `Option` or `Result`.** At the C, Python (RFC 0005, 0006) and any .NET boundary,
  a pointer or object that might be null must arrive as `Option`. This is Kotlin's lesson too: its
  "platform types" (`String!`) are where Kotlin's null safety leaks *(general knowledge)*.
- **Ship each new check as an error with a machine fix.** C# shipped nullability as warnings, and many
  codebases still ignore them. A new Drics error should arrive with a `machine` fix (RFC 0007), so that
  `drics fix` migrates code in one step, which is what makes "errors, not warnings" affordable.

## A.7 F#: units of measure, computation expressions, type providers, inference, and why it stays niche

**Units of measure.** F# checks units at compile time, infers them by unification over an abelian group,
supports unit-generic functions (`float<'u>`), and erases them at run time *(general knowledge)*. RFC 0004
Section 9 already follows this design. Experience from F# adds two points *(general knowledge)*: erasure means
units vanish from reflection, serialization and interop, so a value written to JSON or passed to C loses its
unit; and the literal form `3.0<m>` works well in practice, which bears on RFC 0004's open question 3.
**For Drics (idea 7):** keep the F# design; record units in `Wire` schemas (RFC 0003) and in generated
headers and ROS 2 messages (RFC 0005), which already carry SI units, so erasure does not lose them at the
boundary.

**Computation expressions.** F# `async { }`, `task { }`, `seq { }` and user-defined builders are a general
syntax for monads *(general knowledge)*. F# 10 added tail-call optimization for them and `and!` for awaiting
tasks together [S10]; F# 11 previews Runtime Async support for custom builders [S1]. **Do not adopt.** They
are powerful but give every library its own control flow, against "one way". Drics gets what they are used
for in other ways: errors through `?`, waiting through uncoloured tasks (RFC 0002), and test fakes through
capability values. F#'s `async { }` versus `task { }` split is itself a colouring problem.

**Type providers.** A type provider runs at compile time and generates types from a schema, a database or a
URL *(general knowledge)*. In 2026 the Type Provider SDK still releases (8.6.0 in April 2026), but the old
SQL, OData and WSDL providers are legacy and their repository was last updated in 2021 [S11]. They show
both the value (typed access to external data with no hand-written types) and the cost: the compiler does
I/O, builds depend on a live service, and the editor slows down *(general knowledge)*. **For Drics (idea
15):** the safe version is pure code generation from a **checked-in** schema file (E272, input as a value),
which is what `drics bind c|svd|ros` in RFC 0005 already does. Extend the same tool to SQL schemas, OpenAPI
and Protocol Buffers, never to live connections.

**Type inference.** F# uses Hindley–Milner inference across a whole file, and project files must list
source files in dependency order; inference is sensitive to the order of code, and errors can surface far
from their cause *(general knowledge)*. RFC 0001 chose bidirectional inference local to one function with
signatures always written; F# is evidence that this is the better choice for readability by people and AI,
and for error locality.

**Why F# stays niche.** F# 10 (November 2025) was a refinement release, focused on "clarity, consistency
and performance" [S10]. The 2023 Stack Overflow survey, the last with figures found, put F# at about 1% use
and 57% "admired" [S13]; no 2026 F# figures were found. Meanwhile C#, the platform's main language, keeps
absorbing F#'s ideas: records, pattern matching, and in C# 15 (November 2026) union types and closed
hierarchies [S1][S2]. The likely reasons it stays small *(analysis, partly general knowledge)*:

1. **The host's main language copies its distinctive features**, removing the reason to switch.
2. **Tooling and investment are second to C#**: templates, documentation and designers come for C# first.
3. **Interop pulls F# code toward C# idioms**: nulls, exceptions, mutable classes and `Task` at every
   library boundary.
4. **Hiring and training data**: teams pick the language with more developers, and AI models write more
   C#.

**Lesson for Drics.** Drics's core idea (effects as capabilities, checked per package) is one that existing
languages "cannot add later, because their libraries assume that any code may do anything"
(PLAN-TO-RANK-1 Section 1). That is the opposite of F#'s position: as long as Drics's lead is in what a
library ecosystem *assumes*, not in syntax, a host language cannot copy it. This is also an argument against
living inside such a host (Part B).

## A.8 async/await and the function-colour problem, compared with RFC 0002

**What .NET does.** C# introduced `async`/`await` in 2012 and the model spread to most languages *(general
knowledge)*. It colours functions: libraries have `Read` and `ReadAsync`, and blocking on a task
(`.Result`) can deadlock or starve the thread pool *(general knowledge)*. In 2023 the .NET team tried
**green threads** in a runtime lab. The write-up reports that a yield plus resume took about 500 ns against
about 110 ns for an async continuation, that deep await chains were slower, that "if a green thread calls
into native code and then back into managed, we cannot yield the thread", that P/Invoke "must execute on the
normal OS stack", and that "the current Windows implementation of CET is not capable of working with green
threads". It concludes: "there is no plan to move forward with the prototype" [S4]. The team then moved
async into the runtime instead: **Runtime Async** in .NET 11 (November 10, 2026) replaces compiler-generated
state machines with runtime-managed suspension. The runtime libraries are built with it; application code
opts in with `<Features>runtime-async=on</Features>`, and the release announcement still calls it "a preview
feature" [S1][S3]. Its visible gain is real call stacks (5 frames instead of 13 in Microsoft's example) and
working breakpoints across `await` [S3].

**How well it works.** async/await works and scales, but the colour is permanent: .NET kept it because the
ecosystem already depended on `Task`, not because green threads were impossible [S4]. Cancellation is a
`CancellationToken` passed by hand *(general knowledge)*, and ambient state (`AsyncLocal`) cost enough that
.NET 11 added a way to skip capturing it [S3].

**For Drics (idea 6, RFC 0002).** RFC 0002's design (no colour for the programmer, an internal `Wait`
effect, M:N tasks on native targets, cancellation as capability revocation) is the design .NET could not
retrofit. Its prototype's findings are a ready checklist of risks that RFC 0002 should name:

1. **Native code that calls back into Drics cannot yield.** RFC 0005 callbacks from C into Drics must run
   as non-suspending code; the effect checker can enforce this: a callback type exported to C must not have
   `Wait`.
2. **Hardware shadow stacks.** Windows CET (and Intel CET or Arm GCS on Linux) track return addresses in a
   protected stack; switching task stacks must switch shadow stacks too. RFC 0002 and PLAN 4.5 do not
   mention this yet. It needs a design note before Phase 3, and a test on CET-enabled Windows.
3. **Measure yield cost early.** .NET's 500 ns versus 110 ns shows stackful switches can lose to state
   machines on deep chains. Drics's scheduler in Phase 3 should publish this number.
4. **Real call stacks** are a stated goal: .NET 11 spent a release getting them back. Stackful tasks give
   them for free; the web state-machine transform (RFC 0002, review K1) should emit source maps that do
   the same.
5. **Cancellation:** Drics's revoke-on-cancel is strictly better than `CancellationToken` because it cannot
   be forgotten. Say so in RFC 0002's comparison table.

## A.9 Value types, `Span<T>`, `ref struct` and allocation-free code, compared with `#[no_alloc]`

**What .NET does.** Structs are value types copied on assignment; `Span<T>` is a view over contiguous memory
(an array, the stack or native memory); and a `ref struct` can never be boxed or stored on the heap, so it
cannot escape the stack *(general knowledge)*. These underpin .NET's allocation-free parsing and I/O. Until
C# 13, a `ref struct` could not be a generic type argument at all; C# 13 added the `allows ref struct`
"anti-constraint", which is not inherited and must come last in a constraint list [S22]. C# 15 previews a
redesign of `unsafe` in which an `unsafe` member's audit obligation "flows to the caller", with an
assembly-level opt-in; the design "isn't final" [S23].

**How well it works.** It made .NET fast (Kestrel, `System.Text.Json`) *(general knowledge)*, but it took
a decade of additions (`Span<T>`, `ref` returns, `scoped`, `allows ref struct`) to retrofit stack-only
types into a language designed around a GC. There is still no compile-time "this method never allocates"
check in C#; teams use profilers and benchmark allocation counters *(general knowledge)*.

**For Drics (idea 8).**

- **`#[no_alloc]` (RFC 0004) is already stronger** than anything .NET has: a per-function, transitive,
  compile-time guarantee. Keep it as RFC 0004 defines it (`Alloc ∉ ε`).
- **Plan for non-escaping types in RFC 0001's generics now.** PLAN 4.4's `borrow` and RFC 0004's
  heap-free views behave like `ref struct`. .NET shows that adding such a kind *after* generics exist costs
  an anti-constraint and years. RFC 0001 does not need to implement it, only to reserve the shape (a kind
  or bound that says "may not escape") so it is additive later.
- **C# 15's "unsafe flows to the caller"** is the same idea as RFC 0005's `unsafe "reason"` blocks with
  per-package trust. Cite it in RFC 0005 as independent support for changing REVIEW A2.

## A.10 Native AOT, trimming and the tiered JIT

**What .NET does.** Native AOT compiles IL to a self-contained native executable with no JIT, for faster
start-up and smaller memory use [S5]. Its documented limits (page updated December 2026): no dynamic
loading, no `Reflection.Emit`, trimming required, `System.Linq.Expressions` interpreted, and "generic
parameters substituted with struct type arguments have specialized code generated for each instantiation
... This can have significant impact to the disk size" [S5]. Since .NET 9 it supports iOS and Mac Catalyst;
Android is still "experimental" [S5], and for MAUI in .NET 11 Native AOT is opt-in with Android "still
experimental" [S1]. Libraries declare compatibility with `IsAotCompatible`, whose metadata only appeared
in .NET 10 [S5]. Reflection-based serializers need source-generated metadata instead [S6].

**How well it works.** Start-up gains are large: Uno Platform measured about 0.35 s versus 0.87 s on Linux,
and the Aspire dashboard 491 ms versus 1,429 ms; but size gains are not guaranteed, and Uno's AOT builds were
*larger* than CoreCLR builds on most platforms [S6]. A minimal console app is on the order of 1–3 MB
*(general knowledge; varies by version and settings)*. The tiered JIT (quick code first, then optimized code
for hot methods, with dynamic profile-guided optimization) gives .NET strong steady-state speed on servers
*(general knowledge)*; .NET 11 also removes redundant checked-arithmetic contexts and more bounds checks [S3].

**For Drics (idea 10, PLAN Phase 2).**

1. **No run-time reflection, ever.** .NET's whole AOT story is a fight with reflection that the ecosystem
   assumed. Drics should never add it; `Wire` (RFC 0003) and any other derived code are generated at
   compile time.
2. **A code-size budget for specialization.** PLAN 5 specializes generics in release builds. .NET's warning
   about struct instantiations applies directly. Add a measured size budget, and fall back to the debug-mode
   dictionary passing for cold or huge instantiations.
3. **Overflow-check elimination in the IR.** Drics checks every integer operation (PLAN 4.1). .NET 11
   spends JIT effort removing proven-redundant checks [S3]; Drics's IR needs the same range analysis, or the
   "within 3x of Rust" target in Phase 2 is at risk.
4. **Tiered JIT: no.** Drics compiles ahead of time by design (PLAN 1.2). Its equivalent of tiering is
   Cranelift for debug and LLVM for release, plus profile-guided optimization later.

## A.11 Hot reload, Blazor, .NET MAUI and .NET Aspire, compared with RFC 0003

**Hot reload.** .NET hot reload swaps method bodies in a running process; "rude edits" such as changes to
type signatures, inheritance or generic constraints cannot be applied, and `dotnet watch` then restarts the
app (automatically, with `DOTNET_WATCH_RESTART_ON_RUDE_EDIT`), losing state [S24]. MAUI's XAML incremental
hot reload is a preview feature in .NET 11 [S1]. **For Drics (idea 13):** RFC 0003's state-preserving hot
reload is easier than .NET's because the model is a `Wire` value and views are pure, so a "rude" change to a
type can still keep state if the old model value converts to the new type. Adopt the *classification*:
report each edit as `body`, `signature` or `layout` in JSON, so an agent knows whether state survives.

**Blazor (WebAssembly).** Blazor runs .NET in the browser by shipping the runtime as Wasm. .NET 10 cut
download size with pre-compression (the `blazor.web.js` script from 183 KB to 43 KB) and fingerprinting,
but one Microsoft migration case saw a package grow about 15%, and AOT-compiled apps download more [S25].
.NET 11 continues work on CoreCLR on WebAssembly, which now "runs the libraries test suite end to end" [S3].
**For Drics:** this supports PLAN 2.2's decision to compile straight to core Wasm through LLVM with no VM in
the page. A language that ships a runtime to the browser pays for it on every first load.

**.NET MAUI.** In .NET 11, CoreCLR is MAUI's default runtime [S1]. Independent 2026 coverage describes MAUI
as struggling for adoption, with problems in "the stability and responsiveness of the core system", and
many developers moving to Avalonia or Uno [S26]. These sources are opinion-heavy, and no hard adoption
figures were found [S26]. **For Drics:** a cross-platform widget abstraction is very large, even for
Microsoft. RFC 0003's choice for mobile (native widgets through a host shell, with shared Drics logic, as
Kotlin Multiplatform does) is the right one for a single maintainer.

**.NET Aspire.** Aspire 13 (November 2025) dropped ".NET" from its name and became a polyglot
"application platform", with Python and JavaScript apps as first-class resources [S27]; 13.1 (December 2025)
targeted AI coding agents [S27]. It describes a distributed app in code, runs it locally with a dashboard
and OpenTelemetry, and generates deployment artifacts *(general knowledge)*. **For Drics (idea 14):** do not
build an orchestrator. Make a Drics service run as an Aspire executable resource (it already can, as any
binary), and emit OpenTelemetry as RFC 0003 plans. Drics can then add something Aspire cannot know: because
`Net` and `Db` grants name hosts (RFC 0003, E274), `drics effects --graph` can print which services a binary
is *allowed* to talk to, which is the dependency graph that Aspire users write by hand.

## A.12 NuGet and supply-chain security

**What .NET does.** nuget.org added **trusted publishing** for GitHub Actions in September 2025: a workflow
exchanges a GitHub OIDC token for a short-lived API key [S17]. In August 2026 Microsoft shortened API key
lifetimes and asked maintainers to move to trusted publishing before August 17, 2026 [S17]. NuGet also has
package signing, lock files, and package source mapping *(general knowledge)*. Attacks continued in 2026:
packages stealing ASP.NET application data (reported February 2026), a fake Sicoob banking SDK (May 2026),
a fake `StripeApi`, and packages with time-delayed sabotage set to trigger in 2027 and 2028 [S18].

**How well it works.** Trusted publishing protects the *publishing* step (stolen keys), not the *content*:
every 2026 incident above was a package that did what its author intended [S18].

**For Drics (idea 5, RFC 0003).**

- **Registry design:** trusted publishing through OIDC from day one, no long-lived tokens, content hashes
  in the lock file, and no install or build scripts (E272).
- **What effects catch:** credential and data theft needs `File`, `Env` and `Net`; a package that claims to
  be a JSON parser cannot get them without an E270 grant, and an upgrade that adds them fails with E271.
  Most of the 2026 NuGet incidents would have been stopped or made visible at grant time.
- **What effects do not catch:** time-delayed sabotage inside pure code (wrong results, not stolen data).
  Contracts and property tests from contracts (RFC 0007) help, but the report should not overclaim.

## A.13 Source generators, LINQ, records and pattern matching

**Source generators.** They replaced much run-time reflection in .NET (for example `System.Text.Json`
metadata, `LibraryImport` for native calls) *(general knowledge)*, at the security cost in A.3. **For
Drics:** keep built-in derivation (`Wire`, `Eq`, `Ord`) in the compiler and pure, E272-checked code
generation for the rest. No macros.

**LINQ.** LINQ gives one set of query operators over collections, and through expression trees lets a
provider translate a lambda into SQL *(general knowledge)*. Entity Framework's well-known failure mode is a
query that compiles but fails at run time because a lambda "could not be translated" *(general knowledge)*.
**For Drics (idea 12):** the collection methods (`map`, `filter`, `group_by`) already exist; do not add
query syntax (one way). The valuable part is translation: RFC 0003's `sql` module can translate **pure**
lambdas over `Wire` records into SQL at compile time, and a lambda that uses an effect or an untranslatable
function is a compile error, with a fix. Purity is what makes this checkable, as it is for RFC 0006's model
graphs.

**Records and pattern matching.** C# 9 added records and `with` expressions; C# 15 (November 2026) adds
union types and closed hierarchies, presented as part of the default language version [S1][S2]. It took C#
over 20 years to arrive at what Drics's `type` and `enum` with exhaustive `match` have from the start [S2].
**For Drics (idea 9):** settle the record-update syntax that PLAN-TO-RANK-1 Section 6 lists as needed but
undesigned. C#'s `r with { X = 1 }` and Rust's `R { ..r, x: 1 }` are the two precedents; measure both with
models on DricsBench, since the one AI writes correctly more often should win. Also consider C#'s list
patterns (`[first, .., last]`) and nested property patterns for `match`.

---

# Part B: should Drics target the CLR?

## B.1 The options

| Option | What it means |
|---|---|
| **0. No .NET at all** | Ignore .NET. |
| **1. CLR as the main backend** | Drics IR to CIL, run on CoreCLR or through Native AOT, instead of LLVM. |
| **2. CLR as an extra backend for one area** | Keep LLVM; add IR to CIL for backend services, so Drics code can use NuGet directly. |
| **3. Interop through the C ABI** | No CIL. Drics compiles natively as planned and generates C# bindings (`drics bind csharp`), so .NET apps call Drics libraries; optionally a Drics program calls a .NET component in another process. |

## B.2 What Drics would gain from the CLR (options 1 and 2)

| Gain | How real it is |
|---|---|
| **The NuGet ecosystem on day one** | Large: hundreds of thousands of packages *(general knowledge)*. But see B.3: every call into them is untyped for effects, throws exceptions and may return null, so each needs a wrapper. Kotlin and F# show that real use of a host ecosystem means writing host-shaped code at the boundary. |
| **A mature GC, JIT and AOT** | Real for servers. But Drics's memory model is reference counting with in-place reuse (PLAN 4.4), not GC (B.3). |
| **Debugging and profiling tools** | Partly. CLR debuggers would show CIL-level frames unless Drics emits portable PDBs well; Microsoft's `vsdbg` debugger may only be used with Microsoft's own tools [S30], so other editors use Samsung's MIT-licensed `netcoredbg` [S30]. |
| **Cross-platform reach through MAUI and Blazor** | Weak. MAUI's own adoption is in doubt [S26], Native AOT on Android is experimental [S1][S5], and Blazor ships a runtime to the browser [S25], which PLAN 2.2 chose to avoid. |
| **Backend credibility** | ASP.NET Core is fast and widely used (C# is fifth on TIOBE in December 2026 [S12]). A Drics service on Kestrel would inherit that. |

## B.3 What it would cost or break

1. **Effect enforcement.** Drics's lead is that an effect is visible and granted. A .NET method can do I/O,
   reflection, P/Invoke or start threads, and nothing in its signature says so. CAS, the only attempt to
   control this inside the CLR, was withdrawn [S14]. So every .NET call would have to be `extern "dotnet"`
   with `uses Unsafe` plus declared effects, as RFC 0005 does for C, and each NuGet package would need an
   `Unsafe` grant (E273). The supply-chain defense (RFC 0003) would then cover none of the code the CLR was
   adopted to reach. Hand-written effect declarations for .NET libraries would also be unverifiable.
2. **Value semantics and Perceus.** Drics values are logically copied and updated in place when they have
   one owner (PLAN 4.4). That needs exact reference counts. The CLR's GC gives none, so Drics would have to
   keep its own counts in every heap object, on top of the GC: twice the memory-management cost, and frees
   that are no longer deterministic, because the GC still decides when memory returns *(analysis)*. CLR
   structs are copied by value, but arrays, strings and collections are references *(general knowledge)*,
   so `List<T>` copy-on-write would be Drics's own code either way.
3. **Two semantics to keep equal.** Review A3 requires one reference semantics, fuzzed against every
   backend. A CLR backend would differ in panics (exceptions), stack depth, integer edge cases, finalization
   and timing, and would need its own differential fuzzing.
4. **Embedded and real-time.** RFC 0004 requires no GC, `#[no_alloc]` and bounded pauses. The CLR cannot
   provide these; .NET's microcontroller efforts (such as nanoFramework) are interpreted subsets
   *(general knowledge)*. A CLR backend would never serve Phase 7.
5. **Concurrency.** .NET libraries are `Task`-coloured. RFC 0002's uncoloured tasks would have to block
   thread-pool threads (which starves the pool) or compile every `Wait` function to runtime-async methods.
   The second is possible, and the RFC 0002 web transform could be reused, but it is a large project, and
   .NET's own team chose not to build green threads on the CLR [S4].
6. **Native AOT limits.** If the CLR backend must produce single binaries (PLAN 1.2), Native AOT's limits
   apply: trimming, no dynamic loading, code size from struct generics [S5], and libraries that are not
   AOT-compatible (often, since `IsAotCompatible` metadata only arrived in .NET 10 [S5]).
7. **Binary size and start-up.** Native AOT can be larger than CoreCLR builds and starts in hundreds of
   milliseconds for real apps [S6]. A Drics native binary through LLVM, with no runtime, should beat both
   for command-line tools, the one field where Drics "works today" (PLAN-TO-RANK-1 Section 2).
8. **Licensing and dependence on Microsoft.** The runtime and SDK are open source (MIT, .NET Foundation)
   *(general knowledge)*, so the CLR itself is safe to depend on. The tools around it are not all open: the
   C# Dev Kit is licensed only for VS Code, vscode.dev, Codespaces and other Microsoft products [S31], and
   `vsdbg` likewise [S30]. Microsoft also sets the platform's direction: .NET 11 raised the minimum x64 CPU
   to x86-64-v2 and "fails to run on older hardware" [S3]; .NET releases now alternate STS (two years,
   .NET 11) and LTS (.NET 10, to November 2028) [S1][S10], so a backend is a permanent upgrade treadmill.
9. **Cost for one maintainer.** Review A1 cut the plan to two code generators. A CIL backend is a third,
   with its own runtime library, debugging story and test matrix.

## B.4 How other languages fared on the CLR and on similar hosts

| Language | Host | What happened | Lesson for Drics |
|---|---|---|---|
| **F#** | CLR | Alive and good, funded by Microsoft; F# 10 (2025) and F# 11 (2026) ship with .NET [S10][S1]; about 1% use in the last survey with figures [S13] | Even the best-funded guest stays niche; the host language copies its features (A.7) |
| **IronPython** | CLR (DLR) | Microsoft dropped it around 2010; volunteers now maintain a Python 3.4 baseline, latest release found 3.4.2 [S28] | A guest that reimplements another language's semantics falls behind it |
| **IronRuby** | CLR | Abandoned after Microsoft stopped funding it *(general knowledge)* | Same |
| **Boo** | CLR | Used by Unity, which deprecated and removed it in favor of C# *(general knowledge)* | A host's main language crowds out guests, even in a friendly ecosystem |
| **Nemerle** | CLR | Macros and inference ahead of its time; development faded after its team moved on in the 2010s *(general knowledge)* | Good design does not survive without users and maintainers |
| **Fantom** | JVM, CLR, JavaScript | Its .NET backend fell behind and was dropped, while the JVM and JS ones stayed *(general knowledge, not checked this session)* | Multi-host languages drop the weakest host; three backends was too many |
| **Fable (F#)** | F# to JS, Python, Rust | Fable 5 (2026): JavaScript stable, Python beta, Rust alpha [S29] | Extra backends mature slowly and unevenly, even with a community |
| **Kotlin** | JVM first, then Native and JS | Won on the JVM by embracing Java semantics; Kotlin/Native's first memory model (frozen objects) was replaced in 2022 by a tracing GC to match JVM behavior *(general knowledge)*; its 2026 roadmap still works on native build times and debugging [S32] | **Semantics follow the first host.** A language born on a GC VM is pulled to GC semantics everywhere |
| **Scala** | JVM, then Scala.js and Scala Native | The JVM version dominates; the other two are smaller *(general knowledge)* | Same |
| **Gleam** | BEAM and JavaScript | Reached 1.19 in October 2026 [S34]; chose two hosts whose semantics (immutable data, no shared memory) fit its own *(analysis)* | A host works when its semantics already match the language; Gleam's foreign functions are declared and trusted, like RFC 0005's `extern` |

The pattern is consistent: a guest on a managed host either adopts the host's semantics (Kotlin, F#,
Scala) or fades (IronPython, Boo, Nemerle). Drics's semantics (effects as capabilities, reference counting
with reuse, no GC) do not match the CLR's, so the CLR would either change Drics or stay a weak backend.

## B.5 Decision

| Criterion | 1. CLR main | 2. CLR extra (backend services) | 3. C ABI + C# bindings |
|---|---|---|---|
| Keeps effects and package capabilities meaningful | no | no, for NuGet code | **yes** (foreign code is `Unsafe`, as for C) |
| Keeps reference counting, value semantics, `#[no_alloc]` | no | only off the CLR | **yes** |
| Fits PLAN 1.2 (native, no VM, small runtime) | no | partly | **yes** |
| Fits review A1 (two code generators) and A3 (one semantics) | no | no | **yes** |
| Reaches .NET users | yes | yes | **yes**, as a library they call |
| Gives Drics the NuGet ecosystem | yes | yes | no (only out of process) |
| Cost | very large | large | **small to medium**, after the C FFI of Phase 2 |

**Recommendation: no CLR backend. Use option 3, in Phase 3.**

- **What to build.** `drics bind csharp` generates a C# project over the C ABI that Phase 2 already
  provides: `LibraryImport` declarations (source-generated, so AOT-compatible *(general knowledge)*),
  `Result` mapped to a C# result type or an exception at the edge, `Option` to nullable, and records to
  structs or classes. It sits beside the Swift, Kotlin and TypeScript bindings in PLAN 4.7 and reuses their
  generator.
- **Carry effects across the boundary.** An exported Drics function that `uses Net` takes a capability
  handle that the C# host creates with an explicit grant (for example `DricsCaps.Grant(Net: "api.example.com")`).
  A .NET application then calls Drics code with exactly the authority it passes in. This is the one place
  where Drics *adds* a security property to .NET instead of losing its own, and it makes "write the
  security-sensitive core in Drics" a real pitch to .NET teams.
- **Calling .NET from Drics**, when a pilot user needs a specific .NET library, goes out of process: a
  .NET sidecar with a typed RPC interface, declared in Drics as a `Net` dependency to a named host. The
  OS keeps it isolated, which is Microsoft's own advice [S14].
- **Phase.** Phase 3 (Drics 1.0), after the C FFI and `core`/`alloc`/`std` of Phase 2, as an exit-criterion
  extra, not a gate. **Architecture change:** none to the pipeline in PLAN 5 (`IR → Cranelift | LLVM`); one
  new binding generator next to the others.

**When to reconsider option 2.** Only if all of these hold: Drics 1.0 has shipped; a pilot user's project
fails for lack of a .NET library that cannot be used out of process; and the Drics IR is stable with
fuzzing in place. Even then, the CLR backend should be scoped to `std`-level server code with no `#[no_alloc]`
or real-time guarantees, and every .NET call should stay `Unsafe`.

### The three strongest reasons

1. **Effects would stop meaning anything for the code the CLR is meant to reach.** Every .NET method may do
   I/O, and .NET itself gave up enforcing permissions in-process (CAS) [S14]. Each NuGet package would be an
   `Unsafe` grant, so Drics's main advantage (PLAN-TO-RANK-1 Section 1) would not apply to the ecosystem the
   backend exists to bring.
2. **The CLR's memory model contradicts Drics's.** Perceus reference counting with in-place reuse, value
   semantics, deterministic frees, `#[no_alloc]` and the real-time profile need exact counts and no GC. On
   the CLR they would be emulated on top of a GC or dropped, giving a second Drics with different semantics,
   against review A3, and Kotlin/Native shows that the first host's semantics then spread to every target.
3. **It is a third backend for one maintainer, with a poor track record.** Review A1 cut the plan to two
   code generators. IronPython, IronRuby, Boo, Nemerle and Fantom's .NET backend all faded; F# survives
   because Microsoft funds it, and it is still about 1% of developers [S13]. Generated C# bindings reach
   .NET teams for a fraction of the cost, and keep every guarantee.

---

## Sources

- [S1] .NET 11 release announcement, November 10, 2026: [devblogs.microsoft.com/dotnet/?p=61205](https://devblogs.microsoft.com/dotnet/?p=61205), and [What's new in .NET 11](https://learn.microsoft.com/en-us/dotnet/core/whats-new/dotnet-11/overview), [MAUI in .NET 11](https://learn.microsoft.com/en-us/dotnet/maui/whats-new/dotnet-11)
- [S2] C# 15 union types: [Microsoft, April 2026](https://devblogs.microsoft.com/dotnet/csharp-15-union-types/), [Explore C# 15, August 2026](https://devblogs.microsoft.com/dotnet/explore-csharp-15), [What's new in C# 15](https://learn.microsoft.com/en-us/dotnet/csharp/whats-new/csharp-15), and ["why union types took more than 20 years"](https://levelup.gitconnected.com/from-c-1-0-to-c-15-why-union-types-took-more-than-20-years-to-arrive-2ae162a56b71)
- [S3] [What's new in the .NET 11 runtime](https://learn.microsoft.com/en-us/dotnet/core/whats-new/dotnet-11/runtime) (updated for GA, December 10, 2026): Runtime Async, JIT, hardware baseline, CoreCLR on WebAssembly
- [S4] [.NET green threads experiment write-up](https://github.com/dotnet/runtimelab/blob/feature/green-threads/docs/design/features/greenthreads.md) (dotnet/runtimelab, 2023); also [async2 experiment summary](https://blog-linkdotnet.azurewebsites.net/blogPost/59752c38-9c99-4641-9853-9cfa97bb2d29)
- [S5] [Native AOT deployment overview](https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/) (updated December 3, 2026)
- [S6] Native AOT measurements: [Uno Platform Native AOT](https://platform.uno/docs/articles/features/native-aot.html), [Aspire dashboard on Native AOT, October 2026](https://devblogs.microsoft.com/aspire/aspire-dashboard-native-aot/), [ASP.NET Core Native AOT](https://learn.microsoft.com/aspnet/core/fundamentals/native-aot)
- [S10] [Introducing F# 10, November 2025](https://devblogs.microsoft.com/dotnet/introducing-fsharp-10/), [InfoQ on F# 10](https://www.infoq.com/news/2025/11/fsharp-10-performance), [.NET 10 announcement](https://devblogs.microsoft.com/dotnet/announcing-dotnet-10/)
- [S11] F# type providers: [Legacy type providers](https://fsprojects.github.io/FSharp.Data.TypeProviders), [FSharp.TypeProviders.SDK on NuGet](https://www.nuget.org/packages/FSharp.TypeProviders.SDK/8.2.0), [ecosyste.ms listing](https://awesome.ecosyste.ms/api/v1/projects/github.com%2Ffsprojects%2FFSharp.Data.TypeProviders)
- [S12] TIOBE December 2026: [TechRepublic](https://www.techrepublic.com/article/news-tiobe-december-2026-rust-php/) (secondary coverage)
- [S13] F# survey figures (2023, secondary): [The State of F# (2023)](https://hamy.xyz/blog/2023-06-state-of-fsharp); 2026 survey: [Stack Overflow, October 2026](https://stackoverflow.blog/2026/10/06/the-results-of-the-2026-developer-survey-are-here/) (no F# figures found)
- [S14] [.NET Framework technologies unavailable on .NET 6+](https://learn.microsoft.com/en-us/dotnet/core/porting/net-framework-tech-unavailable) (updated June 18, 2026): CAS, security transparency, AppDomains
- [S15] [CasCore](https://github.com/citizenfx/CasCore)
- [S16] Nullable reference types: [Microsoft migration strategies](https://learn.microsoft.com/uk-ua/dotnet/csharp/nullable-migration-strategies), [null-forgiving operator](https://learn.microsoft.com/dotnet/csharp/language-reference/operators/null-forgiving), [JetBrains guide, November 2025](https://blog.jetbrains.com/dotnet/2025/11/04/maarten-balliauws-guide-to-csharp-nullable-reference-types/), [JetBrains migration notes](https://blog.jetbrains.com/dotnet/2020/04/20/nullable-reference-types-migration/)
- [S17] NuGet trusted publishing: [Microsoft announcement](https://devblogs.microsoft.com/dotnet/enhanced-security-is-here-with-the-new-trust-publishing-on-nuget-org/), [docs](https://learn.microsoft.com/nuget/nuget-org/trusted-publishing), [shorter API key lifetimes, August 3, 2026](https://devblogs.microsoft.com/dotnet/strengthening-nuget-supply-chain-security-reducing-api-key-lifetime/), [Help Net Security](https://www.helpnetsecurity.com/2026/08/04/microsoft-reducing-nuget-api-keys-lifetime/)
- [S18] NuGet malware: [The Hacker News, February 2026](https://thehackernews.com/2026/02/malicious-nuget-packages-stole-aspnet.html), [Cybersecurity News, December 2026](https://cybersecuritynews.com/malicious-nuget-packages/), [eSecurity Planet on time-delayed sabotage](https://www.esecurityplanet.com/threats/malicious-nuget-packages-hide-time-delayed-sabotage-code/), [The Hacker News NuGet label](https://thehackernews.com/search/label/NuGet)
- [S19] [`dotnet format` reference](https://learn.microsoft.com/en-us/dotnet/core/tools/dotnet-format) (updated September 2026)
- [S20] Roslyn fix-all: [FixAllProvider.md](https://github.com/dotnet/roslyn/blob/master/docs/analyzers/FixAllProvider.md), [FixAllProvider API](https://learn.microsoft.com/dotnet/api/microsoft.codeanalysis.codefixes.fixallprovider), [dotnet-format SolutionCodeFixApplier](https://source.dot.net/dotnet-format/Analyzers/SolutionCodeFixApplier.cs.html), [Roslynator PR 1070](https://redirect.github.com/JosefPihrt/Roslynator/pull/1070)
- [S21] Build-time code risks: [Meziantou, NuGet security risks](https://meziantou.net/nuget-packages-security-risks-and-best-practices.htm), [Meziantou, limit what packages can do](https://www.meziantou.net/limit-what-nuget-packages-can-do-in-your-project.htm), [Safeguard on source generators](https://safeguard.sh/resources/blog/dotnet-source-generator-security-risks), [Safeguard on build-time code](https://safeguard.sh/resources/blog/can-a-nuget-package-run-code-during-your-build), [Socket NuGet glossary](https://socket.dev/glossary/nuget), [BleepingComputer on MSBuild abuse](https://www.bleepingcomputer.com/news/security/malicious-nuget-packages-abuse-msbuild-to-install-malware/amp/)
- [S22] [C# 13 ref struct interfaces and `allows ref struct`](https://learn.microsoft.com/en-us/dotnet/csharp/language-reference/proposals/csharp-13.0/ref-struct-interfaces), [What's new in C# 13](https://learn.microsoft.com/en-us/dotnet/csharp/whats-new/csharp-13)
- [S23] C# 15 memory safety (preview): [Improving C# memory safety, May 2026](https://devblogs.microsoft.com/dotnet/improving-csharp-memory-safety/), [unsafe evolution proposal](https://learn.microsoft.com/el-gr/dotnet/csharp/language-reference/proposals/unsafe-evolution)
- [S24] Hot reload: [JetBrains Rider 2026.1, .NET watch](https://www.jetbrains.com/help/rider/NET_watch.html), [ASP.NET Core hot reload](https://learn.microsoft.com/aspnet/core/test/hot-reload), [`dotnet watch`](https://learn.microsoft.com/en-ca/dotnet/core/tools/dotnet-watch)
- [S25] Blazor WebAssembly size: [Telerik, .NET 10 migration](https://www.telerik.com/blogs/blazor-basics-should-you-migrate-net-10), [Microsoft, Copilot Studio on .NET 10, May 2026](https://devblogs.microsoft.com/dotnet/copilot-studio-dotnet-10-migration/), [Telerik, optimizing Blazor WebAssembly](https://www.telerik.com/blogs/blazor-basics-optimizing-performance-blazor-webassembly-applications)
- [S26] MAUI in 2026: [The Register, March 2026](https://theregister.com/2026/03/23/maui_linux_avalonia), [MAUI vs Avalonia vs Uno in 2026](https://startdebugging.net/2026/05/maui-vs-avalonia-vs-uno-in-2026/), [GitHub discussion: future of MAUI](https://github.com/dotnet/maui/discussions/29647)
- [S27] Aspire: [Aspire 13, November 2025](https://devblogs.microsoft.com/aspire/aspire13/), [Python first-class in Aspire 13](https://devblogs.microsoft.com/aspire/python-is-first-class-in-aspire-13/), [InfoQ](https://www.infoq.com/news/2025/11/dotnet-aspire-13-release), [Aspire 13.1, December 2025](https://devblogs.microsoft.com/aspire/?p=219)
- [S28] IronPython: [releases](https://github.com/IronLanguages/ironpython3/releases), [ironpython.net](https://ironpython.net/), ["Bringing IronPython current"](https://www.github.com/IronLanguages/ironpython3/discussions/1755)
- [S29] [Fable 5 release candidate, February 2026](https://fable.io/blog/2026/2026-02-27-Fable_5_release_candidate.html), [Fable on NuGet](https://www.nuget.org/packages/Fable)
- [S30] Debugger licensing: [dotnet/core issue 4788](https://github.com/dotnet/core/issues/4788), [VSCodium issue 82](https://github.com/VSCodium/vscodium/issues/82), [Cursor forum on netcoredbg](https://forum.cursor.com/t/problem-with-net-core-debugger-vsdbg/743)
- [S31] [C# Dev Kit license](https://marketplace.visualstudio.com/items/ms-dotnettools.csdevkit/license)
- [S32] [Kotlin roadmap (August 2026)](https://kotlinlang.org/docs/roadmap.html), [KMP roadmap, August 2025](https://blog.jetbrains.com/kotlin/2025/08/kmp-roadmap-aug-2025/)
- [S33] Roslyn MCP servers on NuGet: [RoslynSense](https://feed.nuget.org/packages/RoslynSense), [SharpLensMcp](https://nuget.org/packages/sharplensmcp), [RoselineMCP](https://www.nuget.org/packages/RoselineMCP), [Darylmcd.RoslynMcp](https://www.nuget.org/packages/Darylmcd.RoslynMcp), [Kirnot.RoslynMcpServer](https://www.nuget.org/packages/Kirnot.RoslynMcpServer)
- [S34] Gleam: [CHANGELOG v1.19.0](https://raw.githubusercontent.com/gleam-lang/gleam/v1.19.0/CHANGELOG.md), [endoflife.date](https://endoflife.date/gleam), [Gleam 1.0 (InfoQ)](https://www.infoq.com/news/2024/03/gleam-erlang-virtual-machine-1-0/)
- Also consulted: [Unity CoreCLR update, June 2026](https://discussions.unity.com/t/coreclr-scripting-and-serialization-update-june-2026/1723299) (Unity is moving from Mono to CoreCLR for C# 14 and .NET 10; not used above).

**Not verified this session:** Fantom's .NET backend history, Nemerle's and Boo's histories, Kotlin/Native's
memory-model change, NuGet's package count, Native AOT hello-world size, and Entity Framework's translation
errors. These are marked *(general knowledge)* where they appear.
