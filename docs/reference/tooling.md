# 12. Tooling

*The Drics Reference, v0.8. Ground truth: `src/main.rs` (the commands, their options and exit
statuses), `src/sandbox.rs` (`--allow` and `drics capabilities`), `src/fix.rs` (`drics fix`),
`src/journal.rs` and `src/json.rs` (`--record`, `drics replay`, `--fakes` and the trace format),
`src/props.rs` (`--props`), `src/prove.rs` and `src/prove/` (`--prove`), `src/fmt.rs` (`drics fmt`)
and `src/diag.rs` (`render_human`, `render_json_with`, `edit_json`); tests in `tests/tooling.rs`,
`tests/journal.rs`, `tests/props.rs`, `tests/prove.rs` and `tests/fmt.rs`. RFC 0007 sections 3 and 4,
RFC 0006 ("the effect journal") and RFC 0008 parts A and C give the design. The rules behind the
commands are elsewhere: the sandbox in [effects.md 6.8](effects.md#68-sandboxed-runs), the journal
in [effects.md 6.9](effects.md#69-the-effect-journal), what `--props` and `--prove` check in
[functions.md 5.9](functions.md#59-checking-contracts-before-running), holes in
[expressions.md 3.15](expressions.md#315-typed-holes), and the diagnostics in
[diagnostics.md](diagnostics.md). Checked against `target/release/drics` (the build of December 22, 2026, 18:14, which says 0.8.1
and has every 0.8.1 change, `--props=extreme` included). **Revised for 0.9.3**, checked against
`target/release/drics` 0.9.3 (`drics version` prints `drics 0.9.3`): every command takes the entry file
of a program of modules (0.9.0, [modules.md](modules.md), which specifies what the commands do across
modules); `drics fix --likely` (0.9.0); `drics test` compact by default, with `--verbose` and
`--compact` (0.9.1); the trace event's `"module"` and the BigInt and Heap value forms (0.9.0, 0.9.1);
and the engines, `DRICS_ENGINE` and `DRICS_VM_REPORT` (0.9.3, new section 12.13). Ground truth for
modules also `src/modules.rs` and `src/manifest.rs`, and for the engines `src/interp/vm.rs` and
`src/interp/lower.rs`.*

This chapter specifies the `drics` command: what each subcommand reads and prints, which options it
takes, and how it exits. Exit statuses and output formats are observable, so tools and AI agents can
rely on them.

## 12.1 Commands

[tool.commands]
The command line is `drics COMMAND [FILE] [OPTIONS]`, with options before or after the other
arguments. Since 0.9.0, `FILE` is the entry file of a program: `check`, `run`, `test`, `replay`,
`capabilities`, `fix` and `check --prove` load it and every module it imports ([mod.file]) and work on
the whole program; `fmt` works on each file it is given. The commands are:

| Command | Does | Options |
|---|---|---|
| `drics check FILE` | parses and checks the file; runs nothing | `--json`; with `--prove`, also `--prove=MODES`, `--timeout-ms`, `--only` ([tool.prove]) |
| `drics run FILE [ARGS...] [-- ARGS...]` | checks, then runs `main`; since 0.9.10 the ARGS are the program's `args()` | `--allow`, `--record`, `--json`; since 0.9.14 `--seed`, `--clock` |
| `drics test FILE` | checks, then runs every `test` block | `--allow`, `--fakes`, `--props` or `--props=extreme`, `--seed`, `--cases`, `--only`, `--json`, `--verbose` or `--compact` (0.9.1); since 0.9.14 `--clock` |
| `drics replay FILE TRACE` | checks, then runs `main` with every effect answered from the trace | `--check`, `--diff`, `--allow`, `--json`; since 0.9.14 `--seed` |
| `drics capabilities FILE` | checks, then prints the effects `main` and each test need, and, for a program of several modules, each module's budget and effects | `--json` |
| `drics fix FILE` | applies the checker's machine-applicable edits, then checks again | `--code`, `--dry-run`, `--check`, `--likely` (0.9.0) |
| `drics fmt PATH...` | formats files, or every `.drc` file under a directory, in place | `--check`, `--diff` |
| `drics effects` | lists the effect labels (six since 0.9.14) and what each means | |
| `drics version`, `drics --version` | prints `drics 0.9.3` | |

[tool.options]
`--allow`, `--code`, `--record`, `--fakes`, `--seed`, `--clock` (0.9.14), `--cases` and `--only` take a value as the next
argument; `--allow` and `--code` also accept `--allow=VALUE` and `--code=VALUE`. `--allow` may be
given several times, and the values add up ([tool.allow]); for the others, the last one counts.
`--json`, `--dry-run`, `--check`, `--diff`, `--props`, since 0.8.1 `--props=extreme`, since 0.9.0
`--likely` and since 0.9.1 `--verbose` and `--compact` are flags (`--props=` with any other value is
"unknown option"). `--cases` and `--only` belong to `--props`: without it they are a usage error
("--cases and --only go with --props"; before 0.9.14 the message also named `--seed`). Since 0.9.14
`--seed` also seeds `Random` ([tool.seed]); on `drics test` without `--props` it needs a test that
uses `Random`, or it is a usage error ("--seed goes with --props, or with tests that use `Random`; no
test of FILE does").

[tool.usage-errors]
These are usage errors: an unknown option such as `--frob`; an option with no value; an option that
the command does not take, such as `drics check FILE --allow Io` ("`drics check` does not take
--allow"); `--json` with `fix`, `effects` or `fmt` ("`drics fix` does not take --json"); `--cases` or
`--only` without `--props`, and `--seed` as [tool.options] says; a `--seed` or `--cases` that is not
a whole number ("--seed needs a whole number, not `X`"), a `--clock` that is not an RFC 3339 instant
("--clock needs an RFC 3339 instant: WHY"), or
`--cases 0`; since 0.9.1, `--verbose` together with `--compact` ("--verbose and --compact cannot go
together"); an unknown command or a wrong number of arguments; and a file that cannot be read. A
usage error prints `error: ...` and, except for an unreadable file, the usage text, to standard
error, and exits with status 2. Since v0.7, `--json` is refused by the commands that print no
diagnostics of their own (errata E41, fixed). `drics check --prove` reads its own options, with its
own usage errors ([tool.prove.options]).

[tool.channels]
A program's own output (`print`) goes to standard output. Diagnostics, from checking or from running,
go to standard error, as text or, with `--json`, as JSON ([diag.json]). The exceptions are
`drics check --json` and `drics check --prove --json`, which print their JSON to standard output, and
the progress lines of `drics test` (`test NAME ... ok`, `props NAME ... ok`), the obligation lines of
`drics check --prove` and the diffs of `--diff` and `--dry-run`, which go to standard output.

## 12.2 `drics check`

[tool.check]
`drics check FILE` reports every diagnostic of the file ([diag.phases]) and runs nothing. Without
`--json`, each diagnostic is printed in the human form ([diag.human]), followed, when there is no
error, by `FILE: ok` or `FILE: ok (N warning(s))` on standard error. It exits with 0 when there is no
error (warnings alone do not fail) and 1 otherwise. A typed hole is an error (E031,
[expr.hole]), so a file with a hole fails `check`.

[tool.check.json]
`drics check FILE --json` prints exactly one JSON object, `{"diagnostics":[...]}`, to standard output,
even when the list is empty, and nothing else ([diag.json]). The exit status is as for [tool.check].
An E031 diagnostic has a `hole` object ([tool.hole.json]).

```sh
$ drics check prog.drc --json
{"diagnostics":[{"severity":"error","code":"E004","message":"cannot assign to `n`: it is not mutable","file":"prog.drc","line":3,"column":3,"fix":"declare it with `let mut n = ...`","notes":[],"edit":{"fix_id":"let-mut","edits":[{"line":2,"column":6,"end_line":2,"end_column":6,"replacement":" mut"}]}}]}
```

[tool.hole.json]
Since v0.8, the JSON of an E031 diagnostic has, after `edit`, a key `hole` whose value is an object
with these keys, in this order:

| Key | Value |
|---|---|
| `name` | the name after `?`, without the `?`, or `null` for `_` |
| `expected_type` | the type the hole must have, as Drics writes it (`"Int"`, `"List<Str>"`), or `null` when nothing fixes it yet or the value is not used |
| `value_used` | `false` for a hole whose value is thrown away, such as a statement on its own line; otherwise `true` |
| `effects` | the effects allowed at the hole, an array of names (`[]` in pure code and in contracts) |
| `in_scope` | every name in scope and every top-level function that returns the expected type, best fit first: objects `{"name","type","kind","match"}`, where `kind` is `parameter`, `variable`, `function` or `result`, and `match` is `exact`, `produces` or `other` ([expr.hole.scope]) |
| `suggestions` | up to 5 expressions of exactly the expected type, as strings ([expr.hole.suggest]) |
| `candidates` | how many such expressions were found in all |

When `candidates` is 1, `edit` is the fix `fill-hole`, which replaces the hole with that expression;
otherwise `edit` is `null`.

```json
{"severity":"error","code":"E031","message":"hole `?x` needs a value of type `Int`","file":"h.drc","line":2,"column":5,"fix":"fill it with `n`","notes":["effects allowed here: none (this code is pure)","in scope, best fit first: `n: Int`, `s: Str`","a program with a hole does not run"],"edit":{"fix_id":"fill-hole","edits":[{"line":2,"column":5,"end_line":2,"end_column":7,"replacement":"n"}]},"hole":{"name":"x","expected_type":"Int","value_used":true,"effects":[],"in_scope":[{"name":"n","type":"Int","kind":"parameter","match":"exact"},{"name":"s","type":"Str","kind":"parameter","match":"other"}],"suggestions":["n"],"candidates":1}}
```

## 12.3 `drics run` and `drics test`

[tool.run]
`drics run FILE` checks the file and prints its diagnostics. If there is an error, nothing runs and it
exits with 1. Otherwise it runs `main` ([fn.main]). It exits with 0 when `main` finishes, and with 1
when the program stops with a run-time error (which is printed) or `main` returns `Err(e)`, in which
case `main returned Err(...)` is printed to standard error, as text even with `--json`. A file with no
`main` is R000. Since 0.9.10 the words after FILE that are not options, and every word after `--`,
are the program's arguments (`args()`, [builtins.fn.args]), and `exit(n)` ([builtins.fn.exit]) ends
the run with status `n`, which may be any status from 0 to 255; `drics replay` of a trace that ends
with `exit(n)` exits with `n` too (with `--check` or `--diff`, its own status). The other commands
take no program arguments: "only `drics run` takes arguments for the program", status 2.

[tool.test]
`drics test FILE` checks the file in the same way, then runs every test in the order written
([test.run]). Since 0.9.1 the output is **compact** by default: for each test that fails it prints
`test NAME ... FAILED` to standard output and the test's diagnostic to standard error; then, if any
test failed, an empty line; then `N passed, M failed`. So a run where every test passes prints only
`N passed, 0 failed`. With `--verbose`, and always with `--json`, it also prints `test NAME ... ok` for
each test that passes, in order, and the empty line before the totals is always there: that is the
output of every run before 0.9.1. `--compact` asks for the default explicitly (it is kept for scripts
that pass it, and changes nothing with `--json`); giving both `--verbose` and `--compact` is a usage
error. It exits with 1 if any test failed. A file with no tests, run without `--props`, prints
`FILE: no tests` to standard error and exits with 0. In a program of several modules, a test of a
module other than the entry is named `MODULE: NAME` ([modules.md](modules.md)).

```
$ drics test examples/shop.drc
5 passed, 0 failed
$ drics test examples/modules/shop.drc --verbose
test pricing: tax rounds half up ... ok
test catalog: a row needs two parts ... ok
test an unknown product is reported ... ok

3 passed, 0 failed
```

[tool.run.json]
With `--json`, `run` and `test` print diagnostics as JSON objects to standard error, one object per
report: one for the check's warnings (only if there are any), one for a sandbox rejection
([tool.allow.reject]), and one for each run-time error or failed test. Test progress lines stay text on
standard output, one per test, as with `--verbose` ([tool.test]).

[tool.run.record]
Since v0.7, `drics run FILE --record TRACE` runs `main` as usual and writes every call of a built-in
with an effect to the file `TRACE` ([effects.journal.record]), in the format of [tool.trace]. The
trace is written when the run ends, whether `main` finished, returned `Err` or stopped with a
run-time error, and the line `recorded N effect call(s) to TRACE` goes to standard error. If the
trace cannot be written, `error: cannot write the trace TRACE: ...` is printed and the command exits
with 2, whatever the run did. A run that the sandbox rejects ([tool.allow.reject]) or a file with an
error runs nothing and writes no trace.

[tool.test.fakes]
Since v0.7, `drics test FILE --fakes TRACE` runs the tests with every effect except `Io` answered
from the trace ([effects.journal.fakes]). The trace is read before the file is checked; a trace that
cannot be used is E445 ([tool.trace.errors]). A call with no recorded answer stops its test with
R017, and the other tests still run.

[tool.seed]
Since 0.9.14 (RFC 0011, 3.5), `--seed N` (a whole number from 0 to 18446744073709551615) on `drics run`
and `drics test` keys `Random`'s ChaCha20 stream from `N` ([std.random]), so every draw is the same on
every run, engine and machine, and `random.seeded(N)` gives the same numbers. `drics test` is
hermetic: it always seeds `Random`, with 1 unless `--seed` says otherwise, and each test starts from
the seed's first draw, whatever ran before it. When `--seed` is given and the code that runs draws, the
line `Random is seeded (--seed N): not for secrets` goes to standard error before the run. Secrets
are never seeded ([std.random.secrets], since 0.9.16): on `drics run`, each call of `random.token` and
`crypto.password_hash` prints `C: drawn from the operating system, not from --seed N: a secret is
never seeded`, and on `drics test`, where they do come from the seed, `C: Random is seeded (--seed
N): not for secrets` (in 0.9.14 and 0.9.15 `random.token` was seeded and said the latter on both).
Without a seed, `drics run` draws from the operating system. The trace records the seed
([effects.journal.seed]). On `drics replay`, `--seed N` asks that the trace was recorded with `N`:
otherwise E445, "it was recorded with --seed K, and this replay asks for --seed N" (or "without
--seed"); the draws themselves always come from the trace. With `--props`, the same `--seed` also
seeds the generated cases ([tool.props.options]).

[tool.clock]
Since 0.9.14, `--clock T` on `drics run` and `drics test`, where `T` is an RFC 3339 instant such as
`2026-12-23T09:30:00Z` (read as `time.parse_rfc3339` reads it), starts a fake clock at `T`:
`time.now()` and `now_ms()` give `T` plus what `time.sleep` has added, `time.monotonic()` gives what
`time.sleep` has added (0 at the start), and `time.sleep(d)` adds `d` (nothing for a negative `d`)
and returns at once. Nothing else moves the clock, so a test of a timeout or an expiry is
deterministic and instant. `drics replay` takes no `--clock`: its clock is the trace.

## 12.4 `--allow`: sandboxed runs

[tool.allow]
`drics run`, `drics test` and `drics replay` take `--allow EFFECTS`, which runs the program in a
sandbox that grants only the effects listed ([effects.sandbox]). The value is a comma-separated list
of grants; spaces around each grant are ignored, and empty items are skipped. A grant is an effect
label (`Io`, `File`, `Clock`, `Env`, `Net`), which grants the whole effect, or a narrow grant
`File:PATH`, `Env:KEY` or `Net:HOST`, or, since 0.9.12, `File.read:PATH` or `File.write:PATH`
([effects.sandbox.access]). Grants add up, across commas and across several `--allow`
options: `--allow Io --allow File:./a,File:./b` grants `Io` and two directories. A whole grant of an
effect includes every narrow grant of it, in either order: `File:./a,File` grants all of `File`.

[tool.allow.empty]
`--allow ""` is a valid grant of nothing: only a program whose `main` (or whose tests) need no effect
can run. Without `--allow`, there is no sandbox, and a program may use every effect that `main`, or each
test, declares.

[tool.allow.errors]
A grant that cannot be read is E444, a usage error (exit status 2), reported before the file is
checked: an unknown effect, compared with case (`io` is E444, with "did you mean `Io`?"); a narrow
grant of an effect that cannot be narrowed (`Io:stdout`, with the fix "`Io` cannot be narrowed; only
`File:path`, `File.read:path`, `File.write:path`, `Net:host` and `Env:key` can: write `Io`"); a narrow
grant with nothing after the `:` (`File:`, with the fix "name a path after the `:`, as in
`File:./data`"); and since 0.9.12 `File.read` or `File.write` without a path, or with nothing after
its `:` (fix "name a path after `File.read:`, as in `File.read:./data`; to grant every path, write
`File.read:/`"). Any other dotted name (`File.exec:x`) is an unknown effect. The "did you mean" allows up
to two edits; with no close name, the fix lists the effects.

```
$ drics run agent.drc --allow Fiel
error[E444]: the sandbox policy has an unknown key or effect `Fiel`
 --> the --allow option
  = fix: did you mean `File`?
```

[tool.allow.errors.json]
With `--json`, E444 is printed to standard error as `{"diagnostics":[{"severity":"error","code":"E444",
"message":...,"file":null,"line":null,"column":null,"fix":...,"notes":[],"edit":null}]}`: it has no
place in the source, so `file`, `line` and `column` are `null`. Since v0.7 it has `"edit":null` like
every other diagnostic (errata E40, fixed). E445 ([tool.trace.errors]) has the same form.

[tool.allow.reject]
After a clean check, a sandboxed run first applies the static layer ([effects.sandbox.static]): if it
reports E440 or E442, those diagnostics are printed, nothing runs (not even the tests that need no
effect, for `drics test`), and the command exits with 1. A narrow grant that is denied while the
program runs stops it with R015 ([effects.sandbox.runtime]); in `drics test`, only the test that was
denied fails, and the others still run.

## 12.5 `drics capabilities`

[tool.capabilities]
`drics capabilities FILE` checks the file, and if there is an error, prints the diagnostics and exits
with 1. Otherwise it prints what `main` and each test need ([effects.sandbox.needs]) and exits with 0.
The text form has one line per root, `main: Env, File, Io` (or `main: nothing`, or
`main: (no `fn main`)`), then, for each test, `test "NAME": ...`. Under each root, one indented line
per effect gives the effect and the call path to its first use:

```
$ drics capabilities agent.drc
main: Env, File, Io
  Env    main → port (line 11) → env_var (line 6)
  File   main → load (line 10) → read_file (line 2)
         reading: the narrowest grant is `File.read:PATH`
  Io     main → print (line 10)
test "pure": nothing
test "reads": File
  File   test "reads" → load (line 15) → read_file (line 2)
         reading: the narrowest grant is `File.read:PATH`
```

Since 0.9.12, the `File` line is followed by one more: "reading", "writing" or "reading and writing",
as the root's reachable code uses files ([effects.sandbox.access]), and the narrowest grants that
would do. A path that enters the standard library ends at the standard function the program called,
named as the program names it (`main → fs.walk (line 4)`), not at the intrinsic inside it; E440's
note and fix name it the same way.

[tool.capabilities.json]
With `--json`, it prints one JSON object to standard output:
`{"file":NAME,"main":ROOT,"tests":[...]}`. `main` is `null` when the file has no `main`; otherwise it,
and each element of `tests`, is an object with `effects`, the effect names in alphabetical order, and
`needs`, one object `{"effect":E,"path":[...]}` per effect in the same order. Each test object also has
`name`, first. A path is a list of hops `{"name":N,"line":L,"column":C}`: the first hop is the root
(`main`, or `test "NAME"`, at its declaration), each next hop a user function at the place where the
previous one calls or names it, and the last hop the built-in at its call. Since 0.9.12, a root that
uses `File` also has `"file_access"`, a list of `"read"` and `"write"`. Since 0.9.0, for a program
of several modules, the text form adds a table with one row per module (its budget and where it comes
from, the effects its functions declare, and the functions that use them), and the JSON object adds a
`"modules"` list; both are specified in [modules.md](modules.md).

```json
{"file":"agent.drc","main":{"effects":["Env","File","Io"],"needs":[{"effect":"Env","path":[{"name":"main","line":9,"column":1},{"name":"port","line":11,"column":11},{"name":"env_var","line":6,"column":5}]},...]},"tests":[{"name":"pure","effects":[],"needs":[]},...]}
```

## 12.6 `drics fix`

[tool.fix]
`drics fix FILE` applies the machine-applicable edits that the diagnostics carry ([diag.edit]), and
writes the file back if anything changed. It considers every diagnostic, warnings included (W008 and,
since 0.9.0, W600 have edits; the thrown-away result that was W007 is the error E032 since 0.9.1).
Since 0.9.0, for a program of several modules (or one with a `drics.toml`), it fixes the whole
program: an edit can be in any module ([diag.edit]), every round checks the whole program again, and
it writes back each file that changed ([mod.effects.fix]). An edit marked `"applicability":"likely"`,
such as an E003 edit that would change the `pub` signature of another module, is applied only with
`--likely`; without it, `drics fix` applies only the certain (`machine`) edits. No fix ever widens an
effect budget: E610 has no edit that touches `drics.toml` ([mod.budget.rule]). `--code CODE` applies only the edits of diagnostics with that code, such as
`--code E004`. The edit `fill-hole` of E031 ([tool.hole.json]) is applied only with `--code E031`,
never by default, because the one expression of the right type may still be the wrong one.

[tool.fix.rounds]
`drics fix` works in rounds, at most 10. Each round checks the current text and gathers the edits.
It applies all of them at once, skipping a fix whose edits overlap an edit already taken (it waits for
the next round), and keeps the result if it *helps*. Otherwise it tries the fixes one at a time, and
keeps each one that helps. The rounds stop when a round keeps nothing or there is nothing left to fix.
A fix is all of its edits or none of them.

[tool.fix.helps]
A new text helps when it has fewer diagnostics (warnings included) than the old one, and every code
in it was already in the old one. When the old text has a lexing or parsing error, the new text helps
instead when it has no such error or its first one is later in the file. So `drics fix` never makes a
file worse by these measures, and a fix can uncover another for the next round: adding `uses Io` to a
function makes its callers need it too, so E003 is fixed up the chain of callers.

[tool.fix.write]
Without `--dry-run` or `--check`, `drics fix` prints, to standard error, one line `fixed K x CODE
(FIX_ID)` per kind of fix applied, then every diagnostic left (human form), then
`FILE: ok (N fix(es) applied)` and exits with 0 if no error is left, or
`FILE: N fix(es) applied, M error(s) left to fix by hand` and exits with 1. Warnings left do not fail.
A file that cannot be written exits with 2.

```
$ drics fix examples/mistakes.drc
fixed 1 x E003 (add-uses)
fixed 1 x E004 (let-mut)
fixed 1 x E005 (rename)
fixed 1 x E001 (rename)
error[E009]: this `match` does not cover every case: `Err(_)` is missing
...
examples/mistakes.drc: 4 fix(es) applied, 2 error(s) left to fix by hand
```

[tool.fix.dry-run]
`--dry-run` writes nothing. It prints the changes as a unified diff to standard output, with the
headers `--- FILE` and `+++ FILE (fixed)` and three lines of context, and then `FILE: N fix(es) would
be applied`, or `FILE: nothing to fix`, to standard error. It exits with 0.

[tool.fix.check]
`--check` is `--dry-run` for continuous integration: the same output, but it exits with 1 if any fix
would be applied, and 0 if there is nothing to fix. A file with errors that have no edit passes
`--check`; use `drics check` to fail on those. `--check` wins over `--dry-run` when both are given.

## 12.7 `drics replay`

[tool.replay]
Since v0.7, `drics replay FILE TRACE` reads the trace (E445 if it cannot be used, [tool.trace.errors]),
checks the file like `drics run`, applies `--allow` like `drics run` (E440, E442), and then runs `main`
with every effect answered from the trace, in order ([effects.journal.replay]). Nothing touches the
outside world. Without `--check` or `--diff`, the program's output is printed as it is replayed,
from the recorded text. The command exits with 0 when the run follows the trace to its end and
`main` finishes; and with 1 when the run diverges (R016), stops with another run-time error (such as
R015 from a narrow grant, or the error the recorded run stopped with), or `main` returns `Err`, in
which case `main returned Err(...)` is printed to standard error.

```
$ drics replay app.drc trace.json
lines: 2
```

[tool.replay.check]
`--check` prints no program output. When the run follows the trace, it prints
`replay: matches the trace (N of M effect call(s))` to standard error, where `M` is the number of
events in the trace. When it diverges, it prints R016 instead. The exit status is as for
[tool.replay].

```
$ drics replay app.drc trace.json --check
replay: matches the trace (2 of 2 effect call(s))
```

[tool.replay.diff]
With `--diff`, `Io` calls (`print` and `eprint`) are not matched one by one: the other effects are
answered from the trace in order, the output is collected, and at the end the recorded output lines
are compared with the replayed ones. If they are equal, `replay: the output is the same as the
recorded run` goes to standard error; otherwise a unified diff with the headers `--- recorded output`
and `+++ replayed output` goes to standard output and the command exits with 1. A divergence in the
other effects is still R016. `--check` and `--diff` may be given together.

```
$ drics replay app.drc trace.json --diff
--- recorded output
+++ replayed output
@@ -1,1 +1,1 @@
-lines: 2
+count: 2
```

## 12.8 The trace format

[tool.trace]
A trace is one JSON object with the keys `drics_trace` (the format version, the number `1`), `drics`
(the version of the `drics` that wrote it, a string, `"0.9.3"`), `program` (the file name given to
`drics run`) and `events`, an array with one object per call of a built-in with an effect, in the
order made. Each event has the keys `call` (the built-in's name), `effect` (its label), `args` (the
arguments, as an array) and `result` (what the call returned). Since 0.9.0, in a program of several
modules, each event also has a key `module`, the module of the named function whose code made the call
([modules.md](modules.md)); a reader ignores keys it does not know, so the format version stays 1.
Since 0.9.14 the module of a call made inside the standard library is that of the program's function
that called the library (`main`, not `std.time`), as RFC 0011, 3.4 shows. Since 0.9.14 the header
also has `seed` (the run's `--seed`, or `null`) and `tzdb` (the embedded tz database's version, a
string), after `program` ([effects.journal.seed]); a `seed` that is not a whole number or `null` is
E445. A call of a user function that shadows a built-in ([effects.builtin]) is not an event. `drics run --record` writes the object on one line and
each event on a line of its own, so that two traces diff well, and ends the file with a newline.

```json
{"drics_trace":1,"drics":"0.9.14","program":"app.drc","seed":null,"tzdb":"2026f","events":[
  {"call":"read_file","effect":"File","args":["data.txt"],"result":{"Ok":"a\nb\n"}},
  {"call":"print","effect":"Io","args":["lines: 2"],"result":null}
]}
```

[tool.trace.values]
Values in `args` and `result`, and in the `counterexample` objects of [tool.props.json] and
[tool.prove.json], are written as: `()` as `null`; a Bool, an Int and a Str as a JSON boolean, number
and string; a Float always with a `.` or an exponent (`2.0`), and an infinity or NaN as a string; a
List as an array; `Some(x)`, `None`, `Ok(x)` and `Err(x)` as `{"Some":x}`, `{"None":null}`,
`{"Ok":x}` and `{"Err":x}`; a tuple as `{"Tuple":[...]}`; a Map as `{"Map":[[k,v],...]}`; a record as
`{"Name":{"field":v,...}}`; an enum variant as `{"Variant":[v,...]}`; since 0.9.1, a BigInt as
`{"BigInt":"DIGITS"}` (a string, so no digit is lost) and a heap as `{"Heap":[...]}`, its items smallest
first; a function value as a string; and since 0.9.16 a redacted secret as `{"$redacted":"..."}`
([effects.journal.secrets]), which a replay reads back but never gives to the program (R700). A trace is read back with the same rules, except that a
record, a variant, a BigInt or a heap is refused ("a `Name` value cannot appear in a trace"), since no
built-in with an effect takes or returns one, and a string is always read as a Str.

[tool.trace.print]
For `print` and `eprint`, `args` holds one string, the text printed (as [builtins.show] gives it),
whatever the type of the value passed, and `result` is `null`.

[tool.trace.errors]
A trace that cannot be used is E445, "cannot use the trace `PATH`: WHY", reported before the file is
checked, as a usage error with exit status 2. WHY is that the file cannot be read; that it is not
JSON; that it has no `"drics_trace": 1` field; that it has another version ("it is trace format
version 2, and this Drics reads version 1"); that it has no `events` array; or that an event has no
`call` name, calls something that is not a built-in or has no effect, gives the wrong `effect` for its
built-in, has no `args` array, or holds a value that cannot be read ("event 3 ..."). An event's
`effect` and `result` may be left out; a missing `result` is `null`. The human form is
`error[E445]: ...`, then ` --> the trace PATH` and the fix; with `--json` it has the form of
[tool.allow.errors.json].

## 12.9 `drics test --props`

[tool.props]
Since v0.7, `drics test FILE --props` runs the tests as usual, then property-tests every function
with a contract ([fn.contract.props]); since 0.9.14 not those of the standard modules (`std.random.int`
has `requires lo < hi`), which, like their `test` blocks, are the toolchain's to check. For each such function, in the order written, it prints to
standard output `props NAME ... FAILED` followed by the failure's diagnostic on standard error, or
`props NAME ... skipped (CODE)` followed by the W500, W501 or W502 warning on standard error, and,
with `--verbose` or `--json` (since 0.9.1; before, always), `props NAME ... ok (N cases)` for a function
that passed; since 0.9.9, for a function with `requires`, ``props NAME ... ok (T cases, N met `requires`)``,
where T counts every generated input and N those that met `requires` and passed, so a property that
few inputs reach shows it. Then it prints `props (seed S): P passed, F failed, K skipped`, after an empty line if a
`props` line was printed, and then, if the file has tests, the tests' own summary line. It exits with 1 if a test or
a property failed; skipped functions do not fail. With `--props`, a file with no tests does not print
`FILE: no tests`.

[tool.props.options]
`--props=extreme` is `--props` with the extreme Ints also tried ([fn.contract.props.gen]): without
it, since 0.8.1, generated Ints stay within 1,000,000 of 0, so an overflow is found only when ordinary
inputs cause it. The replay command of a failure found with it says `--props=extreme`.
`--seed N` (default 1) and `--cases N` (default 200, at least 1) are whole numbers; `--only NAME`
tests only the function `NAME` (since 0.9.0, a function of a module other than the entry is named by
its module path, `--only pricing.line_total`, [mod.contracts]). If no function of that name has
`requires` or `ensures`, the command
prints `error: --only NAME: no function of that name has `requires` or `ensures`` and exits with 2.
The same seed, cases and file always give the same cases, and `--only` gives a function the same
cases as without it, since each function's cases are drawn from the seed and its name.

[tool.props.report]
A failure is reported with its own code (R002, R003, R001 for a callee's `requires`, R501, ...), as
the interpreter reports it for the shrunk arguments, with notes added: `found by --props after K
case(s) (seed S)`, followed by `, shrunk from CALL` when shrinking changed the arguments; then
`arguments: p = v, ...`, with `; result = v` when the function returned a value that broke its own
`ensures`. The fix is `replay with `drics test FILE --props --seed S --only NAME``, with `--cases N`
added when it is not 200; since 0.9.9, it is the fix for every failure, and a fix the diagnostic
already had becomes the note `to fix it: FIX` (before, the replay command was then a note instead). For R002 of the function's own `ensures`, the note `called with ...` is left out, since
`arguments:` says the same.

```
error[R002]: contract broken: `clamp` ensures `result >= lo and result <= hi`
 --> clamp.drc:3:13
  |
3 |     ensures result >= lo and result <= hi
  |             ^
  = note: the function itself is wrong: it returned 1
  = note: found by --props after 3 case(s) (seed 1), shrunk from clamp(424147, -7, 409331)
  = note: arguments: n = 1, lo = 0, hi = 0; result = 1
  = fix: replay with `drics test clamp.drc --props --seed 1 --only clamp`
```

[tool.props.json]
With `--json`, each failure is printed to standard error as `{"diagnostics":[...]}` with one
diagnostic, which has, after `edit`, a key `counterexample` whose value is an object with these keys,
in this order: `source` (`"props"`), `function`, `clause` (the text of the broken `ensures` clause of
the function itself, or `null` for any other failure), `args` (an object from each parameter name to
its value in the shrunk case, [tool.trace.values]), `result` (the value returned, or `null`),
`shrunk_from` (the arguments as first found, in the same form; equal to `args` when nothing was
shrunk), `seed`, `cases` (which accepted case failed, from 1), `replayed` (`true`) and `replay` (the
command line). Skips are printed as ordinary JSON diagnostics. Progress lines stay text on standard
output.

```json
"counterexample":{"source":"props","function":"clamp","clause":"result >= lo and result <= hi","args":{"n":1,"lo":0,"hi":0},"result":1,"shrunk_from":{"n":424147,"lo":-7,"hi":409331},"seed":1,"cases":3,"replayed":true,"replay":"drics test clamp.drc --props --seed 1 --only clamp"}
```

## 12.10 `drics check --prove`

[tool.prove]
Since v0.8, `drics check FILE --prove` checks the file as `drics check` does and, if it has no error,
tries to prove its contracts with the SMT solver z3 ([fn.contract.prove]). The solver is the file
named by the environment variable `DRICS_Z3`, if it is set, and otherwise the first `z3` on `PATH`;
it is run once per obligation as `z3 -in -smt2`. Plain `drics check`, `run` and `test` never look for
z3. If the file has an error, its diagnostics are printed as by `drics check` (as `{"diagnostics":[...]}`
with `--json`, with no `prove` key), nothing is proved, and the command exits with 1.

[tool.prove.options]
`--prove=MODES` is `--prove` with a comma-separated list of modes: `verbose` reports W510 for every
clause left to run time, and `safety` adds an obligation for every divisor ([fn.contract.prove.obligations]);
`--prove=verbose,safety` gives both. `--timeout-ms N` sets the solver's limit per obligation (default
2000; a whole number above 0). `--only NAME` proves only the obligations of the function `NAME`
(since 0.9.0, `m.f` for a function of another module, [mod.contracts]).
Since 0.8.1, a name that matches no function is a usage error, "--only NAME: no function of that
name", with the usage text and exit status 2, as with `--props` (errata E48, fixed; in 0.8.0 it proved
nothing and exited with 0). `--json` is as in
[tool.prove.json]. Any other option is a usage error ("`drics check --prove` does not take --allow"),
as is an unknown mode ("unknown --prove mode `fast` (there are `verbose` and `safety`)"), a bad
`--timeout-ms`, or a second file; each exits with 2. `--prove`, `--timeout-ms` and `--only` are
accepted only by `drics check`; `drics run FILE --prove` is "unknown option `--prove`".

[tool.prove.output]
Without `--json`, the command prints to standard output one line per obligation, in the order the
functions are written: `prove WHAT ... RESULT`, where WHAT is `F ensures `CLAUSE``,
`F call of `G` at L:C requires `CLAUSE``, or `F divisor `D` at L:C is not zero`, and RESULT is
`proved`, `counterexample (E510)` (or E511, E513), `unknown: REASON` or `unsupported: REASON`; then an
empty line and `prove: P proved, C counterexample(s), U unknown, N unsupported; every contract is still
checked at run time`. The diagnostics (the check's warnings, then E510 to E513 and W510, W512 and
W513 in the order found) follow on standard error, and, when there is no error, `FILE: ok` or
`FILE: ok (N warning(s))`. It exits with 1 if there is an E510, E511, E512 or E513, and with 0
otherwise: unknown and unsupported clauses, and a missing z3 (W512), do not fail.

```
$ drics check clamp.drc --prove
prove clamp ensures `result >= lo and result <= hi` ... counterexample (E510)

prove: 0 proved, 1 counterexample(s), 0 unknown, 0 unsupported; every contract is still checked at run time
error[E510]: `clamp` does not always ensure `result >= lo and result <= hi`
 --> clamp.drc:3:13
  |
3 |     ensures result >= lo and result <= hi
  |             ^
  = note: found by --prove (z3), and confirmed by running clamp(1, 0, 0)
  = note: arguments: n = 1, lo = 0, hi = 0; result = 1
  = note: path: 5:8 `n < lo` is false
  = fix: replay with `drics check clamp.drc --prove --only clamp`
```

[tool.prove.json]
With `--json`, the command prints one JSON object to standard output and nothing else:
`{"diagnostics":[...],"prove":{...}}`. Each E510, E511 and E513 diagnostic has, after `edit`, a key
`counterexample` with the keys `source` (`"solver"`), `function`, `callee` (the called function for
E511, otherwise `null`), `clause` (the clause, or for E513 the divisor), `args` (by parameter name,
[tool.trace.values]), `result` (the value returned, or `null`), `path` (the branches the
counterexample takes, as strings such as `"5:8 `n < lo` is false"` or `"7:9 arm `Some(x)`"`),
`replayed` (`true`) and `replay`. The `prove` object has the keys `solver` (the solver's path, or
`null` when it was not found), `timeout_ms`, `obligations`, `functions` and `summary`. Each
obligation is `{"function","kind","callee","clause","line","column","result","reason"}`, where `kind`
is `ensures`, `requires` (a callee's precondition at a call) or `division`, `result` is `proved`,
`counterexample`, `unknown` or `unsupported`, and `reason` is a string for the last two and `null`
otherwise. `functions` has one object per function with obligations, `{"function", "proved",
"counterexample", "unknown", "unsupported"}` (counts), and `summary` has the same four counts for the
file.

```json
{"diagnostics":[{"severity":"error","code":"E510",...,"edit":null,"counterexample":{"source":"solver","function":"clamp","callee":null,"clause":"result >= lo and result <= hi","args":{"n":1,"lo":0,"hi":0},"result":1,"path":["5:8 `n < lo` is false"],"replayed":true,"replay":"drics check clamp.drc --prove --only clamp"}}],"prove":{"solver":"/usr/bin/z3","timeout_ms":2000,"obligations":[{"function":"clamp","kind":"ensures","callee":null,"clause":"result >= lo and result <= hi","line":3,"column":13,"result":"counterexample","reason":null}],"functions":[{"function":"clamp","proved":0,"counterexample":1,"unknown":0,"unsupported":0}],"summary":{"proved":0,"counterexample":1,"unknown":0,"unsupported":0}}}
```

[tool.prove.no-solver]
When no solver is found, every obligation is `unknown` with the reason "z3 was not found", and one
W512 "z3 was not found, so no contract was proved" is reported, with a note saying where Drics
looked (such as "`DRICS_Z3` is set to `/nope`, which is not a file", or "`DRICS_Z3` is not set and
there is no `z3` on `PATH`"), the note "every contract is still checked at run time, as without
--prove" and the fix "install z3, or set `DRICS_Z3` to the solver's path". It is reported only when
some obligation needed the solver: a file whose only obligations are trivially true, such as `ensures
true` ([fn.contract.prove.results]), gets none. The command exits with 0 if the check found no error.
When the solver runs but fails on some obligations (it cannot be started, or prints something that is
not an answer), those are `unknown`, and one W513 "the solver failed on N obligation(s), so they are
checked at run time" is reported, with the first failure as a note and the fix "check that `DRICS_Z3`
or `z3` on PATH is z3 4.8 or later". Since 0.8.1, W512 and W513 are reported at the place of the first
obligation, in the order of [tool.prove.output] (usually its clause), so an editor can show them; in
0.8.0 they were at line 1, column 1.

[tool.prove.budget]
Each obligation has the per-query limit of `--timeout-ms`, and the file as a whole has 30 seconds:
obligations reached after that are `unknown` with the reason "the file's 30 s budget ran out".

[tool.prove.dump]
If the environment variable `DRICS_PROVE_DUMP` names a directory, every query sent to the solver is
also written there, as `HASH.smt2`, where HASH is 16 hexadecimal digits computed from the query, for
looking into an encoding problem. The directory is created if needed; a query that cannot be written
is not an error. This is a debugging aid, not part of the output contract.

## 12.11 `drics fmt`

[tool.fmt]
Since v0.8, `drics fmt PATH...` formats each file named, and every file ending in `.drc` under each
directory named (recursively, in sorted order), in the one canonical style ([tool.fmt.style]). It
has no options that change the style. It rewrites each file that changes, printing `formatted PATH`
to standard error, and then `N file(s) checked, K reformatted`. A file already formatted is not
written. With no path it is a usage error. Since 0.9.0 it also puts a file's `import` lines first,
sorted by module path ([mod.fmt]); it formats one file at a time and needs no import resolved.

[tool.fmt.check]
`--check` writes nothing: it prints the path of each file that would change to standard output, then
`N file(s) checked, K would be reformatted` to standard error, and exits with 1 if any file would
change. `--diff` writes nothing either: it prints a unified diff per file that would change, with the
headers `--- PATH` and `+++ PATH (formatted)`, to standard output, and the same summary line; with
`--diff` alone the exit status does not depend on whether a file would change. With both, the diff is
printed instead of the paths, and the exit status is as for `--check`.

[tool.fmt.safe]
`drics fmt` never changes what a program means. A file that does not lex or parse is not touched: its
L- or P-diagnostic is printed with `PATH: not formatted: it does not parse (CODE)`, the other files are
still formatted, the summary adds `N file(s) not formatted because they do not parse`, and the
command exits with 1. Before it writes anything, it parses its own output and compares it with the
original: the two must be the same program (the same syntax tree, ignoring positions and the
layout of contract text) and have the same comments in the same order. If not, the file is left alone,
`error: PATH: not formatted: WHY (a bug in `drics fmt`)` is printed, and the command exits with 2. A
file that cannot be read or written also exits with 2.

[tool.fmt.keep]
The formatter keeps what the syntax tree does not record: every comment, the blank lines between
statements (a run of them becomes one), the parentheses that were written, number and string literals
exactly as written (`1_000`, `\n`), `x += v`, the field shorthand `Point { x, y }`, and holes
(`?name`, `_`). A comment on its own line stays on its own line, above the code that follows it. A
comment after code stays after that code; trailing comments on consecutive lines are lined up, one
space after the longest line. When the formatter splits a line, a trailing comment stays on one of the
lines made from it, not on a line of its own: `fn add(a:Int,b:Int)->Int{ a+b } // c` becomes three
lines, the second `    a + b // c`. Since 0.8.1, a trailing comment inside a parameter list keeps
the list one parameter per line, with a trailing comma, so `fn sum(a: Int,  // first` with
`b: Int) -> Int {` on the next line becomes `fn sum(`, `    a: Int, // first`, `    b: Int,`,
`) -> Int {` (errata E47, fixed; 0.8.0 refused the file as in [tool.fmt.safe], with exit status 2).

[tool.fmt.style]
The style, in brief:

| What | Rule |
|---|---|
| Indentation | 4 spaces per level |
| Line width | 100 characters. A construct goes on one line if it fits |
| Lists that do not fit | arguments, list and tuple elements, record fields and parameters go one per line, with a trailing comma. A function literal as the last argument stays on the line, and only its body breaks |
| Method chains that do not fit | one `.method()` per line, indented once; a variable keeps its first call on its line (`text.chars()`) |
| Long `and`, `or`, `+`, comparisons | break before the operator, indented once (after a `-`, since a line that starts with `-` starts a new statement, [lex.newline]) |
| Blocks | the bodies of functions, tests, `for`, `while` and an `if` without `else` always break. A block with one simple statement may stay on one line elsewhere, as in `fn(x) { x + 1 }` |
| `if`/`else`, `match` | on one line only if it fits in 80 (`if`) or 60 (`match`) characters: `if n < 10 { "0" } else { "" }` |
| `match` arms | one per line, each ending with a comma |
| Records and enums | a record's fields one per line, without commas; an enum on one line if no variant holds a value (`enum Status { Open, Done }`), otherwise one variant per line with a comma |
| Contracts | each `requires` and `ensures` on its own line, indented once, with `{` on the line below them; a clause written over several lines is joined into one when it fits |
| Spaces | around binary operators and `=`, after commas and `:`; none inside `()` and `[]`; one inside `{ }` on one line |
| Blank lines | one between top-level items; inside blocks, runs of blank lines become one, and blank lines at the start and end of a block go |

```
$ drics fmt --diff f.drc
--- f.drc
+++ f.drc (formatted)
@@ -1,4 +1,4 @@
-fn  add(a:Int,b:Int)->Int{ a+b }
+fn add(a: Int, b: Int) -> Int {
+    a + b
+}
```

## 12.12 Exit statuses

[tool.exit]
Every command exits with one of three statuses, except a program that ends itself with `exit(n)`:

| Status | Means |
|---|---|
| 0 to 255 | since 0.9.10, `drics run` and `drics replay` of a program that called `exit(n)`: `n` |
| 0 | success: no error (warnings allowed); for `run`, `main` finished and did not return `Err`; for `test`, every test and property passed (skips allowed); for `replay`, the run followed the trace to its end and the output matched; for `check --prove`, no E510 to E513 (unknown, unsupported and W512 allowed); for `fix --dry-run`, always; for `fix --check` and `fmt --check`, nothing to change |
| 1 | the file has an error (including a hole, E031); a sandboxed run was rejected (E440, E442); the program stopped with a run-time error, including R015, R016 and R017; `main` returned `Err`; a test or property failed; `replay --diff` found different output; `check --prove` found a counterexample or an impossible `requires` (E510 to E513); `fix` left an error; `fix --check` or `fmt --check` found something to change; `fmt` met a file that does not parse |
| 2 | a usage error ([tool.usage-errors], [tool.prove.options]), including E444, E445, an unreadable file, and `--only` naming no function with a contract under `--props`; `fix`, `fmt` or `--record` could not write a file; `fmt` refused its own output ([tool.fmt.safe]) |

## 12.13 Engines

[tool.engine]
Since 0.9.3, `run`, `test`, `replay` and the replays of `--props` and `--prove` run a program's
functions on a **register bytecode VM** by default: each function of the program is lowered, the
first time it is called, to instructions over numbered registers, with calls resolved to function
numbers (`src/interp/lower.rs`, `src/interp/vm.rs`). The tree-walking interpreter (`src/interp.rs`)
stays the reference semantics. It runs the bodies of `test` blocks, every contract, and any function
the VM does not lower (only code that the checker refuses, such as `break` outside a loop, so a
checked program never needs it); calls go between the two engines in both directions. The
environment variable `DRICS_ENGINE` chooses: `DRICS_ENGINE=tree` runs everything on the tree-walker,
and `DRICS_ENGINE=vm`, any other value, or no value is the VM. The two engines are required to give the
same output, the same diagnostics (code, message, place and notes), the same effect calls and the same
exit status for every program: a call through the VM makes the same checks, in the same order, as the
tree-walker ([fn.call.order]: argument types, effects, depth, `requires`, the return type and
`ensures`), and every operation that can fail uses the tree-walker's own code for it. So no paragraph
of this Reference depends on the engine. `tests/engines.rs` and the random programs of
`tests/vm_fuzz.rs` check this.

[tool.engine.report]
If the environment variable `DRICS_VM_REPORT` is set, to any value, the VM prints to standard error,
as it lowers each function, `vm: `F` lowered: N instructions, R registers`, or
`vm: `F` runs on the tree-walker: WHY`, and, for a part of a function that it leaves to the
tree-walker, `vm: in `F`, WHAT runs on the tree-walker`. With `DRICS_ENGINE=tree` nothing is printed.
This is a debugging aid, not part of the output contract.

[tool.engine.json]
Since 0.9.13, if the environment variable `DRICS_JSON` is `reference`, `run`, `test` and the other
commands that run a program use std.json's Drics functions to read and write JSON text, instead of
its Rust fast path ([std.json.fast]). The output is the same either way; only the speed differs.
Native code always uses the Drics functions. Any other value, or none, is the fast path.

```
$ DRICS_VM_REPORT=1 drics run p.drc
vm: `main` lowered: 4 instructions, 3 registers
vm: `f` lowered: 2 instructions, 2 registers
42
```
