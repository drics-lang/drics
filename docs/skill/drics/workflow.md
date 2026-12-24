# The Drics workflow, command by command

Every command is part of the one `drics` binary and uses the same checker, so the editor, CI and
an agent never disagree about what is an error. The transcripts below are run by
`python3 -I docs/reference/check_reference.py docs/skill/drics/*.md`, in order, in one directory.

## 1. Check, with JSON

<!-- ref: as=rough.drc -->
```drics
fn count(words: List<Str>) -> Int {
    let n = 0
    for w in words {
        if w.len() > 0 && w != "-" { // error: L007
            n += 1
        }
    }
    n
}

fn main() {
    print(count(["a", "-", "b"]))
}

test "count" {
    expect count(["a", ""]) == 1
}
```

`drics check FILE --json` prints one JSON object on stdout and exits with 1 if there is an error.
Each diagnostic has `severity`, `code`, `message`, `file`, `line`, `column`, `fix` (advice in
words) and `edit` (null, or exact replacements). A lexing or parsing error stops the check at the
first one, so fix it and check again:

```console
$ drics check rough.drc --json
{"diagnostics":[{"severity":"error","code":"L007","message":"Drics uses `and`, not `&&`","file":"rough.drc","line":4,"column":24,"fix":"replace `&&` with `and`","notes":[],"edit":{"fix_id":"and-operator","edits":[{"line":4,"column":24,"end_line":4,"end_column":26,"replacement":"and"}]}}]}
```

## 2. Fix

`drics fix FILE` applies every certain edit, round after round (one fix can uncover the next),
keeps a round only if it lowers the number of errors, and checks again:

```console
$ drics fix rough.drc
fixed 1 x L007 (and-operator)
fixed 1 x E004 (let-mut)
fixed 1 x E003 (add-uses)
rough.drc: ok (3 fix(es) applied)
```

| Command | Does |
|---|---|
| `drics fix FILE --dry-run` | print the diff, change nothing |
| `drics fix FILE --check` | exit 1 if there is anything to fix (for CI) |
| `drics fix FILE --code E004` | only the fixes for one code |
| `drics fix FILE --likely` | also change another module's `pub` signature |
| `drics fix FILE --edition 2026` | migrate the package to an edition (there is one, so a no-op) |

What needs a choice (which of two close names, what a missing `match` arm does) has advice in
`fix` and no edit: do it by hand.

## 3. Holes

When you do not know what fits, write `?name` and check. E031 lists the type, the effects allowed
there and the names that fit, best first:

<!-- ref: as=hole.drc -->
```drics
fn label(name: Str, cents: Int) -> Str {
    let price = cents.to_str()
    ?which // error: E031
}
```

```console
$ drics check hole.drc
error[E031]: hole `?which` needs a value of type `Str`
 --> hole.drc:3:5
  |
3 |     ?which // error: E031
  |     ^
  = note: effects allowed here: none (this code is pure)
  = note: in scope, best fit first: `price: Str`, `name: Str`, `cents: Int`
  = note: a program with a hole does not run
  = fix: fill it with one of `price`, `name`

```

## 4. Test

`drics test FILE` checks, then runs every `test` block, in parallel, and prints the failures and
the totals. `--filter TEXT` runs the tests whose name has TEXT in it; `--verbose` lists each one;
`--props` also tries every contract on generated inputs; `--coverage` lists what no test ran.

```console
$ drics test rough.drc
1 passed, 0 failed
```

## 5. Grant only what is needed, then run

`drics capabilities FILE` lists the effects `main` and each test need, with the call path:

```console
$ drics capabilities rough.drc
main: Io
  Io     main → print (line 12)
test "count": nothing
```

`--allow` grants only those; a run that needs more is refused before anything runs (E440):

```console
$ drics run rough.drc --allow Io
2
$ drics run rough.drc --allow File
error[E440]: this program needs `Io`, which this run does not grant
  --> rough.drc:12:5
   |
12 |     print(count(["a", "-", "b"]))
   |     ^
   = note: `Io` is used by: main → print (line 12)
   = note: granted: File
   = fix: re-run with `--allow File,Io`, or remove the call to `print` at line 12

```

A grant can be narrowed: `File:./data`, `Env:PORT`, `Net:api.example.com`, `Proc:git`.
`drics run FILE --record t.json` writes every effect to a trace; `drics replay FILE t.json
--check` runs it again offline, and `drics test FILE --fakes t.json` answers the tests' `Net` and
`Proc` from it.

## 6. Format

`drics fmt FILE` writes the one layout; `drics fmt --check DIR` exits 1 if a file would change.

## For an agent: MCP and the editor

- `drics mcp --root DIR` serves `check`, `holes`, `capabilities`, `explain`, `lookup`, `fix`,
  `fmt`, `test`, `run`, `replay` and `prove` over MCP, in a sandbox, read-only unless `--write`.
- `drics lsp` gives an editor the diagnostics, quick fixes, hover with effects, go to definition,
  rename and completion (locals first; after `json.`, the module's `pub` items with their
  signatures and docs).
