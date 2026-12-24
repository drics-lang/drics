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

Anything that needs a real choice (which of two equally close names you meant, what a missing
`match` arm should do) gets advice in the `fix` line, but no edit.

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
- go to definition, across modules.

It is safe to open a folder you do not trust: the server never runs program code, never writes a
file and never uses the network. Completion, references and rename are not there yet.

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
