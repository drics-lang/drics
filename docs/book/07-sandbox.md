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
| `Net` | every host, on every port (but never a private address: chapter 10) |
| `Net:api.example.com` | only that host and its subdomains |
| `Net:api.example.com:443` | only that host and its subdomains, on port 443 |
| `Proc` | every program (warned, W700: a program runs outside the sandbox) |
| `Proc:git` | only the file that `git` names on `PATH` when the run starts |
| `Proc:/usr/bin/git` | only that file |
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

## Running programs

A program that starts another one hands it everything: the child can read any file and reach any
host, whatever the grants say. So starting a program is an effect of its own, `Proc`, and each
program must be granted by name. This one prints an argument that looks like a shell command:

<!-- book: as=echo.drc -->
```drics
import std.proc

fn main() -> Result<Unit, Str> uses Io, Proc {
    let out = proc.run(proc.command("/usr/bin/printf", ["[%s]", "a; rm -rf ~"]))?
    print(out.stdout)
    Ok(())
}
```

```console
$ drics run echo.drc --allow Io,Proc:/usr/bin/printf,File:.
note: `Proc:/usr/bin/printf` runs `/usr/bin/printf`
[a; rm -rf ~]
```

There is no shell, so `a; rm -rf ~` is one argument, printed as it is. The run says which file each
`Proc:` grant runs: `Proc:printf` would look `printf` up on `PATH` once, before the run, and a later
change of `PATH`, or a file named `printf` in the current directory, could not change it. The
working directory of a program must be inside a `File` grant, here `File:.`, since the program
can read and change what is there.

A literal program that is not granted is caught before the run (E702), and the whole of `Proc` is
allowed but warned about (W700):

```console
$ drics run echo.drc --allow Io,Proc:/usr/bin/env,File:.
note: `Proc:/usr/bin/env` runs `/usr/bin/env`
error[E702]: the program `/usr/bin/printf` at line 4 is not one of the granted programs `/usr/bin/env`
 --> echo.drc:4:37
  |
4 |     let out = proc.run(proc.command("/usr/bin/printf", ["[%s]", "a; rm -rf ~"]))?
  |                                     ^
  = note: `proc.run` would be denied at run time (R015)
  = fix: grant it with `--allow Proc:/usr/bin/printf`, or change the call
$ drics run echo.drc --allow Io,Proc,File:.
warning[W700]: `Proc` is granted for every program: the sandbox does not apply inside child processes
 --> the --allow option
  = fix: grant only the programs needed, as in `--allow Proc:git`
[a; rm -rf ~]
```

## Listening

A server lets other programs talk to yours, so listening is granted apart from connecting: `Net`
and `Net:HOST` grants are for connecting only, and `Net.listen:8080` grants listening on port 8080
on loopback, where only programs on the same machine can reach it. Listening anywhere else must
name the address, and that holds even without `--allow`. This server asks for every interface:

<!-- book: as=open.drc -->
```drics
import std.http

fn hello(req: http.Request) -> http.Response {
    http.respond(200, "hello")
}

fn main() -> Result<Unit, Str> uses Net {
    http.serve("0.0.0.0:8080", hello)
}
```

```console
$ drics run open.drc
error[R711]: `http.serve` refused to listen on `0.0.0.0:8080`: it is not a loopback address, and no `Net.listen:` grant names it
 --> open.drc:8:5
  |
8 |     http.serve("0.0.0.0:8080", hello)
  |     ^
  = note: this address listens on every interface of the machine, so anyone who can reach it can talk to this program
  = note: called from: main → http.serve (line 8)
  = fix: listen on `127.0.0.1:8080` behind a proxy, or grant exactly this address with `--allow Net.listen:0.0.0.0:8080`

$ drics run open.drc --allow Net.listen:8080
error[E443]: the listen address `0.0.0.0:8080` at line 8 is outside the granted `Net.listen` addresses `Net.listen:8080`
 --> open.drc:8:16
  |
8 |     http.serve("0.0.0.0:8080", hello)
  |                ^
  = note: `http.serve` would be denied at run time (R015)
  = fix: change the address, or grant it with `--allow Net.listen:0.0.0.0:8080`

```

Nothing was bound in either run: R711 stops the program before it listens, and E443 before it
starts. Write `"127.0.0.1:8080"` (or just `"8080"`) and grant `Net.listen:8080`, or, when the server
really must face the network, grant `Net.listen:0.0.0.0:8080` and say so where everyone can see it.

## Tests run in the sandbox too

`drics test --allow ...` checks each test against the grant, and a test declares its effects with
`uses`, like a function: `test "reads the fixture" uses File { ... }`. Without `--allow`, `drics
test` still denies `Net` and `Proc`, since a test that passes only while a server answers, or only
where a program is installed, is a flaky test: grant them, or answer their calls from a trace with
`--fakes` (chapters 8 and 10).

## What the sandbox is, and is not

`--allow` enforces the language's own rules: a Drics program can only touch the world through
built-ins, and the sandbox controls every one of them. It is not an operating-system sandbox. For
code that may be hostile, run it inside a container or VM as well. `drics mcp` (chapter 12) adds
OS-level isolation where it can.
