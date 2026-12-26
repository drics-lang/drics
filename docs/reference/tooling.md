# 12. Tooling

*The Drics Reference, v0.8. **Revised for 0.9.25**: section 12.17 (the language server's
completion, `drics fix --edition` and the manifest's `edition`); ground truth `src/lsp/complete.rs`,
`src/fix.rs` and `src/manifest.rs`, tests in `tests/lsp.rs`, `tests/fix.rs` and the unit tests of
`src/fix.rs`. **Revised for 0.9.23**: section 12.16 (`drics run --profile`,
`drics build -g`, the language server's references and rename); ground truth `src/profile.rs`,
`src/native.rs`, `src/interp/native.rs` and `src/lsp/rename.rs`, tests in `tests/tooling.rs` and
`tests/lsp.rs`. **Revised for 0.9.22**: sections 12.14 (`--filter`, `--list`, `-j`,
`--coverage`) and 12.15 (`drics doc`, doc tests); ground truth `src/testrun.rs`, `src/coverage.rs`
and `src/doc.rs`, tests in `tests/doc.rs`. Ground truth: `src/main.rs` (the commands, their options and exit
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
| `drics run FILE [ARGS...] [-- ARGS...]` | checks, then runs `main`; since 0.9.10 the ARGS are the program's `args()` | `--allow`, `--record`, `--json`; since 0.9.14 `--seed`, `--clock`; since 0.9.23 `--profile`, `--profile-out` ([tool.profile]) |
| `drics test FILE` | checks, then runs every `test` block | `--allow`, `--fakes`, `--props` or `--props=extreme`, `--seed`, `--cases`, `--only`, `--json`, `--verbose` or `--compact` (0.9.1); since 0.9.14 `--clock`; since 0.9.22 `--filter`, `--list`, `-j`, `--coverage`, `--coverage-out` ([tool.test.select], [tool.test.parallel], [tool.test.coverage]) |
| `drics replay FILE TRACE` | checks, then runs `main` with every effect answered from the trace | `--check`, `--diff`, `--allow`, `--json`; since 0.9.14 `--seed` |
| `drics capabilities FILE` | checks, then prints the effects `main` and each test need, and, for a program of several modules, each module's budget and effects | `--json`; since 0.9.25 `--deps` ([mod.caps.deps]) and `--diff REV` ([mod.caps.diff]) |
| (with dependencies, 0.9.25) | `check`, `run`, `test`, `capabilities` and `build` write drics.lock when it changed ([mod.lock]) | `--locked` ([mod.lock.locked]) |
| `drics fix FILE` | applies the checker's machine-applicable edits, then checks again | `--code`, `--dry-run`, `--check`, `--likely` (0.9.0); since 0.9.25 `--edition YEAR`, with `--dry-run` and `--check` only ([tool.fix.edition]) |
| `drics fmt PATH...` | formats files, or every `.drc` file under a directory, in place | `--check`, `--diff` |
| `drics test FILE --doc` (0.9.22) | runs the doc tests of FILE's doc comments; FILE may be `std` or `std.NAME` ([tool.doc.test]) | `--filter`, `--list`, `-j`, `--json`, `--verbose` or `--compact` |
| `drics doc TARGET...` (0.9.22) | writes API documentation of every `pub` item ([tool.doc]); a TARGET is an entry file, `std` or `std.NAME` | `--format html` or `md`, `-o DIR` |
| `drics build FILE` | compiles to a native binary through C (RFC 0010, an early stage) | `-o`, `-O0` to `-O3`, `--release`, `--emit-c`; since 0.9.23 `-g` ([tool.build.debug]); since 0.9.29 `--target wasi` ([tool.build.wasi]) |
| `drics lsp` | a language server on standard input and output (RFC 0012, B.1) | `--stdio`; since 0.9.23 references and rename ([tool.lsp.rename]); since 0.9.25 completion ([tool.lsp.completion]) |
| `drics add FILE --path DIR` (0.9.25) | adds a pure package with a grant of nothing, or prints what it uses and the lines a person adds ([mod.add]) | `--json`, `--git URL --rev COMMIT` instead of `--path` ([mod.git]), `--offline` |
| `drics fetch FILE` (0.9.25) | puts every git dependency in the cache, for `--offline` builds ([mod.offline]) | |
| `drics remove FILE NAME` (0.9.25) | removes a dependency and its grant ([mod.remove]) | |
| `drics grant FILE NAME EFFECT...` (0.9.25, proposed) | for people at a terminal: widens a dependency's grant after showing what its code does ([mod.grant.cmd]) | `--offline` |
| `drics audit FILE` (0.9.25) | for the locked dependencies: the advisories of a local file, every granted effect, grants wider than used ([mod.audit]) | `--advisories FILE`, `--json`, `--offline` |
| `drics semver OLD NEW` (0.9.25) | the API diff of two versions of a package and the version it needs; E288 if NEW's is too small ([mod.semver]) | `--json`, `--offline` |
| `drics vendor FILE` (0.9.25) | copies every dependency into `vendor/`, which builds then read from ([mod.vendor]) | `--check` ([mod.vendor.check]), `--offline` |
| `drics update FILE [NAME...]` (0.9.25) | writes drics.lock again, recording the effects the named dependencies came to use ([mod.lock.e271]) | |
| `drics effects` | lists the effect labels (six since 0.9.14, seven since 0.9.20) and what each means | |
| `drics version`, `drics --version` | prints `drics VERSION`, such as `drics 0.9.23` | |

[tool.options]
`--allow`, `--code`, `--record`, `--fakes`, `--seed`, `--clock` (0.9.14), `--cases`, `--only` and, since 0.9.25,
`--edition` take a value as the next argument; `--allow` and `--code` also accept `--allow=VALUE` and `--code=VALUE`. `--allow` may be
given several times, and the values add up ([tool.allow]); for the others, the last one counts.
`--json`, `--dry-run`, `--check`, `--diff`, `--props`, since 0.8.1 `--props=extreme`, since 0.9.0
`--likely` and since 0.9.1 `--verbose` and `--compact` are flags (`--props=` with any other value is
"unknown option"). `--cases` and `--only` belong to `--props`: without it they are a usage error
("--cases and --only go with --props"; before 0.9.14 the message also named `--seed`). Since 0.9.14
`--seed` also seeds `Random` ([tool.seed]); on `drics test` without `--props` it needs a test that
uses `Random`, or it is a usage error ("--seed goes with --props, or with tests that use `Random`; no
test of FILE does").

<!-- ref: as=dice.drc -->
```drics
import std.random

fn roll() -> Int uses Random {
    random.int(1, 6)
}

fn main() uses Io, Random {
    print(roll())
}

test "a roll is a die's face" uses Random {
    let r = roll()
    expect r >= 1 and r <= 6
}
```

```console
$ drics run dice.drc --allow=Io --allow Random --seed 42
Random is seeded (--seed 42): not for secrets
5
$ drics run dice.drc --seed=4
error: unknown option `--seed=4`
...
$ drics test dice.drc --cases 5
error: --cases and --only go with --props
...
```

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

```console
$ drics run dice.drc --seed 42
Random is seeded (--seed 42): not for secrets
5
$ drics test dice.drc --seed 42 --verbose
Random is seeded (--seed 42): not for secrets
test a roll is a die's face ... ok

1 passed, 0 failed
$ drics run dice.drc --seed x
error: --seed needs a whole number, not `x`
...
```

[tool.clock]
Since 0.9.14, `--clock T` on `drics run` and `drics test`, where `T` is an RFC 3339 instant such as
`2026-12-23T09:30:00Z` (read as `time.parse_rfc3339` reads it), starts a fake clock at `T`:
`time.now()` and `now_ms()` give `T` plus what `time.sleep` has added, `time.monotonic()` gives what
`time.sleep` has added (0 at the start), and `time.sleep(d)` adds `d` (nothing for a negative `d`)
and returns at once. Nothing else moves the clock, so a test of a timeout or an expiry is
deterministic and instant. `drics replay` takes no `--clock`: its clock is the trace.

<!-- ref: as=clock.drc test="--clock 2026-12-23T09:30:00Z" -->
```drics
import std.time

fn stamp() -> Str uses Clock {
    time.sleep(time.seconds(2))
    time.format_rfc3339(time.now())
}

fn main() uses Io, Clock {
    print(stamp())
}

test "the clock starts where told" uses Clock {
    expect stamp() == "2026-12-23T09:30:02Z"
}

test "and again in each test" uses Clock {
    expect stamp() == "2026-12-23T09:30:02Z"
}
```

```console
$ drics run clock.drc --clock 2026-12-23T09:30:00Z
2026-12-23T09:30:02Z
$ drics test clock.drc --clock yesterday
error: --clock needs an RFC 3339 instant: `yesterday` is not an RFC 3339 timestamp: expected YYYY-MM-DDTHH:MM:SS, an optional fraction, then `Z` or an offset such as `+01:00`
...
```

The sleep returns at once and moves the fake clock by two seconds.

## 12.4 `--allow`: sandboxed runs

[tool.allow]
`drics run`, `drics test` and `drics replay` take `--allow EFFECTS`, which runs the program in a
sandbox that grants only the effects listed ([effects.sandbox]). The value is a comma-separated list
of grants; spaces around each grant are ignored, and empty items are skipped. A grant is an effect
label (`Io`, `File`, `Clock`, `Env`, `Net`), which grants the whole effect, or a narrow grant
`File:PATH`, `Env:KEY` or `Net:HOST`, or, since 0.9.12, `File.read:PATH` or `File.write:PATH`
([effects.sandbox.access]), or, since 0.9.19, `Net:HOST:PORT` ([effects.sandbox.net]), or, since
0.9.20, `Proc:PROGRAM` ([effects.sandbox.proc]), or, since 0.9.21, `Net.listen:PORT` or `Net.listen:ADDR:PORT` ([effects.sandbox.listen]); `Proc` and `Random` are labels too. Grants add up, across commas and across several `--allow`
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
`File:path`, `File.read:path`, `File.write:path`, `Net:host`, `Net:host:port` (since 0.9.19),
`Net.listen:port`, `Net.listen:addr:port` (since 0.9.21), `Env:key` and `Proc:program` (since 0.9.20)
can: write `Io`"); since 0.9.20 a `Proc:` grant whose
program is not found on `PATH`, is not an executable file, or is a relative path; since 0.9.21 a
`Net.listen` grant without a scope, or whose scope is not `PORT` or `ADDR:PORT` (fix "write
`Net.listen:PORT` for loopback, or `Net.listen:ADDR:PORT` for one address"); a narrow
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
it is run once per obligation as `z3 -in -smt2 tactic.default_tactic=smt`. Plain `drics check`, `run` and `test` never look for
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

<!-- ref: as=half.drc -->
```drics
fn half(n: Int) -> Int
    requires n >= 0
    ensures result <= n
{
    n / 2
}
```

```console
$ DRICS_PROVE_DUMP=dumps drics check half.drc --prove
prove half ensures `result <= n` ... proved

prove: 1 proved, 0 counterexample(s), 0 unknown, 0 unsupported; every contract is still checked at run time
half.drc: ok
```

One of the two queries it wrote, `dumps/cdc671eaad334efc.smt2` (the other is the `ensures`):

<!-- ref: matches=dumps/cdc671eaad334efc.smt2 -->
```text
(set-option :timeout 2000)
(set-logic ALL)
(define-fun drics_div ((a Int) (b Int)) Int (ite (>= a 0) (ite (> b 0) (div a b) (- (div a (- b)))) (ite (> b 0) (- (div (- a) b)) (div (- a) (- b)))))
(define-fun drics_rem ((a Int) (b Int)) Int (- a (* b (drics_div a b))))
(declare-const p_n Int)
(define-fun result_ () Int (drics_div p_n 2))
(assert (and (<= (- 9223372036854775808) p_n) (<= p_n 9223372036854775807)))
(assert (>= p_n 0))
(check-sat)
```

## 12.11 `drics fmt`

[tool.fmt]
Since v0.8, `drics fmt PATH...` formats each file named, and every file ending in `.drc` under each
directory named (recursively, in sorted order), in the one canonical style ([tool.fmt.style]). It
has no options that change the style. It rewrites each file that changes, printing `formatted PATH`
to standard error, and then `N file(s) checked, K reformatted`. A file already formatted is not
written. With no path it is a usage error. Since 0.9.0 it also puts a file's `import` lines first,
sorted by module path ([mod.fmt]); it formats one file at a time and needs no import resolved.
Since 0.9.25 it skips a directory that holds `drics-vendor.lock` ([mod.vendor]).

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
| 1 | the file has an error (including a hole, E031); a sandboxed run was rejected (E440, E442); the program stopped with a run-time error, including R015, R016 and R017; `main` returned `Err`; a test or property failed; `replay --diff` found different output; `check --prove` found a counterexample or an impossible `requires` (E510 to E513); `fix` left an error; `fix --check` or `fmt --check` found something to change; `fmt` met a file that does not parse; since 0.9.22 a doc test failed, or `drics doc` of a program that does not check |
| 2 | a usage error ([tool.usage-errors], [tool.prove.options]), including E444, E445, an unreadable file, and `--only` naming no function with a contract under `--props`; `fix`, `fmt`, `--record`, `--coverage-out` or `drics doc` could not write a file; `fmt` refused its own output ([tool.fmt.safe]) |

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

<!-- ref: as=list.drc -->
```drics
import std.json

fn main() uses Io {
    print(json.encode([1, 2, 3]))
}
```

```console
$ DRICS_JSON=reference drics run list.drc
[1,2,3]
$ drics run list.drc
[1,2,3]
```

## 12.14 Choosing and running tests (0.9.22)

[tool.test.select]
`drics test FILE --filter TEXT` runs only the tests whose name, as `drics test` prints it (`NAME`, or
`MODULE: NAME` for a test of another module), contains `TEXT`, compared exactly (case included).
After the totals it prints `, N filtered out`: `1 passed, 0 failed, 3 filtered out`; without
`--filter` the totals are as before. A filter that keeps no test runs none and exits with 0.
`--props` still checks every contract. `drics test FILE --list` checks the file, then prints
`test NAME` for each test that `--filter` keeps, in order, runs nothing and exits with 0; with
`--json` it prints one object, `{"tests":[{"kind":"test","name":N,"file":F,"line":L},...]}`, where
`line` is the line of `test`. `--list` with `--props` is a usage error ("--list cannot go with
--props").

```console
$ drics test clock.drc --clock 2026-12-23T09:30:00Z --filter again
1 passed, 0 failed, 1 filtered out
$ drics test clock.drc --list
test the clock starts where told
test and again in each test
$ drics test clock.drc --list --props
error: --list cannot go with --props
...
```

[tool.test.isolated]
Since 0.9.22 every test runs on an interpreter of its own: the seed of `Random` (1 or `--seed`), the
fake clock of `--clock`, the answers of `--fakes`, the handle numbers and the collected output
start afresh for each test. Before 0.9.22, `--clock` went on from where the previous test's
`time.sleep` left it; now each test starts at the given instant. A test's result does not depend on
which other tests run, or in what order.

```console
$ drics test clock.drc --clock 2026-12-23T09:30:00Z --verbose
test the clock starts where told ... ok
test and again in each test ... ok

2 passed, 0 failed
```

Both tests sleep two seconds and expect the same instant: each starts its own clock at the
`--clock` instant.

[tool.test.parallel]
Since 0.9.22 the tests of a run are run on several threads at once: `-j N` (or `-jN`) threads, by
default one for each CPU the process may use and at most one per test. `N` must be a whole number
from 1 ("-j needs a whole number from 1, not `X`", a usage error); `-j 1` runs the tests one after
another on one thread. The results are printed in the order the tests are written, each as soon as
it and those before it are done, so the output (standard output, and the order of what goes to
standard error) is the same for every `N`. Doc tests ([tool.doc.test]) run the same way. `drics
mcp` runs its tests with `-j 1`.

```console
$ drics test clock.drc --clock 2026-12-23T09:30:00Z -j 1 --verbose
test the clock starts where told ... ok
test and again in each test ... ok

2 passed, 0 failed
$ drics test clock.drc -j 0
error: -j needs a whole number from 1, not `0`
...
```

[tool.test.coverage]
`drics test FILE --coverage` also counts which statements ran, and prints a summary after the
totals. The units are the **statements** of the bodies of the program's own functions and of the
function literals inside them, at any depth, and each `match` arm whose body is not a block (an arm
the parser adds, as for `if let` without `else`, is not one). The functions of `std` modules, the
functions `derive.rs` writes, `test` blocks and contracts are not counted. A function is listed
under the file that holds it, in source order, by its name as written, with the line of its
declaration:

```
coverage (statements, run on the tree-walker): COVERED of TOTAL (P%)
  FILE: COVERED of TOTAL (P%)
    NAME (line L): COVERED of TOTAL (P%)[, not run: line L | lines L1, L2, ...]
```

`P` has one decimal; with no statements it is `100.0%`. Only the runs of `test` blocks count, not
`--props`. Coverage is counted by the tree-walker ([tool.engine]): with `--coverage` every function
runs on it, whatever `DRICS_ENGINE` says, so the counts are the same on every setting and for every
`-j`. With `--json`, instead of the text, the last line of standard output is one object:
`{"coverage":{"unit":"statement","engine":"tree","statements":T,"covered":C,"files":[{"file":F,
"statements":T,"covered":C,"functions":[{"name":N,"line":L,"calls":K,"statements":T,"covered":C,
"missed_lines":[...]}]}]}}`, where `calls` is how many times the function was called.

<!-- ref: as=sign.drc -->
```drics
fn sign(n: Int) -> Int {
    if n < 0 {
        return -1
    }
    1
}

test "positive" {
    expect sign(5) == 1
}
```

```console
$ drics test sign.drc --coverage
1 passed, 0 failed

coverage (statements, run on the tree-walker): 2 of 3 (66.7%)
  sign.drc: 2 of 3 (66.7%)
    sign (line 1): 2 of 3 (66.7%), not run: line 3
```

[tool.test.lcov]
`--coverage-out FILE` (which implies `--coverage`) also writes the counts to `FILE` in the `lcov`
tracefile format, and prints `wrote the lcov coverage of N file(s) to FILE` to standard error. For
each file: `TN:`, `SF:FILE`, a `FN:LINE,NAME` for each function, then a `FNDA:CALLS,NAME` for each,
`FNF` (functions) and `FNH` (functions called), a `DA:LINE,COUNT` for each line that has a
statement, where `COUNT` is the most times a statement on that line ran, `LF` (lines) and `LH`
(lines run), and `end_of_record`. If the file cannot be written, the command exits with 2.

```console
$ drics test sign.drc --coverage-out sign.info
1 passed, 0 failed

coverage (statements, run on the tree-walker): 2 of 3 (66.7%)
  sign.drc: 2 of 3 (66.7%)
    sign (line 1): 2 of 3 (66.7%), not run: line 3
wrote the lcov coverage of 1 file(s) to sign.info
```

<!-- ref: matches=sign.info -->
```text
TN:
SF:sign.drc
FN:1,sign
FNDA:1,sign
FNF:1
FNH:1
DA:2,1
DA:3,0
DA:5,1
LF:3
LH:2
end_of_record
```

## 12.15 `drics doc` and doc tests (0.9.22)

[tool.doc.comments]
A **doc comment** is a run of lines that start with `///` (after spaces), directly above the line
where a top-level `fn`, `type` or `enum` starts, with no blank line between; a line that starts with
`////` is a plain comment and ends it. `//!` lines from the first line of a file document the
module. Each line's text is what follows `///` or `//!`, less one space. For the lexer, the checker,
the engines and `drics fmt`, doc comments are ordinary comments ([lex.comment]). The text is
Markdown: `drics doc` reads paragraphs, `- ` lists, `` `code` `` spans and fenced code blocks.

<!-- ref: as=stats.drc -->
```drics
//! Small statistics.

/// The mean of `xs`, rounded down.
///
/// ```drics
/// expect stats.mean([1, 2, 3]) == 2
/// ```
pub fn mean(xs: List<Int>) -> Int
    requires xs.len() > 0
{
    xs.fold(0, fn(a: Int, b: Int) -> Int { a + b }) / xs.len()
}

fn helper() -> Int {
    0
}
```

`//!` documents the module `stats` and `///` the function `mean`; `helper` has no doc comment and is
not `pub`.

[tool.doc]
`drics doc TARGET... [--format html|md] [-o DIR]` documents each TARGET: an entry file (and, for a
program of several modules, every module of the program, each with its module path as name; one
file alone is named by its stem), `std` (every standard module) or `std.NAME`. An entry file must
check: its diagnostics are printed, and with an error nothing is written, `error: FILE does not
check, so it was not documented` is printed and the status is 1. It writes to `DIR` (default `doc`,
created if needed) one page per module, `MODULE.html` (or `.md` with `--format md`), and
`index.html` (`index.md`), a table of the modules with the first paragraph of each module's doc
comment. It prints `drics doc: M module(s), I item(s): wrote F file(s) to DIR` to standard error.
`--format` other than `html` or `md` is a usage error, and so is `--json`.

```console
$ drics doc stats.drc --format md -o api
drics doc: 1 module(s), 1 item(s): wrote 2 file(s) to api
```

<!-- ref: matches=api/index.md -->
```text
# API documentation

| Module | Summary |
|---|---|
| [`stats`](stats.md) | Small statistics. |
```

[tool.doc.page]
A module's page has its doc comment, its file, a list of contents, and then, for each `pub` item
in source order, its kind and name, its declaration, and its doc comment. A function's declaration
is `pub fn NAME<T: B>(P: T, ...) -> R uses E, ...`, then each `requires` and each `ensures` on a
line of its own; then `Effects: pure` or the declared effects, the number of contracts if any, and
the line. A record shows its fields and an enum its variants. Items that are not `pub` are left
out. The HTML is self-contained static HTML5: no scripts, a small inline style sheet, and all text
escaped, so it reads the same without the style sheet. The output depends only on the source: no
date and no version.

Tested by `doc_writes_html_and_markdown_of_pub_items_with_effects_and_contracts` (tests/doc.rs).

[tool.doc.test]
`drics test TARGET --doc` runs the **doc tests** of TARGET's modules instead of its `test` blocks.
Each fenced block whose info string starts with `drics` is one doc test, named `doc MODULE.ITEM`
(`doc MODULE` in the module's own doc comment), with ` #K` added for the K-th block of a comment
after the first. Its program imports the documented module (`import MODULE` is added unless a line
of the block imports it): a block with a line that starts with `fn `, `pub `, `test `, `type ` or
`enum ` is the whole file; any other block is the body of one test, after the block's `import`
lines, and if the checker reports E003 for that test, it is checked again with `uses` for the
effects E003 names. A block tagged `drics no-run` is only checked. A doc test passes when its
program has no error and every test of it passes, run as [tool.test] runs tests (hermetic, `Random`
seeded with 1, `Net` and `Proc` denied); otherwise it fails with its diagnostics. Its code keeps its
lines in the documented file, and its diagnostics name that file; when the block starts too near
the top of the file to make room above it, the file is shown as `FILE (doc test at line L)` with the
doc test's own lines. The output is as for tests, with `doc NAME ... ok` and `doc NAME ... FAILED`
lines and `N passed, M failed`; a target with no doc test prints `TARGET: no doc tests` to standard
error and exits with 0. `--doc` takes only `--filter`, `--list` (each `doc NAME`, or with `--json`
objects with `"kind":"doc"`), `-j`, `--json`, `--verbose` and `--compact`; any other option is a
usage error ("`drics test --doc` does not take X").

```console
$ drics test stats.drc --doc --verbose
doc stats.mean ... ok

1 passed, 0 failed
```

## 12.16 Profiling, debug information and rename (0.9.23)

[tool.profile]
`drics run FILE --profile` runs the program as `drics run` does and, when the run ends (normally, by
`exit(n)`, or with a run-time error, which is printed after it), prints a profile of the calls of the
program's own functions to standard error: a line `profile: N function(s) called, T ms in all
(...)`, a header line `calls  self ms  self %  total ms  function`, and a line for each function
called, sorted by self time, the most first, then by name. **Calls** is the exact number of calls,
the same on every run and on both engines ([tool.engine]); **self time** is the wall-clock time spent
in the function's own body (built-in functions and function literals it runs included), **total
time** the time from the start to the end of its outermost call, so a recursive function's time is
not counted twice; **self %** is the self time against the whole run. Times vary from run to run and
include the profiler's cost. `--profile-out FOLDED` (which implies `--profile`) also writes the
**folded stacks**: one line `main;f;g N` for each call path that was on the stack, in sorted order,
N being the self time in microseconds spent with that path on top; flame-graph tools read this
format. A file that cannot be written is "error: cannot write the profile FILE: WHY", status 2.
Only `drics run` takes these options ("`drics test` does not take --profile").

<!-- ref: as=fib.drc -->
```drics
fn fib(n: Int) -> Int {
    if n < 2 {
        return n
    }
    fib(n - 1) + fib(n - 2)
}

fn main() uses Io {
    print(fib(10))
}
```

```console
$ drics run fib.drc --profile
55
...
       calls      self ms  self %     total ms  function
...
$ drics test fib.drc --profile
error: `drics test` does not take --profile
...
```

[tool.build.debug]
`drics build FILE -g` puts a `#line N "FILE"` directive (C11 6.10.4) before every line of C made
from an instruction, at the line of the expression it was made from, and before each function, at
the function's line, and passes `-g` and `-fdebug-prefix-map=DIR=.` (DIR the working directory) to
the C compiler, leaving out the linker's `-S`. The binary's DWARF line table then names the `.drc`
files, by the paths the loader shows (the entry as written), and their lines, for gdb, lldb and
perf. The same command in another directory with the same files gives the same bytes. With
`--emit-c`, the `#line` directives are in the C written. Without `-g`, the C and the binary are as
in 0.9.22. With or without `-g`, a native run-time error (an R-code) names its file, line and
column, as on the VM.

Tested by `native_build_with_g_maps_machine_code_to_drc_lines_reproducibly` (tests/tooling.rs).

[tool.build.wasi]
Since 0.9.29, `drics build FILE --target wasi` builds a WebAssembly module for WASI 0.1
(`wasm32-wasip1`), written to `FILE.wasm` unless `-o` names another file, from the same C as a
native build (RFC 0010, Section 1.5, route 1). The C compiler is `DRICS_WASI_CC` when set (a
command that compiles C for WASI, such as clang with a WASI sysroot), else `zig cc -target
wasm32-wasi`; with neither it is E650, "`drics build --target wasi` needs a C compiler for
WebAssembly", with the fix "install zig". The module links `libdrics_rt_wasi.a`, the run-time
library built for `wasm32-wasip1` and carried inside `drics` like the native one; a `drics` built
without that Rust target has none, which is E654. `--target native` is the default; another
target is an error that names the two. `-g` is not supported with `--target wasi`.

The module runs `main` on its own stack of 64 MiB, the smallest stack native code gives it, with
no thread. A contract that fails while it is being checked is reported as the contract's own
(R001, R002) through `setjmp` and `longjmp`, which the module runs as WebAssembly exceptions
(the standard `exnref` form), so an engine needs exception handling: `wasmtime run -W
exceptions=y FILE.wasm`, or node 26's `node:wasi`. What the program prints, on stdout and stderr,
and its exit code are those of `drics run`, run-time errors included.

Tested by tests/wasm.rs, and by the native fuzzer with `DRICS_FUZZ_WASM=1`, which builds every
random program for WASI too and compares it with the VM.

[tool.lsp.rename]
The language server answers `textDocument/references`, `textDocument/prepareRename` and
`textDocument/rename` for local variables, parameters, functions, types, enums, variants and record
fields. It loads the program of the buffer, and the program of every other `.drc` file under the
root (the folder of the nearest `drics.toml`, else the buffer's folder, at most 200 files, not in
`target` or hidden folders), and keeps those that hold the definition; a word is a reference when
the lookup of go to definition finds that definition from it. A rename returns one `WorkspaceEdit`;
a shorthand field `R { a }` becomes `R { b: a }` or `R { a: b }`. It is refused with error -32803
(RequestFailed) and a message for: a keyword, or a new name that is not one name; a change of the
case of the first letter; a name taken by an item, an import, a built-in function or name of the
module, or a field of the record; a variable of the same function, or a variable that would hide the
renamed item where it is used; a built-in, a standard-library item, a module or an item outside the
root; a use that could be a field of two records; a file that does not parse; and a renamed program
with an error the program did not have. The same name gives an empty edit.

Tested by `lsp_renames_locals_parameters_variants_and_shorthand_fields` and
`lsp_refuses_renames_that_collide_shadow_or_touch_std_builtins_and_keywords` (tests/lsp.rs).

## 12.17 Completion and editions (0.9.25)

[tool.lsp.completion]
The language server answers `textDocument/completion` (advertised as `completionProvider`, with the
trigger character `.`) with a `CompletionList` whose `isIncomplete` is false. The items are the
names that start with the word before the cursor (case ignored), each once, in the server's order,
which each item's `sortText` (`0000`, `0001`, ...) keeps: the locals first. What is in scope and its
type are the type checker's: a copy of the buffer gets the hole `?lsp_probe` in place of the
cursor's line, and its E031 ([tool.hole.json]) gives the variables and parameters with their types
and the effects allowed there. If that copy does not parse, the buffer is cut at the cursor's line
and its open brackets closed; if that does not parse either, the locals come from the tokens of the
declaration before the cursor (the parameters, `let` and `for` names, with a written type or the
type of a literal), and the records and enums from the buffer's `type` and `enum` declarations
alone. So a syntax error after the cursor does not stop completion. By where the cursor is:

| After | The items |
|---|---|
| `m.`, for an imported module `m` | its `pub` functions, types, enums and variants; a function's `detail` is its signature with its `uses`, and its `documentation` (Markdown) its `///` comment |
| `v.`, `v.f.`, `"text".` | the fields of the record type of the value, then the built-in methods of its type, each with its signature as `detail`, such as `Str.strip_prefix(Str) -> Option<Str>` |
| a call, an index or parentheses: `xs.get(0).`, `rows[1].`, `name.trim().`, `(a + b).` | the same, for the type the checker gives the receiver: the copy of the buffer binds it, `let lsp_probe_recv = xs.get(0)`, just before the probe hole. When the receiver does not check, the list is empty |
| `uses`, or `uses A, ` | the effect labels not named yet, with what each means |
| `->`, `let x: `, or `:` outside a body | the program's records and enums, the imported modules, the built-in types |
| anything else, in a body | the variables and parameters (kind 6, `detail` their type), the module's functions, types, enums and variants, the imported modules, the built-in functions, then the keywords of a statement |
| anything else, outside a body | the module's items, then the keywords of a declaration |

A function, or a built-in function, whose effects are not allowed at the cursor comes after the
others, with `labelDetails.description` "needs `uses Net`". Inside a string or a comment the list
is empty. Nothing runs and nothing is written.

Tested by `lsp_advertises_completion_with_a_dot_trigger`,
`lsp_completes_locals_first_then_items_builtins_and_keywords`,
`lsp_completes_record_fields_and_the_methods_of_the_receivers_type`,
`lsp_completes_the_pub_members_of_std_and_program_modules_with_docs`,
`lsp_completes_with_a_syntax_error_after_the_cursor`,
`lsp_completes_from_the_tokens_when_nothing_parses`,
`lsp_completes_effect_labels_after_uses_and_types_after_a_colon`,
`lsp_completion_lists_functions_whose_effects_are_not_allowed_last` and
`lsp_completes_after_a_call_or_an_index_from_the_type_the_checker_gives` (tests/lsp.rs).

[tool.lsp.completion.hole]
*Pending Hardik's approval (docs/APPROVALS.md).* With the cursor in a typed hole (`?name`, at its
end or inside it), the list starts with the hole's own E031 `suggestions`, in E031's order (kind 6
for a name, 3 for a call; `detail` "Int, for `?name`"). Then come the names in scope whose type is
the hole's expected type (E031's `match: "exact"`), and then the list of a body. The scope is that
hole's, not a probe's. Every item has a `textEdit` that replaces the whole hole, `?` included, and
`filterText` `?name`, so the hole's name does not filter the list. When the buffer does not check
as far as the hole, the list is that of a body, still replacing the hole. Since 0.9.25. Tested by
`lsp_completion_at_a_hole_puts_its_suggestions_first_and_replaces_the_hole` (tests/lsp.rs).

[tool.edition.manifest]
*Pending Hardik's approval (docs/APPROVALS.md).* `[package]` in `drics.toml` may name the package's
edition, `edition = "2026"` (COMPATIBILITY.md §4.3). Without it the package is on the first
edition, 2026, as is a lone file. The editions are 2026. Another value is E612 "drics.toml: unknown
edition `YEAR`; the editions are 2026", with the fix "write `edition = "2026"`", and a value that
is not a string is E612 too. The edition changes nothing else yet: there is one.

Tested by `drics_toml_takes_a_known_edition_and_names_the_editions_for_another` (tests/fix.rs).

[tool.fix.edition]
*Pending Hardik's approval (docs/APPROVALS.md).* `drics fix FILE --edition YEAR` migrates the
program of FILE (every module of its package, not the standard library) from the package's edition
to YEAR: it runs, in order, the migration of each edition after the package's up to YEAR, and
writes each file that changed and, when YEAR is not the package's edition, `edition = "YEAR"` in
`drics.toml` (replacing the value, or added after `[package]`). It takes `--dry-run` and `--check`
as [tool.fix.dry-run] and [tool.fix.check] say (the headers are `--- FILE` and `+++ FILE (edition
YEAR)`); with any other option it is a usage error ("`drics fix --edition` does not take --code").
It prints, to standard error, `FILE: already on edition YEAR; nothing to migrate` when the package
is on YEAR, `FILE: edition FROM to YEAR: nothing to change` when no migration changes anything, or
one line `migrated K x ID` per migration that did and `FILE: now on edition YEAR (from FROM; N
file(s) changed)`, and exits with 0. With `--check` and a change, it prints `FILE: the migration
from edition FROM to YEAR would change N file(s)` and exits with 1. An unknown YEAR ("error: unknown
edition `YEAR`; the editions are 2026"), a manifest on an unknown edition, and going back to an
older edition are errors, with status 2. There is one edition, 2026, and no migration, so on every
program `drics fix FILE --edition 2026` changes nothing:

<!-- ref: as=edition.drc -->
```drics
fn twice(n: Int) -> Int {
    n * 2
}
```

```console
$ drics fix edition.drc --edition 2026 --check
edition.drc: already on edition 2026; nothing to migrate
$ drics fix edition.drc --edition 2030
error: unknown edition `2030`; the editions are 2026
```

The machinery is proved with a second edition, 2099, and its migration, that exist only in the unit
tests of `src/fix.rs`. Tested by `fix_edition_2026_is_a_clean_no_op_on_a_lone_file_and_on_a_package`,
`fix_edition_refuses_an_unknown_edition_and_the_flags_of_plain_fix` (tests/fix.rs),
`edition_migrations_run_in_order_and_leave_strings_and_comments`,
`edition_migrations_refuse_unknown_editions_and_going_back`,
`fix_edition_rewrites_a_package_and_its_drics_toml_and_check_changes_nothing`,
`fix_edition_on_a_lone_file_migrates_it_from_the_first_edition` and
`with_edition_replaces_the_value_or_adds_the_key` (src/fix.rs).
