# The Drics Reference, 0.9.3

*Neodrics Technologies. Status: draft, describing prototype 0.9.3 as implemented in `src/` and checked
against `target/release/drics` on December 23, 2026 (the build that says `drics 0.9.3`; see
[What changed in 0.9.0 to 0.9.3](#what-changed-in-090-to-093)), for modules, `import`, `pub` and
effect budgets (RFC 0009, new chapter 13), BigInt, `Heap`, the order of lists, user functions that
shadow built-in functions, the error E032 and the bytecode VM; prototype 0.8.1 for `for` over tuples,
`--props=extreme` and the other 0.8.1 changes; prototype 0.7 and 0.8 for the effect journal, property
tests, the formatter, typed holes, `--prove` and the other 0.7 and 0.8 changes (RFC 0006, RFC 0008
parts A and C); prototype 0.6 for the sandbox and `drics fix` (RFC 0007); prototype 0.5 for static
types, generics and the effects of function values (RFC 0001); and prototype 0.2 for everything else.
Features added in 0.3 and 0.4 (tuples, `if let`, `|` patterns, inferred effects of function literals,
and the codes P009, E027 to E030 and R014) are in README.md but not yet specified here. License:
Apache 2.0. See [What changed in 0.9.0 to 0.9.3](#what-changed-in-090-to-093),
[What changed in 0.8.1](#what-changed-in-081), [What changed in v0.7 and v0.8](#what-changed-in-v07-and-v08),
[What changed in v0.6](#what-changed-in-v06), [What changed in v0.5](#what-changed-in-v05) and
[What changed from v0.1](#what-changed-from-v01).*

## Purpose

This is the numbered, testable specification of Drics as the prototype implements it today. It is the
first layer of the specification described in docs/PRODUCTION.md section 2.1: compiler writers, tool
writers and reviewers use it to know exactly what a program means and which diagnostic it gets.

The **source code is the ground truth**. Where the code and README.md or docs/PLAN.md
disagree, this Reference documents the code, and lists the disagreement under [Errata](#errata). The
target design in docs/PLAN.md section 4 is not described here unless the prototype implements it.

## How paragraphs are numbered and cited

Each normative paragraph starts with a stable ID in brackets on its own line, followed by one to a few
sentences:

```
[expr.binary.overflow]
Int `+`, `-`, `*`, `/` and `%` are checked. ...
```

- An ID is `chapter.topic[.subtopic]`, in lowercase with `.`, `-` and `_`. The chapter prefixes are
  `lex`, `types`, `expr`, `stmt`, `fn`, `effects`, `builtins`, `test`, `diag`, `enum`, `tool` and,
  since 0.9.0, `mod`.
- IDs never change meaning and are never reused. A removed paragraph keeps its ID retired.
- Cite a paragraph by its ID in brackets, such as `[fn.requires.blame]`, in tests, RFCs, issues and
  commit messages. A conformance test names the paragraph it checks (docs/PRODUCTION.md section 2.2).
- Text that is not under an ID, such as chapter introductions, notes in diagnostics.md sections 9.3
  and 9.4, and examples, is informative.
- Code examples use the fence `drics`, and are whole programs that `docs/reference/check_reference.py`
  checks against the binary with the conventions of the Book (`docs/book/check_book.py`): a comment
  `// error: E003`, `// warning: W004` or `// runtime error: R005` at the end of a line gives the
  diagnostic that line produces, `// output: TEXT` lines give what `drics run` prints, a block with
  `test "` must pass `drics test`, and a block with no marker must check clean and be in the
  formatter's layout. An HTML comment `<!-- ref: ... -->` before a block takes the Book's directives
  (`as=`, `run=`, `test=`, `exit=`, `nofmt`, `nocheck`) and `covers=label,label`. A ```console block is
  a transcript of `drics` commands, checked the same way.
- A paragraph is tested when a test of `tests/*.rs` cites its ID in a comment, when its row in
  [conformance.md](conformance.md) names an existing test, when its text names an existing test in
  backquotes ("Tested by `name`"), or when a passing example follows it (before the next ID or
  heading) or names it with `covers=` or a `// [label]` comment. `check_reference.py` lists the
  paragraphs that nothing tests; at 1.0 there are none (docs/PRODUCTION.md section 14).

## Chapters

| # | Chapter | Paragraphs | Status |
|---|---|---|---|
| 1 | [Lexical structure](lexical.md) | 30 | v0.2, with the hole token [lex.hole] added for v0.8, and **for 0.9.x** the keywords `import` and `pub`, the `!` edit of L007, and [lex.source] |
| 2 | [Types](types.md) | 62 (+1 retired) | v0.5: static types, inference, generics, bounds; v0.6 revisions; **0.9.1: BigInt ([types.bigint]), `Heap<T>` ([types.heap]), lists are `Ord` ([types.ord.list])**, and BigInt in `Ord`, `Eq` and `Key` |
| 3 | [Expressions](expressions.md) | 71 | v0.2, with the v0.5, v0.6, v0.8 (3.15, typed holes) and 0.8.1 revisions, and **for 0.9.x** `a == not b` and P011 ([expr.not.after-compare]), the Option/Result E101 ([expr.match.option-result]), BigInt arithmetic ([expr.binary.bigint]), the order of lists, and calls of functions that shadow built-ins |
| 4 | [Statements](statements.md) | 38 | v0.2, with v0.6, v0.7 and 0.8.1 revisions, and **for 0.9.x** E032 instead of W007 ([stmt.dropped-result]) and `import`/`pub` at the top level |
| 5 | [Functions and contracts](functions.md) | 50 | v0.2, with 5.9 (`--props`, `--prove`) from v0.7, v0.8 and 0.8.1, and **[fn.decl.unique] for 0.9.2** (shadowing built-in functions) |
| 6 | [Effects](effects.md) | 48 | v0.6 (sandboxed runs, 6.8), with 6.9, the effect journal (v0.7), and **0.9.x** revisions of [effects.builtin], [effects.fn-methods] and [effects.pending] |
| 7 | [Built-in functions and methods](builtins.md) | 64 | v0.2, with v0.5 revisions, and **7.6, added in 0.9.1**: `big`, `Heap()`, BigInt's methods, `parse_big`, `split_once`, `slice_from`, `List.min`/`max`, `Result.or_err`, `Option.or_else` and the heap's methods |
| 8 | [Tests](tests.md) | 12 | v0.2, with [test.uses], [test.run] and [test.in-file] **revised for 0.9.x** (modules, budgets, compact output) |
| 9 | [Diagnostics](diagnostics.md) | 10 (+ table of all 118 codes, two of them retired) | **Revised for 0.9.3**: P011, E032 (W007 retired), E600 to E616, W600 and W601; the fix ids of 0.9.x; the edit keys `file` and `applicability` |
| 10 | [Conformance](conformance.md) | | 582 paragraphs, 2 untested (`check_reference.py`, December 24, 2026) |
| 11 | [Enums](enums.md) | 15 | v0.2, with [enum.eq] revised for v0.5, [enum.exhaustive] for 0.8.1 and [enum.variant.global] for 0.9.x |
| 12 | [Tooling](tooling.md) | 51 | v0.6, v0.7 and v0.8, with **0.9.x**: entry files of a program of modules, `fix --likely`, `test --verbose`/`--compact`, the trace's `"module"`, and **12.13, the engines (0.9.3)** |
| 13 | [Modules](modules.md) | 40 | **New for 0.9.0** (RFC 0009), revised for 0.9.1 and 0.9.2: files, roots and paths, `import`, `as`, qualified names, `pub`, cycles, `drics.toml` and effect budgets, and the tools across modules |

**Not yet specified, because the prototype does not have them:** user-defined traits, sized
numeric types, user-defined methods, build profiles, declared test fakes (`with Db = ...`; only
recorded ones exist), capability passing, type invariants (RFC 0008 part B), proofs of loops,
package dependencies other than `path` ones (registry and `git` sources are E612; [mod.dep] since 0.9.25), the reserved modules `sql` and `ui` (E613) and `drics context`; `drics mcp` exists but has no paragraphs yet (`Set<T>` since 0.9.10 and the `std.` modules of 0.9.10 to 0.9.21 are
specified in [types.builtin] and builtins.md sections 7.7 to 7.18). When a feature lands, new paragraphs get new IDs, and paragraphs it changes are
revised in place.

## What changed in 0.9.0 to 0.9.3

Checked against `target/release/drics` 0.9.3. Each item names the version that brought it.

**0.9.0: modules (RFC 0009) and three fixes from Run 8**

- **New chapter 13, [modules.md](modules.md)** (40 paragraphs, [mod.file] to [mod.contracts]): one file
  is one module, named by its path under the root (the nearest directory with a `drics.toml`);
  `import a.b` and `import a.b as c`, which bind one name; qualified names `m.f`, `m.T`, `m.V`; `pub`
  on `fn`, `type` and `enum`; no cycles; `drics.toml` with `[package]` (`name`, `version`, `effects`)
  and `[modules]` effect budgets, most specific entry first; the codes E600 to E616, W600 and W601;
  `capabilities` per module; `drics fix --likely`; and the trace event's `"module"`.
- `import` and `pub` are keywords; `as` is not ([lex.keyword], [lex.keyword.not-reserved]). The top
  level has `import` lines and `pub` ([stmt.toplevel]).
- **The E101 of an Option/Result mix-up** ([expr.match.option-result]): a `match` on a Result with
  `Some`/`None` arms, or the other way, is one E101 that names the real type, with the right patterns or
  `.ok()` / `.ok_or(e)`, and the edits `result-patterns` and `option-patterns`.
- **`a == not b`** parses as `a == (not b)` ([expr.not.after-compare], [expr.precedence]); after `<`,
  `<=`, `>` or `>=` it is the new parse error **P011**, with the edit `parenthesize-not`.
- **L007's `!` has an edit**, `not-operator` ([lex.punct.rejected]).
- Edits carry `"file"` in a program of several files, and `"applicability":"likely"` for an edit to
  another module's `pub` signature ([diag.edit]).

**0.9.1: a small standard library, E032, and compact tests**

- **BigInt** ([types.bigint], [expr.binary.bigint], [builtins.fn.big], [builtins.method.bigint],
  [builtins.method.parse_big]): integers of any size, `Eq`, `Ord` and `Key`, never mixed with Int.
- **`Heap<T>`** ([types.heap], [builtins.fn.heap], [builtins.method.heap]): a min-heap of `Ord` items,
  a value like the other collections, `Eq` but not `Ord`.
- **Lists are `Ord`** when their items are, compared lexicographically, a prefix first
  ([types.ord.list], [types.bound.ord], [expr.compare.order]); they are not `Key`.
- **New methods**: `split_once`, `slice_from`, `List.min` and `List.max`, `Result.or_err`, and
  `Option.or_else` ([builtins.method.split_once] to [builtins.method.or_else]); `.or_err()` on an
  Option and `.ok_or()` on a Result are E104 with a rename edit.
- **E032 replaces W007** ([stmt.dropped-result]): a thrown-away result of a call that does nothing
  else is an error, so the program does not run. W007 is retired.
- **`drics test` is compact by default** ([tool.test], [test.run]): only failures and the totals;
  `--verbose` lists every test, `--compact` is kept, and both together are a usage error.
- **E606 is narrower** ([mod.shadow]): a local named like an import is an error only where it is used
  with `.`, and the edit `rename-import` renames the import.
- **Tests and budgets** ([mod.budget.tests], [test.uses]): a test may use an effect outside its
  module's budget only if it declares it; otherwise E610, whose fix and edit `add-uses` add the `uses`.

**0.9.2: shadowing, and maps as B-trees**

- **A user function shadows a built-in function** of the same name ([fn.decl.unique], [expr.call],
  [expr.var], [effects.builtin]), in the checker, the interpreter, the sandbox and the journal;
  the constructors `Ok`, `Err`, `Some`, `Map` and `Heap`, built-in types and methods cannot be
  shadowed (E011).
- **Maps are B-trees** in the interpreter (`src/interp.rs`), so a key is found, added or removed in
  logarithmic time. The order of keys, printing and equality are unchanged ([types.map]), so no
  paragraph changed. `for i in range(a, b)` no longer builds the list, with the same behavior.

**0.9.3: the register VM**

- **Programs run on a register bytecode VM by default** ([tool.engine], new section 12.13); the
  tree-walker stays the reference semantics, and runs tests' bodies, contracts and what the VM does not
  lower. `DRICS_ENGINE=tree` runs everything on the tree-walker, and `DRICS_VM_REPORT` prints what the
  VM lowered ([tool.engine.report]). The semantics are the same, so no other paragraph changed.

**Paragraphs.** New: the 40 of modules.md, [types.bigint], [types.heap], [types.ord.list],
[expr.not.after-compare], [expr.binary.bigint], [expr.match.option-result], [builtins.fn.big],
[builtins.fn.heap], [builtins.method.bigint], [builtins.method.parse_big], [builtins.method.split_once],
[builtins.method.slice_from], [builtins.method.minmax], [builtins.method.or_err],
[builtins.method.or_else], [builtins.method.heap], [tool.engine] and [tool.engine.report] (58 in all).
Revised in place: [lex.source], [lex.keyword], [lex.keyword.not-reserved], [lex.keyword.predeclared],
[lex.punct], [lex.punct.rejected], [types.builtin], [types.no-conversions], [types.map.keys],
[types.no-generics], [types.bound.eq], [types.bound.ord], [types.bound.key], [expr.precedence],
[expr.var], [expr.call], [expr.call.unknown], [expr.unary.neg], [expr.binary.arith],
[expr.binary.div-zero], [expr.compare.eq], [expr.compare.order], [stmt.toplevel],
[stmt.dropped-result], [fn.decl.unique], [effects.builtin], [effects.fn-methods], [effects.pending],
[builtins.show], [builtins.fn.minmax], [builtins.method], [builtins.method.to_float],
[builtins.method.to_int], [builtins.method.len], [builtins.method.is_empty], [builtins.method.sort],
[test.uses], [test.run], [test.in-file], [diag.json], [diag.edit], [diag.edit.ids], [diag.phases],
[diag.unused-codes], [enum.variant.global], [tool.commands], [tool.options], [tool.usage-errors],
[tool.test], [tool.run.json], [tool.props], [tool.props.options], [tool.prove.options],
[tool.capabilities], [tool.fix], [tool.trace], [tool.trace.values] and [tool.fmt]. No paragraph was
retired; the code W007 was. The formal rules for BigInt, `Heap` and the order of lists are a
**amendment** to [docs/CORE_CALCULUS.md](../CORE_CALCULUS.md) (Amendment A, sections 2.1 and
2.3), approved by Hardik on December 23, 2026.

## What changed in 0.8.1

Prototype 0.8.1 is a release of fixes and two small additions: `for` over tuples (P010) and
`--props=extreme`. It fixes errata E8, E38 and E44 to E48; README resolves E18. The build checked is
the one of December 22, 2026, 18:14.

- **New syntax: `for (a, b) in xs`** ([stmt.for.tuple]). The loop variable may be a tuple of names
  and `_`, at any depth; it means a `let` with that pattern at the top of the body. A pattern that
  could fail to match, such as `(0, s)` or `Some(s)`, is the new parse error **P010**, with a fix
  that says to `match` each item. [stmt.for] is revised.
- **R018, the hole guard** ([expr.hole.guard]): a hole reached at run time, in code that was never
  checked, is R018 "the hole `?x` has no value: fill it before running", not R006.
- **`--props` keeps Ints ordinary** ([fn.contract.props.gen], [tool.props.options]): generated Ints
  stay within 1,000,000 of 0, so an overflow is reported only when ordinary inputs cause it.
  **`--props=extreme`** also tries the smallest and largest Int and any 64-bit value, as 0.8.0 always
  did, and its replay command says so.
- **`--prove` across functions with effects** ([fn.contract.prove.effects],
  [fn.contract.prove.replay]): a call of an effectful built-in or function is an opaque value,
  limited only by the callee's `ensures`; a counterexample is replayed against an empty trace, so no
  real effect happens. A loop is not followed, but only what depends on the variables it changes
  becomes unsupported: those variables are fresh values after it ([fn.contract.prove.fragment]).
- **Smaller counterexamples** ([fn.contract.prove.shrink]): z3 is asked again with tight bounds
  (`|n| <= 10`, then 1,000, then 2^31), and the arguments are then shrunk as `--props` shrinks them.
- **W512 and W513** are reported at the first obligation, not at 1:1 ([tool.prove.no-solver]).
- **Clause text on one line** in R001, R002 and R008 and in the `--props` and `--prove` reports
  ([fn.contract.text]): a contract or `expect` that `drics fmt` splits over lines is quoted as if
  written on one.
- **Exhaustiveness over tuple sub-patterns** ([expr.match.exhaustive], [expr.match.exhaustive.partial],
  [enum.exhaustive]): `Ok((n, s))` covers `Ok`, and `Seg((x, _), _)` covers `Seg`.
- **Errata fixed**: E8 (a mutating method's receiver indices come before its arguments), E38 (one
  W003 per call), E44 (E512 for a function whose only contract is `requires`, and with `safety`, E513 in every
  function), E45 (`ensures true` is
  proved), E46 (a hole never suggests `_`), E47 (a comment in a parameter list is kept), E48
  (`--prove --only` with no such function is a usage error). **E18** is resolved in README. New:
  **E49** (README did not describe `for (a, b)` or P010; fixed).
- New paragraph: [stmt.for.tuple]. Revised in place: [stmt.let], [stmt.for], [expr.eval-order],
  [expr.method.mutating], [expr.match.exhaustive], [expr.match.exhaustive.partial],
  [expr.hole.scope], [enum.exhaustive], [effects.unknown-call], [fn.contract.props.gen],
  [fn.contract.prove.obligations], [fn.contract.prove.results], [fn.contract.prove.replay],
  [tool.commands], [tool.options], [tool.props.options], [tool.props.report], [tool.props.json],
  [tool.prove.options], [tool.prove.no-solver], [tool.fmt.keep] and [diag.unused-codes]. No paragraph
  was retired.

## What changed in v0.7 and v0.8

Prototype 0.7 implements the effect journal (RFC 0006, "the effect journal"; docs/research/PLAN-TO-RANK-1.md
section 5, step 2), property tests from contracts (RFC 0008 part A) and W008, and fixes errata E40 to
E43. Prototype 0.8 implements `drics fmt` (docs/PLAN.md, "the formatter has no options"), typed holes
and `drics check --prove` (RFC 0008 part C, tier 1).

- New in effects.md: section 6.9, the effect journal ([effects.journal] to [effects.journal.limits]),
  with the argument that a trace is complete because every effect passes through a built-in
  ([effects.journal.complete]), and the rules of replay (R016), fakes (R017) and their sandbox.
- New in tooling.md: `--record` ([tool.run.record]), `--fakes` ([tool.test.fakes]), `drics replay`
  ([tool.replay] to [tool.replay.diff]), the trace format v1 ([tool.trace] to [tool.trace.errors],
  E445), `--props` ([tool.props] to [tool.props.json], with the `counterexample` object), the `hole`
  object ([tool.hole.json]), `drics check --prove` ([tool.prove] to [tool.prove.dump], with the
  `counterexample` and `prove` objects, `DRICS_Z3` and `DRICS_PROVE_DUMP`), and `drics fmt`
  ([tool.fmt] to [tool.fmt.style]).
- New in functions.md: section 5.9, what `--props` checks and how it generates and shrinks
  ([fn.contract.props] to [fn.contract.props.meaning], W500 to W502, R501), and what `--prove`
  proves, its fragment, its model and why a proof is sound for partial correctness while every
  run-time check stays ([fn.contract.prove] to [fn.contract.prove.runtime-kept], E510 to E513, W510,
  W512, W513); and [fn.contract.text].
- New in lexical.md and expressions.md: the hole token `?name` ([lex.hole]) and `_` as a value, and
  section 3.15, typed holes ([expr.hole] to [expr.hole.guard], E031, R018).
- New in statements.md: W008, a lost change to a copy ([stmt.lost-update]).
- New in diagnostics.md: the codes E031, E445, E510 to E513, W008, W500 to W502, W510, W512, W513,
  R016, R017, R018 and R501, the fix ids `write-back` and `fill-hole`, and the keys `counterexample`,
  `hole` and `prove`; "E031 unassigned" is gone from [diag.unused-codes].
- Revised in place: [lex.ident.underscore], [lex.punct], [stmt.assign.compound] (errata E43),
  [fn.contract.always], [effects.pending], [tool.commands], [tool.options], [tool.usage-errors]
  (errata E41), [tool.channels], [tool.check], [tool.check.json], [tool.test], [tool.allow]
  (`replay` takes it), [tool.allow.errors.json] (errata E40), [tool.fix], [tool.exit], [diag.json],
  [diag.edit.ids], [diag.phases], [diag.exit] and [diag.unused-codes].
- No paragraph was retired.

**The first 0.8.1 fixes.** While the v0.8 pass was written, a code agent was making the first 0.8.1
fixes. The build of 18:03 (`drics 0.8.1`) had these five, and this Reference describes them, saying
in each paragraph what 0.8.0 did: the guard against a hole reached at
run time is R018 instead of R006 ([expr.hole.guard]); contract text is quoted with its whitespace
collapsed ([fn.contract.text]); the formatter keeps a trailing comment on a line made from its own
line ([tool.fmt.keep]); `--prove` handles a function with effects and a call of one
([fn.contract.prove.fragment], [fn.contract.prove.effects]); and its
counterexamples are shrunk ([fn.contract.prove.shrink]). Errata E44 to E48 were new then, and are
fixed in the final 0.8.1 ([What changed in 0.8.1](#what-changed-in-081)).

## What changed in v0.6

Prototype 0.6 implements RFC 0007 sections 3 and 4 (machine-applicable fixes and effect sandboxes), and
fixes errata E36 and E37.

- New chapter: [tooling.md](tooling.md), the `drics` command: `check`, `run`, `test`,
  `capabilities`, `fix` and `effects`, their options, output formats and exit statuses
  ([tool.commands] to [tool.exit]).
- New in effects.md: section 6.8, sandboxed runs, the second layer behind the checker's effect rules:
  the two layers, what a run needs, E440, E442, R015, path resolution (`..` and symbolic links), the
  `Env` and `Net` grants, and what the sandbox guarantees and does not ([effects.sandbox] to
  [effects.sandbox.limits]). It is not an operating-system sandbox, and no built-in uses `Net` yet.
- New in diagnostics.md: the `edit` field of `--json` and every `fix_id` ([diag.edit],
  [diag.edit.ids]); the codes W007, E440, E442, E444 and R015 in the table.
- New in statements.md: compound assignment ([stmt.assign.compound]) and W007 for a thrown-away result
  ([stmt.dropped-result]).
- Revised in place: [expr.match.arm-stmt] (a compound assignment, `expect`, `for` and `while` can be a
  `match` arm body), [stmt.result-reserved] (the new E022 message, its edit, and its position),
  [types.after-errors] and [diag.phases] (one error no longer hides others in the same function),
  [types.bound.decl] (bounds on record and enum type parameters are enforced, E105; errata E36),
  [effects.var.call], [effects.unknown-call] and [effects.runtime.check] (effects through every
  container are checked statically; errata E37), [effects.labels] (`eprint`), [diag.form],
  [diag.json], [diag.exit], [diag.unused-codes] and [effects.pending]. The E015 message gains a fix for
  `.set()`, `.add()` and the like (diagnostics.md 9.2).
- No paragraph was retired.

## What changed in v0.5

- New in types.md: [types.static] and the inference rules ([types.written] to [types.fallback]),
  [types.fn.call], [types.methods], [types.record.field], generics ([types.generic.params] to
  [types.generic.effects]), bounds and the derived order ([types.bounds] to [types.bound.decl]), and
  [types.match.param].
- New elsewhere: [effects.fn-value.join] and [diag.w003].
- Revised in place: [types.checked-points], [types.builtin], [types.float], [types.list], [types.map],
  [types.map.keys], [types.fn], [types.args], [types.unknown], [types.no-generics], [types.record],
  [types.record.no-args], [types.record.nominal], [diag.phases], [diag.unused-codes],
  [effects.var.call], [effects.fn-value.known], [effects.fn-value.call], [effects.unknown-call],
  [effects.fn-type.fit], [effects.runtime], [effects.runtime.check], [effects.pending],
  [expr.type-error], [expr.call.value], [expr.compare.fn], [expr.compare.order],
  [fn.decl.no-generics], [builtins.fn.minmax], [builtins.fn.map], [builtins.method.sort], [enum.eq].
- Retired: [types.dynamic].

## What changed from v0.1

- New: enums ([enums.md](enums.md)); function types, function literals, closures and named functions
  as values ([types.fn], [expr.lambda], [fn.value], [expr.apply]); effect variables and the run-time
  effect check ([effects.var], [effects.runtime]); `Map<K, V>` ([types.map]); string indexing
  ([expr.index.str]); `break` and `continue` ([stmt.break]); statements as `match` arms
  ([expr.match.arm-stmt]); discarded expressions and W004 ([stmt.discard], [stmt.unused]); the line
  rule ([lex.newline]); `result` reserved ([stmt.result-reserved]); 26 new methods and the functions
  `Map` and `from_code`.
- Revised in place: [lex.whitespace], [lex.whitespace.continuation], [lex.ident.case], [lex.keyword],
  [lex.keyword.not-reserved], [lex.keyword.predeclared], [types.checked-points], [types.builtin],
  [types.no-generics], [expr.eval-order], [expr.var], [expr.call], [expr.method], [expr.match],
  [expr.match.pattern], [expr.match.exhaustive], [expr.block], [expr.block.semicolon],
  [expr.method.mutating], [expr.try.context], [stmt.assign.order], [stmt.assign.type], [stmt.return],
  [stmt.return.contract], [stmt.while], [fn.return.none], [fn.ensures.result], [fn.contract.pure],
  [fn.call.order], [effects.runtime], [effects.pending], [builtins.show], [builtins.method],
  [builtins.method.to_int], and smaller wording changes elsewhere.
- No paragraph was retired.

## Errata

Disagreements between the code and README.md or docs/PLAN.md, and behavior that is likely a bug. Each
is documented as the code behaves; Hardik decides which ones to fix. Numbered for reference; numbers
are never reused.

Status as of prototype 0.9.3, checked against `target/release/drics` 0.9.3 (December 23, 2026): E50
to E56 are new and open; in 0.9.4, E51 to E54 and E56 are fixed, and E50 and E55 are fixed in the README (0.9.4). For the items up to E49, the status is that of 0.8.1 (the build of December 22,
2026, 18:14), where every item marked fixed was reproduced with the program in its text and gave the
stated diagnostic: E36 and E37 are fixed in 0.6, E39 is fixed, E40 to E43 are fixed in 0.7, E8, E38
and E44 to E48 are fixed in 0.8.1, E18 is resolved in README, and E49 (found in 0.8.1) is fixed in
README. The differences between RFC 0009 and the code are listed after the errata.

**Fixed since v0.1** (each is shown by the test named)

- **E1. `return` inside a contract escaped to the caller.** Fixed: now E020 ([stmt.return.contract]);
  test `return_rules`.
- **E2. Newlines were not significant.** Fixed: a line starting with `-`, `(` or `[` begins a new
  statement ([lex.newline]); test `a_line_starting_with_minus_paren_or_bracket_is_a_new_statement`. A
  line starting with `.`, `?` or another binary operator still continues the previous line, by design
  ([lex.whitespace.continuation]).
- **E3. A trailing `;` did not discard a value.** Fixed ([expr.block.semicolon]); test
  `trailing_semicolon_discards_the_value`.
- **E6. A parameter named `result` was shadowed in `ensures`.** Fixed: `result` cannot be declared
  (E022, [stmt.result-reserved]); test `result_is_a_reserved_name`.
- **E9. `to_int` rejected some Floats that fit.** Fixed: the bound is 2^63
  ([builtins.method.to_int]); test `small_runtime_fixes`.
- **E10. An empty record printed with two spaces.** Fixed: `E {}` ([builtins.show]); test
  `small_runtime_fixes`.
- **E12. README said any expression can be interpolated.** Resolved in README, which now says the
  expression cannot contain a string literal.
- **E13. README's diagnostics table was incomplete.** Resolved: README 0.2 lists every code
  (diagnostics.md 9.4).

- **E4. A function without a return type discards its value.** Fixed: `return 5` there is E021 (test
  `return_rules`), and `fn f() { 5 }` is W004 (test
  `a_value_at_the_end_of_a_function_without_return_type_warns`). [fn.return.none] is not yet revised.
- **E7. Assignment's type check is shallow.** Fixed by 0.5 (static types): `m["a"] = "x"`,
  `m.insert("b", true)` and `xs.push("a")` on a `Map<Str, Int>` and a `List<Int>` are E101, as is
  `p.x = "s"` on an Int field (checked with the 0.5 binary; no test names these cases yet). The
  interpreter's run-time check is still shallow, but a checked program no longer reaches it.
  [stmt.assign.declared] is not yet revised.

- **E8. Fixed in 0.8.1:** a mutating method evaluates its receiver's indices, once, before its
  arguments, so `xs[i()].push(a())` prints `index` then `argument` (test
  `a_mutating_method_evaluates_the_receivers_indexes_first_and_once`); [expr.method.mutating] and
  [expr.eval-order] are revised. A method's receiver was already evaluated before its arguments (test
  `evaluation_is_left_to_right`), and assignment indices left to right (untested). Originally:
  **evaluation order is not left to right everywhere**; `xs[i()].push(a())` called `a()` first.

**Partly fixed**
- **E11. "`match` must cover every case."** Partly fixed by 0.5: a pattern of the wrong type, such as
  `true` in a match on an Int or a variant of another enum, is now E101 (test
  `type_errors_are_found_before_running`). Exhaustiveness itself still looks only at patterns, so R007
  stays possible where the checker cannot see every case. See [expr.match.exhaustive.family],
  [enum.exhaustive].

**Open from v0.1**

- **E5. Fixed in v0.3.** `"${1"` now reports L002 (unterminated `${`). See [lex.str.interp.unterminated]
  and the test `interpolation_uses_dollar_braces_and_plain_braces_are_text`.
- **E14. "R006: a value of the wrong type, or a wrong argument to a built-in."** R006 also covers
  unknown names at run time, non-Bool conditions and contracts, calling a non-function, comparing
  functions and wrong map keys. See diagnostics.md 9.3.
- **E15. Several codes have more than one meaning** (E002, E005, E006, E011, E012, E013, E023, L002,
  R003, R006, R010, R011), while docs/PRODUCTION.md section 2.2 says codes are never reused. P007 no
  longer has two meanings. See diagnostics.md 9.3.
- **E16. "Types are checked when a function is called and when it returns."** Resolved by 0.5: every
  type is checked before running ([types.static]), and README says so; the run-time checks of
  [types.checked-points] remain only as a second line of defense.
- **E17. "Int (64-bit, overflow-checked)."** The minimum Int cannot be written as a literal. See
  [lex.int.range].
- **E18. Resolved in README**, which now says "What a test prints is kept, not shown". Originally:
  **`print` output is hidden under `test`**, which README did not mention. See [test.output].
- **E19.** PLAN 4.1 says `Str` has `byte_len()` and `char_count()` and "no ambiguous `len`"; v0.2 has
  `len()` and `chars()`, counting Unicode scalar values.
- **E20.** PLAN 4.2 lists the effects `Random`, `Db` and `Unsafe`; v0.2 has `Io`, `File`, `Clock`,
  `Env` and `Net`, and `Net` has no built-ins.
- **E21.** PLAN 4.3 says contracts are checked according to the build profile; v0.2 checks every
  contract on every call and does not ensure contracts terminate or cannot fail.
- **E22.** Float division by zero is R004, but Float overflow silently gives infinity. An undecided
  design question.

**New in v0.2: likely bugs** (all fixed by 0.5 or earlier)

- **E23. Fixed by 0.5.** Function types are not `Eq`, so `[double] == [double]` and
  `expect double == double` are E105 before running, and R006 at run time if unchecked (test
  `functions_cannot_be_compared_anywhere`). Originally: **function values compared by identity inside values and in `expect`.** `print([double] ==
  [double])` prints `false`, while `let f = double` then `[f] == [f]` is `true`; and
  `expect double == double` fails with R008 instead of the R006 that `double == double` gives
  elsewhere. See [expr.compare.fn].
- **E24. Fixed** (test `reserved_name_in_a_pattern_points_at_the_arm`). Originally: **E022 for a pattern binding was reported at line 1, column 1.** `fn f(o: Option<Int>) -> Int {
  match o { Some(result) => 1, None => 0 } }` reports E022 at 1:1, not at the pattern. See
  [stmt.result-reserved].
- **E25. Fixed in 0.3:** E027 (test `variant_names_must_be_uppercase`). Originally: **a lowercase variant name was accepted but could not be matched.** With `enum A { x, Y }`,
  `match Y { x => 1, Y => 2 }` gives 1: `x` is a binding that matches anything. See
  [enum.variant.case].
- **E26. Fixed:** both forms are E023 (test `effect_variables_outside_parameters_are_rejected`). Originally: **an effect variable in a body's function type was not rejected.** `let g: Fn() -> Int uses q =
  fn() -> Int { 1 }` then `g()` gives E003 with the fix "add `uses q`", which would then be E023; and
  `fn mk() -> Fn() -> Int uses q { ... }` passes with no E023. E023 is checked only in `uses` lists of
  functions, record fields and enum payloads. See [effects.var.where].
- **E27. Fixed for `List`** (test `effect_variables_see_functions_inside_lists`): the example checks with
  no warning and prints 1, and a pure caller is E003. The same mistake through other containers was E37,
fixed in 0.6.
  Originally: **an effect variable reached through a container was lost at run time.**
  `fn run_all(fs: List<Fn() -> Unit uses e>) uses e { for f in fs { f() } }` passes the checker
  (W003 inside it), and a caller `fn main() uses Io { run_all([fn() uses Io { print(1) }]) }` gets
  W001 ("nothing needs Io") and then R012 at run time, because the run-time rule only looks at
  arguments passed directly for a `Fn` parameter. See [effects.runtime].
- **E28. Fixed by 0.5:** `x = "a"` is E101, and R006 if unchecked (test `unit_places_and_missing_keys`). Originally: **a place that held Unit accepted any value.** `let mut x = print(1)` then `x = "a"` runs; the
  kind check treats Unit as the placeholder for a new map key. See [stmt.assign.type].
- **E29. Fixed:** R013 (test `unit_places_and_missing_keys`). Originally: **a missing map key in a longer target reported "Unit".** `let mut m = Map()` then
  `m["k"].push(1)` is R006 "Unit has no method `.push()`", and `m["b"].x = 1` is R011 "Unit has no
  field `x`", instead of R013. See [stmt.assign.map].
- **E30. Fixed by 0.5:** `f(1, 2)` is E002 and `x(2)` is E103 (tests
  `calling_a_local_function_checks_the_argument_count`, `e103_calling_something_that_is_not_a_function`);
  [expr.call.value] is revised. Originally: **calling a local variable had no static arity or kind check.** `let f = fn(x) { x }` then
  `f(1, 2)` passes the checker and is R006 at run time; `let x = 1` then `x(2)` only warns W003. README
  says E002 covers wrong argument counts. See [expr.call.value].
- **E31. Fixed by 0.5:** E025 for return values, with or without `return`, and for arguments to
  function values (tests `returned_functions_must_fit_the_return_type`,
  `function_value_arguments_must_fit_their_written_type`); [effects.fn-type.fit] is revised.
  Originally: **E025 was not checked for return values or for arguments to function values.**
  `fn mk() -> Fn() -> Int { fn() -> Int uses Io { print(1); 1 } }` passes the checker and fails at
  run time with R006 "`mk` should return Fn() -> Int, but returned Fn (<fn>)", whose message does not
  name the effect. See [effects.fn-type.fit].
- **E32. Fixed:** E028 for a written key type, E105 for an inferred one (tests
  `map_keys_must_be_int_str_or_bool`, `empty_list_and_map_element_types_are_inferred`). Originally: **map key types were not checked statically.** `Map<Float, Int>` passes the checker, though no
  key can ever be inserted. See [types.map.keys].
- **E33. Fixed:** E013 "`main` cannot be used as a value" (test `main_is_not_a_value`). Originally: **`main` could be called through a function value.** `fn main() uses Io { let g = main; g() }`
  passes the checker (E013 is only for `main(...)`) and recurses until R009. See
  [fn.main.call].

**New in v0.2: code vs README**

- **E34. Resolved in README**, which now also says a line starting with an operator continues the
  previous one. Originally: **"Statements end at the end of a line unless the line is clearly unfinished: it ends with an
  operator or a comma."** The code decides by the first token of the next line, not the end of the
  current one: `let m = 1` followed by a line `+ 2` is `1 + 2`. See [lex.whitespace.continuation].
- **E35. Resolved in README**, which now says bytes and negative counts. Originally: **"R010: A `range` or `repeat` larger than 10 million items."** For `repeat` the limit counts
  bytes, not items, and a negative count is also R010. See [builtins.method.repeat].

**New in v0.5: likely bugs**

- **E36. Fixed in 0.6:** each use of a bounded record or enum type checks its type arguments, and
  `Box<List<Int>>`, `Box<Option<Int>>` and `fn h<T>(b: Box<T>, ...)` are E105 (test
  `bounds_on_record_and_enum_type_parameters_are_enforced`); [types.bound.decl] is revised. In `h`, the
  bound still does not give `b.x` an order: `h` needs `<T: Ord>` itself. Originally: **Bounds on a
  record's or enum's type parameters are ignored.** `type Box<T: Ord> { x: T }`
  is accepted, but `fn f(b: Box<List<Int>>)` and `fn g() -> Box<Option<Int>>` check with no error,
  though neither type argument is `Ord`; and in `fn h<T>(b: Box<T>, c: Box<T>) -> Bool { b.x < c.x }`
  the bound gives `b.x` nothing (E105 "add the bound: `<T: Ord>`"). RFC 0001 does not say whether type
  declarations may have bounds. Either reject them (a new code or E005) or enforce them at each use.
  See [types.bound.decl].
- **E37. Fixed in 0.6:** the effects of function values inside any argument, through `List`, `Map`,
  `Option`, `Result`, tuples and nestings of them, are checked statically, so both examples below are
  E003 at the pure caller, and with `uses Io` declared they check clean and run, with no W001 (test
  `effect_variables_see_functions_inside_every_container`); [effects.var.call] is revised. Originally:
  **An effect variable reached through `Option`, a tuple, `Result` or a `Map` is not checked.**
  With `fn run_opt(o: Option<Fn() -> Unit uses e>) uses e { if let Some(f) = o { f() } }`, a pure
  `fn quiet() { run_opt(Some(fn() uses Io { print(1) })) }` gets only W003, plus a misleading W001 on
  a `main` that calls `quiet` with `uses Io`, and then R012 at run time. The same holds for a tuple and a
  `Result` argument. Worse, with `fn run_map(m: Map<Str, Fn() -> Unit uses e>) uses e`, a pure caller
  that passes a `Map<Str, Fn() uses Io>` variable gets **no diagnostic at all** from `drics check`, and
  R012 at run time. This breaks the promise of [effects.var.call] and RFC 0001 ("every function value
  has known effects"), and it is security-relevant: a pure signature can hide `Io`. The List case (E27)
  works, so the fix is probably to generalize it to every type that can hold a function. See
  [effects.var.call].
- **E38. Fixed in 0.8.1:** the example gives one W003, "cannot tell which effects this function
  value has, so they are checked only when the program runs" (test
  `an_unknown_function_value_gets_one_w003`); [effects.unknown-call] is revised. Originally: **W003
  is reported twice for one call.** `let run = fn(h) { h.first().unwrap_or(log)(1) }` gave two W003
  warnings at the same call, "this function value" and "the value passed as a function value". 0.6
  removes a diagnostic repeated with the same message, but these two messages differ, so both stayed.
  See [effects.unknown-call].

**New in v0.6: likely bugs**

- **E39 (fixed December 22, 2026, after 0.6). Security: a narrow `File` grant could be escaped through a symbolic link followed by `..`.**
  Paths are resolved by removing `..` as text first and resolving links second
  ([effects.sandbox.path]). With `data/deep` a link to `/etc/ssl`, `drics run --allow Io,File:./data`
  on `print(read_file("data/deep/../passwd").is_ok())` passes the static check (no E442) and prints
  `true`: the check sees `data/passwd`, and the operating system opens `/etc/passwd`. README says
  grants apply "after resolving `..` and symbolic links", which suggests the operating system's order.
  The fix is probably to resolve links component by component before applying each `..`, or to resolve
  the whole path with the operating system and reject a path that does not exist yet only above its
  existing part. See [effects.sandbox.path.dotdot-link].
- **E40. Fixed in 0.7:** E444, and the new E445, print `"edit":null` (test
  `cli_diagnostics_have_an_edit_key_and_fix_and_effects_refuse_json`); [tool.allow.errors.json] is
  revised. Originally: **E444 in `--json` has no `edit` key.** `drics run FILE --allow Fiel --json`
  printed an object that ended at `"notes":[]`.
- **E41. Fixed in 0.7:** `drics fix FILE --json`, `drics effects --json` and `drics fmt --json` are
  usage errors, "`drics fix` does not take --json" (same test); [tool.usage-errors] is revised.
  Originally: **`--json` is accepted and ignored by commands that do not take it.**
- **E42. Resolved in README:** the "Static types" section no longer says that one error hides the type
  errors of its function. Originally: **README still says one error hides the type errors of its
  function**, while since 0.6 only a type error about the same code is left out ([types.after-errors]).
- **E43. Fixed in 0.7:** `xs[i()] += 1` calls `i()` once, and the old and new values use the same
  index (test `a_compound_assignment_evaluates_its_index_once`); [stmt.assign.compound] is revised.
  Originally: **a compound assignment evaluated its target twice**, since `x += v` was rewritten to
  `x = x + v`.

**New in v0.8: likely bugs and code vs README** (all five fixed in 0.8.1, build of 18:14; each was
still present in the build of 18:03)

- **E44. Fixed in 0.8.1:** a function with only `requires` is looked at for E512, and
  `--prove=safety` looks at every function's divisions, so both examples below give E513 and E512
  (test `errata_e44_e45_and_the_real_reason_for_an_unknown`); [fn.contract.prove.obligations] is
  revised. Originally: **`--prove` looked for E512 and E513 only in functions that had other
  obligations.** `fn ratio(a: Int, b: Int) -> Int { a % b }` under `--prove=safety` gave no E513,
  and `fn never(n: Int) -> Int requires n > 0 requires n < 0 { n }` gave no E512.
- **E45. Fixed in 0.8.1:** `ensures true` is proved without asking the solver (same test);
  [fn.contract.prove.results] is revised. Originally: **a clause that is trivially true was
  "unknown", with a false reason**, "the solver suggested `ratio2(0, -1)`, but running it did not
  break this clause (it returned 0 and broke nothing)": the goal `true` was never negated in the
  query. 0.8.1 also gives the real reason when a replay stops with another error first ("stopped
  with R003 first").
- **E46. Fixed in 0.8.1:** after `let _ = n`, a hole of type Int gets "fill it with `n`" (test
  `a_hole_never_suggests_underscore`); [expr.hole.scope] is revised. Originally: **a hole could
  suggest `_`**, which written as a value is itself a hole ([expr.hole]).
- **E47. Fixed in 0.8.1:** `fn sum(a: Int,  // first` with `b: Int) -> Int {` on the next line is
  formatted one parameter per line, keeping the comment (test `comments_inside_a_parameter_list_are_kept`
  in tests/fmt.rs); [tool.fmt.keep] is revised. Originally: **`drics fmt` refused some files with a
  trailing comment**, with "not formatted: the formatted text does not parse (P001: expected `{`,
  found `a`) (a bug in `drics fmt`)" and exit status 2.
- **E48. Fixed in 0.8.1:** `drics check FILE --prove --only nosuch` prints "error: --only nosuch: no
  function of that name" and the usage text, and exits with 2 (test
  `w512_points_at_the_first_clause_and_only_names_a_function`); [tool.prove.options] is revised.
  Originally: **`--prove --only NAME` did not say when `NAME` was not a function**; it proved nothing
  and exited with 0.

**New in 0.8.1: code vs README**

- **E49 (fixed: README now has `for (a, b)` and the P010 row). README does not describe `for (a, b) in xs` or P010.** The parser accepts a tuple of names
  and `_` as a `for` loop variable ([stmt.for.tuple]), and reports P010 for any other pattern, but
  README's loops, its tuples section and its diagnostics table mention neither, so a reader of README
  alone would write `for pair in pairs { let (a, b) = pair ... }`. docs/guide/drics-for-models.md
  describes it. Code vs README; README should gain the form and the P010 row.

**New in 0.9.x: code vs README** (Hardik decides which side to change; nothing in `src/` or README was
changed by this revision)

- **E50. README says `drics test` lists every test by default.** README, "Tests": "`drics test
  --compact` prints only the tests that fail ... `--verbose` (the default for now) and `--json` list
  every test". Since 0.9.1 the code's default is compact (`src/main.rs`: "the default since 0.9.1"; the
  usage text says "the default prints only failures and the totals"), so `drics test examples/shop.drc`
  prints only `5 passed, 0 failed`. See [tool.test]. README should say compact is the default.
- **E51. Fixed in 0.9.4:** the usage text's first line takes the version from `CARGO_PKG_VERSION`,
  so it says what `drics version` says; test `the_usage_text_names_the_version_of_drics_version`.
  Originally: **The usage text said "Drics 0.9.2 (prototype)".** `drics` with a bad option prints a usage
  text whose first line is "Drics 0.9.2 (prototype)" (`USAGE` in `src/main.rs`), while `drics version`
  and the trace's `"drics"` say 0.9.3 (`Cargo.toml`). The usage text should say 0.9.3, or take the
  version from `CARGO_PKG_VERSION`.
- **E52. Fixed in 0.9.4:** a test that declares an effect the package's `effects` does not have is
  the new E617, and E610's fix in a test gives the `add-uses` edit only for an effect the package
  allows; otherwise the fix says to add the effect to `[package] effects` in drics.toml, with no edit.
  Test `a_tests_uses_must_stay_within_the_packages_effects`. Originally: **A test's `uses` was not
  limited by the package's `effects`.** README, "Effect budgets": "A test
  that declares an effect ... may use it whatever its module's budget, within the package's
  `effects`." The code never compares a test's `uses` with the package's `effects`: with
  `effects = ["Io"]` in `drics.toml`, `test "t" uses File { expect read_file("nope").is_err() }` checks
  clean and runs, and E610's test fix suggests adding an effect that the package's `effects` does not
  have. See [mod.budget.tests]. Either README or the check should change.
- **E53. Fixed in 0.9.4:** an E003 edit belongs to the nearest function or test declared above it,
  so an edit to a test is not `likely`, and `drics fix` adds `uses File` to the test. Messages and
  `drics capabilities` name a test of another module `test lib: t`, as `drics test` does. Tests
  `an_e003_in_a_test_after_a_pub_fn_is_the_tests_own_and_not_likely` and
  `messages_name_a_test_of_another_module_by_its_module_path_without_quotes`. Originally: **Likely
  bug: an E003 in a test was marked `likely`.** The check that an E003 edit changes a
  `pub` signature of another module looks at the nearest function declared above the edit. So in a
  module other than the entry, with a budget that allows `File`, `pub fn f() -> Int { 1 }` followed by
  `test "t" { expect read_file("x").is_err() }` gives an E003 with the note "the edit changes a `pub`
  signature of module `lib`, so `drics fix` makes it only with `--likely`" and
  `"applicability":"likely"`, and `drics fix` without `--likely` says "nothing to fix", although the edit
  only adds `uses File` to the test. The message also names the test `test "lib: t"`. See
  [mod.effects.fix].
- **E54. Fixed in 0.9.4 in README:** the E616 row now says it is for a program of modules, and that a
  single file with no `import` and no drics.toml gives E001 and E015; test
  `e616_is_for_a_program_of_modules_and_a_lone_file_gets_e001`. Originally: **README's E616 row held
  only in a program of modules.** README: "`m.x` where `m` is not
  imported (`drics fix` adds the `import` when the module exists)". In a file with no `import` and no
  `drics.toml`, which is loaded as before modules ([mod.single]), `util.twice(2)` is E001 and E015,
  even when `util.drc` is beside it. Minor.
- **E55. README's table of built-in functions gives `min` and `max` too few types.** It says "two
  values of one `Ord` type: Int, Float, Str or Bool", but they take any `Ord` type, BigInt, lists,
  tuples and records included ([builtins.fn.minmax]), as README's own Generics table says.
- **E56. Fixed in 0.9.4:** W600 is still reported, since a suggestion is not a use, but it has no
  edit while a hole's suggestion in the same file needs the import, and its fix says so; test
  `w600_keeps_an_import_that_a_holes_suggestion_needs`. Originally: **A hole's suggestion could
  depend on an import that W600 deleted.** When the only use an
  import would have is in the fix of a typed hole (`?x` that suggests `st.permille(n)`), the import is
  W600 "not used", and its edit would delete the import the hole's fix needs. Harmless today, since a
  program with a hole does not run; noted for the order of fixes.

**RFC 0009 vs the code.** The RFC was approved with "every other question takes the RFC's proposed
option", and [modules.md](modules.md) documents the code. Where the two differ:

1. E606 is narrower (0.9.1): a parameter or local named like an import is an error only where it is
   used with `.`, and the fix is the edit `rename-import`, where the RFC made every such name E606 with a
   manual fix ([mod.shadow]).
2. Tests are exempt from budgets only for the effects they declare (0.9.1), where the RFC exempted every
   test ([mod.budget.tests]).
3. E616 is not in the RFC: a name used as a module that is not imported (edit `add-import`), or a
   module that names itself (edit `own-module-name`) ([mod.qualified.unimported]).
4. Errors are not local to a module: an error in loading (any module's parse error, E600, E603, E604,
   E608, E609, E612, E613, E614) stops before resolving, and an error in resolving stops before the
   checker, so it hides every type and effect error ([mod.check]). The RFC said an error in an imported
   module would not hide the importer's errors.
5. E600, E601, E602, E605 and E607 give advice, with no edit, where the RFC gave them `likely` edits;
   the only `likely` edit is E003's `add-uses` on another module's `pub` signature.
6. Test names are `test pricing: tax rounds half up`, without quotes, by module path; call paths name
   another module's function by its full module path, even after `as` ([mod.test], [mod.show]).
7. One file with a `drics.toml` is a program of modules: its trace events have `"module"`, edits have
   `"file"`, and `capabilities` prints a module row ([mod.single]).
8. E613 has a second message for a reserved name with no local module; there are no dependencies.
9. `drics capabilities` lists the modules in dependency order, the entry last, after the usual
   `main:` and test lines ([mod.capabilities]); the E610 fix is worded differently from the RFC's
   example; and `drics context` (RFC 0009 sections 7.1 and 8.8) is not implemented.

## Decisions made while writing

- Likely bugs are specified as the code behaves, so the Reference matches the prototype; a fix
  changes the paragraph and its test together. In v0.2, all of E1 to E10 except E5 were fixed or partly
  fixed in this way, and their paragraphs were revised in place.
- Enums got their own chapter (11, prefix `enum`) rather than being split across types, expressions
  and statements; the exhaustiveness rule list in [expr.match.exhaustive] points to it.
- Runtime checks that a clean `check` makes unreachable (for example R006 "unknown variable" at run
  time) are mentioned in diagnostics.md but not given their own paragraphs.
- Coverage in conformance.md is counted only when a test asserts an outcome, so it is conservative.
- The "test" and "run" command behavior is specified (tests.md, diagnostics.md 9.1) because exit status
  and output channels are observable; the command name is `drics`.
- In v0.6 the commands got their own chapter, [tooling.md](tooling.md), with the prefix `tool`, as RFC
  0007's checklist asks. The sandbox's rules are in effects.md (6.8), not in tooling.md, because they
  are rules about effects; tooling.md has only the command line. Sandbox behavior that is weaker than
  README suggested (E39, now fixed) is specified as the code now behaves.
- In v0.8, as in v0.6, rules went to the chapter of what they are about and command lines to
  tooling.md: the journal's rules to effects.md (6.9), because its completeness is a property of
  effects; what `--props` and `--prove` check to functions.md (5.9), as a section rather than a new
  chapter, because they check the contracts that chapter defines; holes to expressions.md (3.15), and
  their token to lexical.md. The JSON objects (`hole`, `counterexample`, `prove`) are specified with
  the commands that print them, in tooling.md.
- Where the build checked already had a 0.8.1 fix, the Reference describes the fix and says so in the
  paragraph; where it did not, the paragraph describes 0.8.0 and is listed in
  [What changed in v0.7 and v0.8](#what-changed-in-v07-and-v08).
- In 0.9.3, modules got their own chapter (13, prefix `mod`), with the IDs RFC 0009 proposed and new
  ones where the code does more; the commands' behavior across modules is in that chapter
  (13.8), and tooling.md points to it. BigInt and `Heap` are in types.md and builtins.md, like the
  other built-in types; the new methods are in a section of their own (7.6). The engines are in
  tooling.md (12.13), because the choice of engine changes no rule of the language.
- The formal rules for the 0.9.1 types (BigInt, `Heap`, and `Ord` on lists) were added to
  docs/CORE_CALCULUS.md only as a clearly marked proposed amendment, since that document is trusted
  base: Hardik approved the features, not yet the formal text.
