# 12. Tools

Everything in this chapter is part of the one `drics` binary, and uses the same checker as
`drics check`, so your editor, your CI and your AI agent never disagree about what is an error.

## `drics fix`

Many diagnostics carry an exact, mechanical edit. `drics fix` applies them, checks again, and
repeats until nothing changes. It never makes a file worse: a fix that does not reduce the number
of problems is dropped.

<!-- book: as=rough.drc -->
```drics
fn main() {
    let names = ["b", "a"]
    names.push("c")
    if names.len() > 1 && true { // error: L007
        print(nmes.len())
    }
}
```

`drics check` stops at the first kind of problem here (`&&` is a lexing error, L007), but
`drics fix` keeps going round by round. `--dry-run` shows the whole change without making it:

```console
$ drics fix rough.drc --dry-run
--- rough.drc
+++ rough.drc (fixed)
@@ -1,7 +1,7 @@
-fn main() {
-    let names = ["b", "a"]
+fn main() uses Io {
+    let mut names = ["b", "a"]
     names.push("c")
-    if names.len() > 1 && true { // error: L007
-        print(nmes.len())
+    if names.len() > 1 and true { // error: L007
+        print(names.len())
     }
 }
rough.drc: 4 fix(es) would be applied
```

Four fixes: `&&` to `and`, `let` to `let mut`, the missing `uses Io`, and the typo `nmes` to
`names`. Other forms:

| Command | Does |
|---|---|
| `drics fix FILE` | apply every safe fix |
| `drics fix FILE --check` | exit 1 if there is anything to fix (for CI) |
| `drics fix FILE --code E004` | only the fixes for one code |
| `drics fix FILE --likely` | also change other modules' `pub` signatures |
| `drics fix FILE --edition 2026` | migrate the package to an edition (0.9.25) |

Anything that needs a real choice (which of two equally close names you meant, what a missing
`match` arm should do) gets advice in the `fix` line, but no edit.

### Editions

An *edition* is a named set of changes that would break old code, such as a new keyword. A package
names its edition in `drics.toml`, as `edition = "2026"` under `[package]`; without it, and for a
lone file, it is on the first edition, 2026. `drics fix --edition YEAR` runs each edition's
migration, from the package's edition up to YEAR, rewrites the files, and updates `drics.toml`.
Drics has one edition so far, so today it has nothing to do:

```console
$ drics fix rough.drc --edition 2026 --check
rough.drc: already on edition 2026; nothing to migrate
```

When a second edition comes, it will be a warning in the old one first, for at least two releases,
and `drics fix --edition` will rewrite your code for you (the policy is in COMPATIBILITY.md §4,
still waiting for approval).

## `--json` diagnostics

`drics check --json` prints the same diagnostics as one JSON object, for editors, CI
and AI agents:

<!-- book: as=mut.drc -->
```drics
fn count() -> Int {
    let n = 0
    n += 1 // error: E004
    n
}
```

```console
$ drics check mut.drc --json
{"diagnostics":[{"severity":"error","code":"E004","message":"cannot assign to `n`: it is not mutable","file":"mut.drc","line":3,"column":5,"fix":"declare it with `let mut n = ...`","notes":[],"edit":{"fix_id":"let-mut","edits":[{"line":2,"column":8,"end_line":2,"end_column":8,"replacement":" mut"}]}}]}
```

Each diagnostic has a stable `code`, the place, a `fix` in words, `notes`, and an `edit` that is
`null` or the exact change `drics fix` would make, with a stable `fix_id`. Lines and columns count
from 1. `drics run` and `drics test` take `--json` too. Tools should match on `code` and
`fix_id`, not on the message text, which may be improved between releases.

## Typed holes

Not sure what goes somewhere? Write a **hole**, `?name` (or a bare `_`), and ask the checker:

<!-- book: as=hole.drc -->
```drics
type Order {
    id: Int
    total: Int
}

fn tax(o: Order) -> Int {
    o.total / 10
}

fn label(o: Order) -> Str {
    let n: Int = ?amount // error: E031
    "order ${o.id}: ${n}"
}
```

```console
$ drics check hole.drc
error[E031]: hole `?amount` needs a value of type `Int`
  --> hole.drc:11:18
   |
11 |     let n: Int = ?amount // error: E031
   |                  ^
   = note: effects allowed here: none (this code is pure)
   = note: in scope, best fit first: `o: Order`, `tax: Fn(Order) -> Int`
   = note: a program with a hole does not run
   = fix: fill it with one of `o.id`, `o.total`, `tax(o)`
```

The hole's expected type, the effects allowed at that spot, and the expressions that fit. A
program with a hole never runs.

## `drics lsp`: editors

`drics lsp` is a language server (LSP 3.17) on standard input and output. It gives you, as you
type:

- every diagnostic of `drics check`, across modules, on unsaved buffers;
- quick fixes for every diagnostic with an edit, and "fix all";
- formatting with `drics fmt`;
- hover: a function's signature with its effects and contracts, a variable's inferred type, and
  the call path to each effect;
- completion (0.9.25), on `.` and as you type: the variables in scope first, with their inferred
  types, then your functions and types; after `json.`, the module's `pub` items with their
  signatures, effects and doc comments; after `item.`, the record's fields and the methods of its
  type; after `uses`, the effect labels. A function whose effects you may not use here comes last,
  marked "needs `uses Io`". It keeps working while the code after the cursor is broken;
- go to definition, across modules;
- find references, and rename (0.9.23): a variable, parameter, function, type, enum, variant or
  record field, everywhere it is written in your program's files, `cart.total` in `main.drc` as
  well as `total` in `cart.drc`.

A rename is refused, with the reason in your editor, when it would not mean the same program: the
new name is a keyword, is already taken in the module or the record, would hide another name or be
hidden by one, or changes the first letter's case (`Item` to `item`), or the old name is built in,
in the standard library, or a module. The renamed program is also checked again, and a rename that
would add an error is refused with that error.

It is safe to open a folder you do not trust: the server never runs program code, never writes a
file and never uses the network.

Any editor with a generic LSP client can use it for `*.drc` files. For Neovim 0.11 and later:

```lua
vim.filetype.add({ extension = { drc = "drics" } })
vim.lsp.config("drics", { cmd = { "drics", "lsp" }, filetypes = { "drics" },
                          root_markers = { "drics.toml" } })
vim.lsp.enable("drics")
```

For Helix, in `languages.toml`:

```toml
[language-server.drics]
command = "drics"
args = ["lsp"]

[[language]]
name = "drics"
scope = "source.drics"
file-types = ["drc"]
roots = ["drics.toml"]
comment-token = "//"
language-servers = ["drics"]
```

## `drics run --profile`: where the time goes

<!-- book: as=prof.drc -->
```drics
fn fib(n: Int) -> Int {
    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
}

fn main() uses Io {
    print(fib(10)) // output: 55
}
```

```console
$ drics run prof.drc --profile
55
...
```

`--profile` prints a table to standard error when the run ends: for each of your functions, the
number of calls (exact: `fib` is called 177 times here, on every run), the self time (in its own
body) and the total time (with the functions it calls), the most expensive first. The times are
measured, so they change a little from run to run. `--profile-out prof.folded` also writes the
folded stacks (`main;fib;fib 12`, one line per call path) that flame-graph tools such as
`flamegraph.pl`, inferno and speedscope draw. For a native binary, build it with `drics build -g`
and use `perf`.

## `drics mcp`: AI agents

`drics mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server, so an AI agent
can check, fix, test and run Drics code through structured tools instead of parsing terminal
output. For Claude Code:

```sh
claude mcp add drics -- drics mcp --root .
```

Other MCP clients take the same command, usually as JSON:

```json
{
  "mcpServers": {
    "drics": { "command": "drics", "args": ["mcp", "--root", "/path/to/project"] }
  }
}
```

Give the agent the **skill** in [docs/skill/drics/](../skill/drics/SKILL.md) too: it teaches the
loop (check, fix, format, test, run with grants) and the traps, and points to
[Drics for models](../guide/drics-for-models.md), in a few hundred lines in all.

The tools are `check`, `holes`, `capabilities`, `explain` (an error code's documentation),
`lookup` (the signature and effects of a built-in, or of a function of the program), `fix`,
`fmt`, `test`, `run`, `replay`, and `prove` when z3 is installed.

The server is built for code and prompts that may be hostile:

- **One root.** Every path is resolved, links included, and anything outside the root is refused.
- **Read-only unless `--write`.** Without it, `fix` and `fmt` return diffs, and a program that
  writes files is refused before it starts.
- **Narrow grants.** Runs get `Io` (captured), `File` under the root, and `Random` (always
  seeded). `Env`, `Net` and `Clock` are never granted, even when the agent asks.
- **Limits.** Every run is a child process with an empty environment, a 10-second time limit and
  output limits. On Linux with bubblewrap installed, the child also has no network and sees only
  the root.
- **Output is data.** What a program prints comes back as data, never as part of the tool's
  summary.

## `drics capabilities` and `drics effects`

Covered in chapters 6, 7 and 9: `drics effects` lists the effect labels, and `drics capabilities
FILE` lists what `main`, each test and each module need, and why.

## `drics doc`: API documentation

A comment of lines that start with `///`, just above a `fn`, `type` or `enum`, is its **doc
comment**; `//!` lines at the top of a file document the module. To everything else they are
ordinary comments. The text is Markdown: paragraphs, `- ` lists, `` `code` `` and fenced blocks.

<!-- book: as=money.drc -->
```drics
//! Amounts of money in cents.

/// The total of `prices`, less `percent` off.
///
/// ```drics
/// expect money.total([1000, 500], 10) == 1350
/// ```
pub fn total(prices: List<Int>, percent: Int) -> Int
    requires percent >= 0 and percent <= 100
{
    let sum = prices.sum()
    sum - sum * percent / 100
}

fn unlisted() -> Int {
    0
}
```

`drics doc` writes a page for each module and an index, as static HTML (no JavaScript, and
readable without its small stylesheet), or as Markdown with `--format md`:

```console
$ drics doc money.drc --format md -o api
drics doc: 1 module(s), 1 item(s): wrote 2 file(s) to api
```

A page lists every `pub` item, in the order written: a function with its signature, its effects
(or "pure") and its contracts; a record with its fields; an enum with its variants; then the doc
comment. Private items, like `unlisted`, are left out. The fenced `drics` blocks are doc tests
(chapter 8), run by `drics test money.drc --doc`. Without `-o`, the pages go to `doc/`. Several
files can be given at once, and `std` documents the standard library: its pages are in the
repository's `docs/api/`.
