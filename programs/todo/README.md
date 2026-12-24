# todo: a to-do list in Drics

A real program for gate G0 ([docs/gates/G0.md](../../docs/gates/G0.md)). It keeps tasks in a text
file, validates the file on every load, and applies one command per run. Everything except `run`
and `main` is pure; only those two `uses File` (and `main` also `Env, Io`).

The prototype has no command-line arguments or stdin, so the command comes from the environment:

| Variable | Meaning |
|---|---|
| `TODO_CMD` | `add`, `list`, `done`, `remove`, `edit`, `stats` or `clear-done` (default `list`) |
| `TODO_ARG` | the command's argument |
| `TODO_FILE` | the data file (default `todo.txt` in the current directory) |

`TODO_ARG` by command:

- `add`: a title with optional `+tag`, `!high|medium|low` and `@YYYY-MM-DD` words, in any order.
- `edit`: an id, then any of: new title words, `+tag`, `-tag`, `!priority`, `@date`, `@none`.
- `done`, `remove`: an id (`3` or `#3`).
- `list`: filters `status:open|done`, `tag:NAME`, `priority:high|medium|low`, combined with AND.
  The list is sorted by priority, then due date (none last), then id.

## File format

```
# id|status|priority|due|tags|title
1|open|high|2026-12-24|shop,home|buy milk \p eggs
```

Six `|`-separated fields. `due` is a real calendar date or `-`. Tags are comma-separated lowercase
letters, digits, `-` and `_`. In the title `\\` is a backslash, `\p` is `|` and `\n` a line break.
Blank lines and `#` lines are ignored. A bad line is reported with its line number and skipped,
but kept on save (at the end of the file), and its id is never reused, so fixing it later loses
nothing.

## Example runs

[sample.txt](sample.txt) has two bad lines on purpose.

```sh
cargo build --release
cp programs/todo/sample.txt todo.txt
TODO_CMD=list target/release/drics run programs/todo/todo.drc
```
```
warning: todo.txt line 7: unknown priority `urgent` (expected high, medium or low)
warning: todo.txt line 8: bad date `2026-02-30`: day 30 is not 01-28
#4   [ ] high   review pull request #42  due 2026-12-23  +work
#1   [ ] high   buy milk | eggs  due 2026-12-24  +shop +home
#2   [x] medium send the report  +work
#5   [ ] medium call mum
#3   [ ] low    fix the shelf  due 2027-01-15  +home
```

The other commands (the warnings are left out below):

```
$ TODO_CMD=list TODO_ARG="tag:home status:open" target/release/drics run programs/todo/todo.drc
#1   [ ] high   buy milk | eggs  due 2026-12-24  +shop +home
#3   [ ] low    fix the shelf  due 2027-01-15  +home

$ TODO_CMD=add TODO_ARG="water the plants +home !low @2026-12-28" target/release/drics run programs/todo/todo.drc
added #8: water the plants

$ TODO_CMD=done TODO_ARG=4 target/release/drics run programs/todo/todo.drc
done #4: review pull request #42

$ TODO_CMD=edit TODO_ARG="3 fix the kitchen shelf !high -home +diy @none" target/release/drics run programs/todo/todo.drc
edited #3   [ ] high   fix the kitchen shelf  +diy

$ TODO_CMD=stats target/release/drics run programs/todo/todo.drc
6 task(s): 4 open, 2 done
  open high   2
  open medium 1
  open low    1
  +diy        1
  +home       2
  +shop       1
  +work       2
  next due: #1 buy milk | eggs on 2026-12-24

$ TODO_CMD=clear-done target/release/drics run programs/todo/todo.drc
cleared 2 done task(s)

$ TODO_CMD=done TODO_ARG=99 target/release/drics run programs/todo/todo.drc
error: there is no task #99

$ TODO_CMD=add TODO_ARG="x @2026-13-01" target/release/drics run programs/todo/todo.drc
error: bad date `2026-13-01`: month 13 is not 01-12
```

The new task is `#8`, not `#6`: the bad lines use ids 6 and 7, so those ids stay reserved.

Errors are printed as `error: ...` lines on stdout, and the exit code is always 0, because the
prototype has no stderr and no way to set an exit code.

## Tests

```sh
target/release/drics check programs/todo/todo.drc
target/release/drics test  programs/todo/todo.drc
```

17 tests cover line parsing and every error message, calendar dates, escaping and file round
trips, every command on in-memory data, the command errors, the id invariants across a sequence of
commands, and one test of the outer layer against a real file (`/tmp/drics-todo-test.txt`).
