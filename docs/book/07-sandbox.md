# 7. The sandbox and grants

Chapter 6 showed that every effect is in the signatures. This chapter shows what that buys you:
you can run a program, yours or someone else's, with only the effects you choose to grant.

## What does this program need?

Here is a small tool. It reads a file named on the command line, greets with an environment
variable, and writes a copy:

<!-- book: as=data/in.txt -->
```text
hello
```

<!-- book: as=tool.drc -->
```drics
fn main() -> Result<Unit, Str> uses Io, File, Env {
    let name = args().first().unwrap_or("data/in.txt")
    let text = read_file(name)?
    print("${text.trim()}, ${env_var("GREETING").unwrap_or("friend")}")
    write_file("data/out.txt", text)?
    Ok(())
}
```

Before running it, ask Drics what it needs:

```console
$ drics capabilities tool.drc
main: Env, File, Io
  Env    main → args (line 2)
  File   main → read_file (line 3)
         reading and writing: the narrowest grant is `File.read:PATH,File.write:PATH`
  Io     main → print (line 4)
```

Each effect comes with the call path that leads to it. `--json` gives the same for tools.

## `--allow`

`--allow` lists the effects this run may use. Without `--allow`, a program may use every effect
`main` declares, so nothing changes for your own programs. With it, Drics checks *before the
program starts* that everything it might do is granted:

```console
$ drics run tool.drc --allow Io
error[E440]: this program needs `Env`, which this run does not grant
 --> tool.drc:2:16
  |
2 |     let name = args().first().unwrap_or("data/in.txt")
  |                ^
  = note: `Env` is used by: main → args (line 2)
  = note: granted: Io
  = fix: re-run with `--allow Io,Env`, or remove the call to `args` at line 2

error[E440]: this program needs `File`, which this run does not grant
 --> tool.drc:3:16
  |
3 |     let text = read_file(name)?
  |                ^
  = note: `File` is used by: main → read_file (line 3)
  = note: granted: Io
  = fix: re-run with `--allow Io,File`, or remove the call to `read_file` at line 3
```

Nothing ran: not one line of `main`. That is the point. A program cannot do half its work and
then fail on a permission it never had.

## Narrow grants

Most effects can be narrowed to what the program really needs:

| Grant | Allows |
|---|---|
| `Io` | the terminal (cannot be narrowed) |
| `File` | every file |
| `File:./data` | reading and writing inside `./data` only |
| `File.read:./docs` | only reading, inside `./docs` |
| `File.write:./out` | only writing, inside `./out` |
| `Env` | every environment variable, `args()` and `cwd()` |
| `Env:GREETING` | only the variable `GREETING` (and `args()`; not `cwd()`) |
| `Clock`, `Random` | the clock, random numbers (cannot be narrowed) |

Grants add up: `--allow Io,File:./a,File:./b,Env:PORT`. Paths are compared after resolving `..`
and symbolic links, by whole parts, so `File:./data` does not grant `./database`.

With the right grants, the tool runs:

```console
$ GREETING=Ada drics run tool.drc --allow Io,File:./data,Env:GREETING
hello, Ada
```

## What each denial looks like

**A literal path outside the grant** is caught before the run (E442). Here the tool may only read
`./data`, but it writes `data/out.txt`:

```console
$ drics run tool.drc --allow Io,File.read:./data,Env:GREETING
error[E442]: the path `data/out.txt` at line 5 is outside the granted `File` paths `File.read:./data` (writing)
 --> tool.drc:5:16
  |
5 |     write_file("data/out.txt", text)?
  |                ^
  = note: `write_file` would be denied at run time (R015)
  = fix: change the path, or grant it with `--allow File.write:data/out.txt`
```

**A path computed at run time** cannot be checked in advance, so the built-in refuses it when it
is called, and the program stops with R015. It is not an `Err` the program could ignore:

```console
$ drics run tool.drc /etc/hostname --allow Io,File:./data,Env
error[R015]: `read_file` was denied: `/etc/hostname` is outside the granted paths `./data`
 --> tool.drc:3:16
  |
3 |     let text = read_file(name)?
  |                ^
  = fix: change the path, or grant it with `--allow File:/etc/hostname`
```

**An environment variable that was not granted** stops the run the same way:

```console
$ GREETING=Ada drics run tool.drc --allow Io,File:./data,Env:HOME
error[R015]: `env_var` was denied: `GREETING` is not one of the granted keys `HOME`
 --> tool.drc:4:30
  |
4 |     print("${text.trim()}, ${env_var("GREETING").unwrap_or("friend")}")
  |                              ^
  = fix: grant it with `--allow Env:GREETING`
```

**A misspelled grant** is an error of its own, with a suggestion:

```console
$ drics run tool.drc --allow Io,Fiel
error[E444]: the sandbox policy has an unknown key or effect `Fiel`
 --> the --allow option
  = fix: did you mean `File`?
```

## Random numbers

`Random` is an effect like the others, so a pure function can never draw a random number.
`--seed N` makes the draws repeat, which is handy for debugging (and is never used for secrets):

<!-- book: as=dice.drc -->
```drics
import std.random

fn main() uses Io, Random {
    print(random.int(1, 7))
}
```

```console
$ drics run dice.drc --allow Io
error[E440]: this program needs `Random`, which this run does not grant
 --> dice.drc:4:11
  |
4 |     print(random.int(1, 7))
  |           ^
  = note: `Random` is used by: main → random.int (line 4)
  = note: granted: Io
  = fix: re-run with `--allow Io,Random`, or remove the call to `random.int` at line 4
$ drics run dice.drc --allow Io,Random --seed 3
Random is seeded (--seed 3): not for secrets
5
```

## Tests run in the sandbox too

`drics test --allow ...` checks each test against the grant, and a test declares its effects with
`uses`, like a function: `test "reads the fixture" uses File { ... }`.

## What the sandbox is, and is not

`--allow` enforces the language's own rules: a Drics program can only touch the world through
built-ins, and the sandbox controls every one of them. It is not an operating-system sandbox. For
code that may be hostile, run it inside a container or VM as well. `drics mcp` (chapter 12) adds
OS-level isolation where it can.
