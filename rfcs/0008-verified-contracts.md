# RFC 0008: Verified contracts: property tests, a richer contract language, and tiered static checking

- **Status:** draft (December 22, 2026). Nothing in it is built. Hardik approved, December 22, 2026:
  - the `invariant` keyword;
  - reserving `old` (E500);
  - the run-time code range R500–R509;
  - a clause proved by the solver keeps its run-time check until at least 1.0.
- **Area:** language (part B), tooling (parts A and C)
- **Edition:** no. Every part is opt-in or adds checks to code that already has contracts. Part B adds
  one keyword, `invariant`, which is not a keyword today; a program that uses `invariant` as a name
  would need renaming (none of the 40 DricsBench references, the examples or the three G0 programs does).

## Summary

Drics contracts (`requires`, `ensures`) are checked only at run time today (R001, R002). This RFC makes
them work harder in three steps, each useful on its own:

- **A. Property tests from contracts** (`drics test --props`): generate inputs that satisfy `requires`,
  call the function, check `ensures`, and shrink a failure to a small counterexample. No solver. This is
  the first step and can be built in the prototype now.
- **B. A richer contract language**: quantifiers over collections, recognized from the existing
  `.all(...)` and `.any(...)` methods rather than new syntax; **type invariants**
  (`type Percent { v: Int } invariant v >= 0 and v <= 100`); and a decision on `old()`, which value
  semantics makes unnecessary today.
- **C. Tiered static checking** (`drics check --prove`): an optional SMT solver (z3, run as a
  subprocess, off by default, so the prototype keeps having no dependencies) proves what it can. Every
  clause gets one of three results: **proved**, **checked at run time** (unknown, as today), or
  **counterexample**. Counterexamples come back as JSON with concrete argument values that an agent can
  act on, and each one is replayed in the interpreter before it is reported.

Proofs never become required, and no run-time check is removed by this RFC. New codes: **E500–E549,
W500–W519 and R500–R509**.

## Motivation

**The competitors already check contracts statically** (docs/research/competitors.md):

- **Vera** proves contracts with Z3 in tiers: "VERIFIED (Tier 1)" statically, Tier 3 by `vera test`
  trials, and "a contract the solver cannot decide becomes a runtime check". It refuses unsatisfiable
  preconditions (its E538) and gives each query 10 s.
- **Vow** checks contracts with ESBMC bounded model checking and treats counterexamples as "first-class
  repair inputs" in a write, verify, read counterexample, fix loop.
- **Truss** proves contracts with its own prover and ships replayable proof certificates; its JSON
  diagnostics carry the unproved `goal`.
- **Sigil** (inerte) backs refinement types and `requires`/`ensures` with Z3, with "no proof scripts or
  user-facing SMT language".

Drics's position is different on purpose: "Truss proves what code computes; Drics controls what code
can do." Effects are the lead. But contracts are already in the language and in every DricsBench tier 2
task, and today they only catch a bug if a test happens to reach it:

```drics
fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo { lo } else { n }          // wrong when n > hi; only a test with n > hi finds it
}
```

`drics check` accepts this, and `drics test` passes unless someone wrote the test with `n > hi`. A model
in the DricsBench feedback loop gets help only from a hidden test. Part A would find `clamp(1, 0, 0)` in
milliseconds; part C would report it before any test runs, with the values, as JSON.

**Why in this order.** Property tests give most of the value to agents at a fraction of the cost
(competitors.md, idea 5: "it is the Tier 3 of #4"), and need no new syntax and no solver. Part B is what
makes A and C able to say anything about collections and data. Part C is the expensive one, so it comes
last and stays optional.

**What the contracts can already say.** Contracts are pure (E006), and since 0.5 they are type-checked.
They can already use function literals, so bounded quantifiers exist in the run-time language today.
This program checks and its test passes with prototype 0.5:

```drics
fn sum_pos(xs: List<Int>) -> Int
    requires xs.all(fn(x) { x >= 0 })
    ensures result >= 0
    ensures xs.is_empty() or result >= xs[0]
{
    xs.sum()
}

fn sorted_ins(xs: List<Int>, x: Int) -> List<Int>
    requires range(1, xs.len()).all(fn(i) { xs[i - 1] <= xs[i] })
    ensures result.len() == xs.len() + 1
    ensures range(1, result.len()).all(fn(i) { result[i - 1] <= result[i] })
{
    let mut out = []
    let mut done = false
    for y in xs {
        if not done and x <= y {
            out.push(x)
            done = true
        }
        out.push(y)
    }
    if not done { out.push(x) }
    out
}

test "contracts" {
    expect sum_pos([1, 2]) == 3
    expect sorted_ins([1, 3], 2) == [1, 2, 3]
}
```

## Design

### Part A: property tests from contracts (`drics test --props`)

**What it does.** For every top-level function that has at least one `requires` or `ensures` clause,
is not `main`, and whose parameter types all have generators (below), `drics test --props`:

1. generates argument values, keeping those for which every `requires` is `true`;
2. calls the function with the effects described below;
3. checks every `ensures` (R002), and also records any other run-time error the call stops with
   (R003 overflow, R004 division by zero, R005 bounds, R013 missing key, R001 from a callee). A callee's
   R001 inside the function is the function's fault, since its own `requires` held;
4. on a failure, **shrinks** the arguments to a smallest failing case, and reports it.

Ordinary `test` blocks still run as before; `--props` adds the generated runs after them.

**Generators** are derived from the parameter types, with no user code:

| Type | Values tried |
|---|---|
| `Int` | edge values first (0, 1, -1, the bounds of the parameters' other `Int`s, `i64::MIN`, `i64::MAX`), then small values, then a spread over the range |
| `Float` | 0.0, -0.0, 1.0, -1.0, small and large values; no NaN or infinity (the language cannot make them without R004) |
| `Bool`, `Unit` | every value |
| `Str` | `""`, one ASCII character, short ASCII and non-ASCII strings, whitespace, digits |
| `List<T>`, `Map<K, V>`, `Option<T>`, `Result<T, E>`, tuples | sizes 0, 1, 2 first, then up to 32 elements |
| records | every field generated |
| enums | every variant, payloads generated; recursive enums with a depth limit of 4 |
| type parameter `T` | instantiated at `Int`, then `Str`; with `T: Ord` the same (both are `Ord`) |
| function types | **no generator**: the function is skipped with W500 |

**Satisfying `requires`.** Generate-and-filter first. When fewer than 1 in 50 candidates pass, the
generator also reads simple clauses directly: `n >= c`, `n > c`, `n <= c`, `a <= b` between two
parameters, `xs.len() > 0`, `not s.is_empty()` and conjunctions of these bound the values it draws. A
function for which nothing passes after the budget gets W501 ("no generated input satisfies the
`requires` of `f`"), which is often a sign the precondition is wrong.

**Effects.** A function with no `uses` is run directly. A function with effects is run only for the
effects that can be faked safely: `Clock` gets a fixed fake time and `Env` an empty environment. `Io`
output is captured and discarded. A function that uses `File` or `Net` is skipped with W502 until
RFC 0002/0005's test fakes exist; when they do, `--props` uses them. Contracts themselves are pure
(E006), so evaluating them is always safe.

**Budget and determinism.** 200 cases per function by default (`--props=N`), at most 1 s per function,
from a seed printed in the output and accepted as `--seed S`, so every failure reproduces exactly. There
is no randomness outside the seed.

**Output.** The human form shows the clause, the shrunk arguments, the result and the replay command:

```
error[R002]: contract broken: `clamp` ensures `result >= lo and result <= hi`
 --> clamp.drc:3:13
  = note: found by --props after 7 cases (seed 1834), shrunk from clamp(91, -4, 12)
  = note: arguments: n = 1, lo = 0, hi = 0; result = 1
  = fix: replay with `drics test clamp.drc --props --seed 1834 --only clamp`
```

With `--json`, the diagnostic keeps its code (R002 here) and gains a `counterexample` object, the same
shape as part C's (below), with `"source": "props"`.

### Part B: a richer contract language

**B1. Quantifiers: no new syntax.** Drics already has the bounded quantifiers a contract needs:
`xs.all(fn(x) { P })`, `xs.any(fn(x) { P })`, and, over indexes, `range(a, b).all(fn(i) { P })`. They
work at run time today (the example above). This RFC **does not add `forall`/`exists` syntax**, by the
"one way" principle; instead it specifies that parts A and C treat these forms as quantifiers:

- `C.all(fn(x) { P })` over a `List` or `range(a, b)` is `∀x ∈ C. P`, and `.any` is `∃`.
- A `Map` is quantified through `m.keys().all(...)`.
- Inside a contract, the function literal must be pure (already E006) and must not capture a `let mut`
  variable (contracts have none).
- Part C translates them to SMT quantifiers over the sequence index, with `range(a, b)` as
  `a <= i < b`. Nested quantifiers are allowed; part C gives up (unknown) beyond depth 2.

**B2. Type invariants.** A record type may have `invariant` clauses after its fields:

```drics
type Percent {
    v: Int
} invariant v >= 0 and v <= 100

type Span {
    start: Int
    end: Int
} invariant start <= end
```

- The clause is a `Bool` expression over the type's own fields, by name. It must be pure (E006, as for
  any contract) and may call pure functions.
- It is checked **every time a value of the type is made or changed**: at a struct literal, at a field
  assignment `p.v = x`, and at a whole-value assignment. A value cannot be changed any other way
  (value semantics), so this is complete. A broken invariant stops the program with **R500**, which
  blames the code that built or changed the value.
- Inside functions, an invariant is an assumption: parts A and C may assume it for every parameter of
  the type, and must prove it at every construction (part C) or generate only values that satisfy it
  (part A).
- Invariants on enums and on generic records are not in this RFC (open question 4).

**B3. `old()`: not added now.** Truss needs `old(x)` because its functions mutate borrowed values. In
Drics, parameters are immutable and passed by value, and in an `ensures` clause every parameter already
holds the argument value ([fn.ensures]). So `old(x)` would always equal `x`. This RFC reserves the name
`old` in contracts (E500 if used, with the note "parameters already hold their values at entry") and
leaves its meaning to the RFC that adds `inout` parameters (PLAN 4.4), the first feature that would make
it mean something.

**B4. Contract functions.** A pure function used in a contract (`fn is_sorted(xs: List<Int>) -> Bool`)
is allowed today. Part C treats a pure, non-recursive function with no loops as a definition it can
unfold; any other function is opaque, so part C knows only its contracts.

### Part C: tiered static checking (`drics check --prove`)

**Off by default.** `drics check` is unchanged. `drics check --prove` (and `drics test --prove`) looks
for z3: the `DRICS_Z3` environment variable, else `z3` on `PATH`. If it is not found, the run continues
with every clause "checked at run time" and one W512 ("z3 was not found, so no contract was proved"),
with the fix "install z3, or set `DRICS_Z3`". The prototype links nothing new; it writes SMT-LIB 2 to the
solver's standard input and reads its answer. Any SMT-LIB solver that accepts the same logic (cvc5) can be
used through `DRICS_Z3`.

**What gets checked.** For every function with contracts, these obligations:

1. each `ensures` clause, assuming the `requires` clauses and the invariants of the parameters;
2. at each call of a function with `requires`, those clauses, assuming what holds at the call;
3. each construction of a type with an invariant;
4. the satisfiability of the `requires` clauses (an unsatisfiable precondition is E512);
5. with `--prove=safety`, also the run-time safety checks in the body: overflow (R003), division by zero
   (R004), index bounds (R005) and missing map keys (R013). Off by default, because it is noisy.

**The three tiers.** Each obligation gets one result, shown in `--json` and summarized in the human form:

| Result | Meaning | What happens |
|---|---|---|
| **proved** | the solver showed it holds for every input | no message; listed in JSON; the run-time check **stays** (see "trust" below) |
| **run-time** | the solver returned `unknown`, timed out, or the clause is outside the fragment | no message (W510 only with `--prove=verbose`); checked at run time as today |
| **counterexample** | the solver found inputs that break it, and the interpreter confirmed them | E510 / E511 / E513 with the values, as JSON |

**The fragment that tier 1 handles.** Chosen so that the encoding is small and the answers are fast:

- `Int` as mathematical integers. This is sound for `ensures`: every Drics Int operation is
  overflow-checked (R003), so on any execution that reaches `return`, the machine values equal the
  mathematical ones. Overflow itself is only checked with `--prove=safety`.
- `Bool`, `if`, `match` on enums (as tags plus payloads), `Option` and `Result`, records and tuples
  (as products), `let`, and `return`.
- `List<T>` and `Str` as SMT sequences, with `len()`, indexing, `slice`, `+`, `contains`, `is_empty`,
  `first`, `last`, `push` on a copy; `Map<K, V>` as an array with a key set.
- Calls: **modular**. A call is replaced by the callee's contracts (`requires` checked, `ensures`
  assumed); a contract function (B4) may be unfolded.
- Quantifiers from B1.
- **Outside the fragment** (always "run-time" in tier 1): `Float`, string content operations (`split`,
  `replace`, `upper` ...), `sort`, higher-order methods other than the B1 quantifiers, and loops.

**Loops and recursion.** Drics has no loop invariants, and this RFC does not add them (open question 1).
A function whose body has a `for` or `while` loop gets **no proof**, only a search for counterexamples:
the loop is unrolled up to 8 iterations (bounded model checking, as Vow uses ESBMC), and any
counterexample found is real, because it is replayed. Recursion is handled by the modular rule: a
recursive call assumes the function's own `ensures`, which is sound for partial correctness and is
stated as such (termination is not checked; see CORE_CALCULUS.md's `Div`).

**Every counterexample is replayed.** Before E510, E511 or E513 is reported, the interpreter runs the
function (or the call) with the solver's values, exactly as part A does. If the run does not fail, the
result is "run-time" instead, and the mismatch is logged with `--prove=verbose` as a likely encoding bug.
So **a false counterexample is never shown**, and the solver is not trusted for errors.

**Trust.** A "proved" result depends on the encoding and on z3, neither of which is verified. This RFC
therefore keeps every run-time contract check, including for proved clauses. Removing checks that are
proved is the `proved` build profile of PLAN 4.3 and 4.6, a later decision. Proved results are recorded
so that this is possible later.

**Time.** 2 s per obligation and 30 s per file by default (`--prove-timeout`), so a check stays
interactive. Results are cached by a hash of the function's source and its callees' contracts in
`target/prove/`, so an unchanged function is not re-proved. The cache is advisory and safe to delete.

**JSON.** Each counterexample, from part A or C, has the same shape, so one agent loop handles both:

```json
{
  "severity": "error",
  "code": "E510",
  "message": "`clamp` does not always ensure `result >= lo and result <= hi`",
  "file": "clamp.drc", "line": 3, "column": 13,
  "fix": null,
  "notes": ["proved 1 of 2 clauses; this one has a counterexample"],
  "counterexample": {
    "source": "solver",
    "function": "clamp",
    "clause": "result >= lo and result <= hi",
    "args": {"n": 1, "lo": 0, "hi": 0},
    "result": 1,
    "path": ["3:5 n < lo is false", "6:5 else branch"],
    "replayed": true,
    "replay": "drics test clamp.drc --props --only clamp --args '{\"n\":1,\"lo\":0,\"hi\":0}'"
  }
}
```

`args` and `result` use the same value syntax as the JSON output of `drics run`. `path` names the
branches taken, so an agent knows which line to change. A summary object with the counts of proved,
run-time and counterexample obligations per function ends the output.

### New error codes

Ranges in use: RFC 0001 E101–E106, RFC 0002 E200–E229, RFC 0003 E230–E299, RFC 0004 E300–E339,
RFC 0005 E340–E369, RFC 0006 E400–E439, RFC 0007 E440–E499. No RFC uses W1xx–W9xx or an R range.
This RFC takes **E500–E549**, **W500–W519** and **R500–R509**; the unused codes in each range are
reserved for its follow-ups.

| Code | Part | Message | Fix |
|---|---|---|---|
| W500 | A | `f` was not property-tested: parameter `p` has type `T`, which has no generator | "give `f` a test, or a wrapper without function parameters" |
| W501 | A | no generated input satisfies the `requires` of `f` | "check the precondition; it may be impossible" |
| W502 | A | `f` was not property-tested: it uses `File` (or `Net`), which `--props` cannot fake yet | — |
| E500 | B | `old` is not available: parameters already hold their values at entry | "write the parameter itself" |
| E501 | B | an `invariant` can only name the fields of its type: `x` is not a field of `T` | "did you mean ...?" |
| E502 | B | `invariant` on an enum or a generic type is not supported | — |
| R500 | B | invariant broken: `T` requires `P` | notes: the field values, and the line that built or changed the value |
| E510 | C | `f` does not always ensure `Q` | the counterexample (JSON `counterexample`) |
| E511 | C | this call can break the precondition `P` of `g` | the counterexample; "check it first, as in `if P { ... }`" |
| E512 | C | the `requires` clauses of `f` can never all hold | "remove or weaken one" |
| E513 | C | this may fail at run time: overflow / division by zero / index out of bounds / missing key (`--prove=safety`) | the counterexample |
| E514 | C | this value may break the invariant of `T` | the counterexample |
| W510 | C | `P` was not proved (unknown / timed out / outside what `--prove` handles), so it is checked at run time | shown only with `--prove=verbose` |
| W511 | C | `f` has a loop, so `--prove` only searched for counterexamples up to 8 iterations | shown only with `--prove=verbose` |
| W512 | C | z3 was not found, so no contract was proved | "install z3, or set `DRICS_Z3`" |

Each new code gets a README entry and a test when it is built. E510–E514 are errors only under
`--prove`; without it they are never reported.

### Effects

No function can do anything new, and no effect rule changes. Part A runs user functions only with
effects it can fake or that touch nothing outside (`Io` captured), and skips the rest (W502). Part C runs
no user code except the replay, which is the same as part A. Type invariants are pure (E006).

The **toolchain** gains one new behavior: `--prove` starts an external program. This is a tooling
security question, not a language one: the solver is chosen explicitly (`DRICS_Z3` or `PATH`), its path is
printed with `--prove=verbose`, it receives only the SMT-LIB text of the contracts and bodies (no file
access is needed), and `--prove` is never on by default or in `drics run`. A sandboxed agent run
(RFC 0007, `--allow`) does not imply `--prove`.

## What can be built in the prototype now

1. **Part A, in full** (small–medium): generators from `types.rs` types, filtering and simple-bound
   reading of `requires`, shrinking, the seed, `--props` on `drics test`, the JSON `counterexample`
   object, W500–W502. About 800–1,200 lines of Rust in a new `src/props.rs`, no dependencies. It can be
   measured at once on DricsBench tier 2, whose tasks have contracts: how many wrong model answers that
   pass the visible tests does `--props` catch?
2. **B2 type invariants and B3's E500** (small): parser, checker (E006, E501, E502), and R500 in the
   interpreter at struct literals and assignments.
3. **B1** needs no prototype change for run-time checking; part A can use it at once to generate
   lists that satisfy `xs.all(...)` by filtering.
4. **Part C, tier 1 for loop-free functions over Int, Bool, Option, Result, records and tuples**
   (medium): an SMT-LIB 2 printer from the typed syntax tree, the subprocess, the replay, E510–E512 and
   W510/W512. About 1,500 lines. Lists, strings, maps and quantifiers (sequences) and the loop unrolling
   come second.
5. **Tests without z3 in CI.** The tests of part C use a recorded-answer solver: `DRICS_Z3` pointing at a
   small script in `tests/` that returns canned `sat`/`unsat` answers and models, so CI needs no z3 and
   no test is skipped. One extra CI job on Linux installs z3 and runs the same tests against the real
   solver (CI configuration is trusted base: Hardik decides).

## Checklist (all required before acceptance)

- [x] **Principles:** visible over implicit (each clause's tier is reported), one way (quantifiers
  reuse `.all`/`.any`; no `forall` syntax; no proof language), local reasoning (modular checking by
  contracts), the compiler teaches (counterexamples with values and a replay command).
- [ ] **Reference:** paragraphs `[fn.invariant]`, `[fn.invariant.check]`, `[test.props]` and a new
  chapter `verify.md` for part C are not yet drafted.
- [ ] **Proof:** part C relies on an encoding of the typed core into SMT-LIB. The model needs a
  statement of what "proved" means (partial correctness of the encoding relative to CORE_CALCULUS.md's
  semantics), but proving the encoder correct is not required for this RFC, because proofs remove no
  check and counterexamples are replayed.
- [ ] **AI:** measure on DricsBench tier 2: the share of wrong answers that pass visible tests and that
  `--props` (then `--prove`) catches, and the feedback-run pass rate with counterexample JSON in the
  loop. Add a "spec mode" task set (signature and contracts given, as Vow's benchmark) to
  bench/xlang.
- [x] **Compatibility:** nothing changes without `--props` or `--prove`, except the new keyword
  `invariant` and the reserved `old` in contracts.
- [ ] **Cost:** part A target: under 1 s per function at the default budget. Part C target: under 2 s
  per obligation, 30 s per file, cached; measure on the three G0 programs.
- [x] **Security:** no new effect, no change to effect rules; one new subprocess in the toolchain, opt-in
  and explicit (see Effects).

## Costs

| Part | Build cost | Run cost | Maintenance |
|---|---|---|---|
| A | small–medium | ~1 s per function, only with `--props` | generators follow the type list; low |
| B | small | one check per construction and field write of a type with an invariant | low |
| C tier 1 | medium | solver time, cached; zero without `--prove` | the encoding must follow every language change, the main long-term cost |
| C sequences, quantifiers, loops | medium–large | more solver time and more "unknown" | z3 behavior on quantifiers changes between versions; pin a tested version |

## Alternatives

- **Do nothing:** contracts stay run-time only. Agents keep getting no help from contracts until a hidden
  test reaches the bug, and every competitor except Aver checks contracts statically.
- **Mandatory proofs, as Truss:** contradicts PLAN 2.2 ("proofs in Drics are opt-in per function") and
  the agent-ease bet; the token cost of proofs for agents is the open question about Truss.
- **Bounded model checking only, as Vow (ESBMC):** finds counterexamples but rarely proves; it needs a
  large external tool. This RFC uses bounded unrolling only for loops, as one tier.
- **A built-in solver** (writing a decision procedure in the prototype): keeps "no dependencies" but is
  months of work and less capable; the subprocess keeps the dependency optional and replaceable.
- **Refinement types (`type Percent = Int where ...`) instead of invariants:** more general, but adds
  subtyping to RFC 0001's type system, which is trusted base. Record invariants give the main use without
  touching typing; refinements can follow if real programs need them.
- **`forall x in xs: P` syntax:** clearer to read, but a second way to write `xs.all(fn(x) { P })`.

## Open questions

1. **Loop invariants.** Should Drics add `for x in xs invariant P { ... }` so loops can be proved, or keep
   loops as counterexample-search only and encourage `fold`/recursion in code that is meant to be
   proved? Loop invariants are the main burden in Dafny and Verus.
2. **Trusting proofs.** When, if ever, may a proved clause lose its run-time check? Only in a `proved`
   build profile (PLAN 4.6), only for a pinned z3 version, only with a certificate the toolchain can
   re-check?
3. **Counterexamples as errors.** E510–E514 are errors under `--prove`. Should a confirmed counterexample
   be an error in plain `drics check` once part C is fast enough, since it is a real bug?
4. **Invariants on enums and generic records:** needed by RFC 0005's actuator envelopes; is a per-variant
   invariant enough?
5. **R-code ranges.** R codes have been numbered one after another (R000–R014, and R015 in 0.6). This RFC
   proposes R500–R509 for its run-time code, mirroring its E range. Hardik decides whether R codes get
   ranges like E codes.
6. **The `Llm` effect and property tests:** if RFC 0007 adds a model-call effect, `--props` should fake it
   with recorded answers from the effect journal, not skip it.
