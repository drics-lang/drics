[Index](index.md)

# Module `std.proc`

std.proc: running a program (RFC 0011, 8; release 0.9.20). `run` uses `Proc`; building a
command is pure.

```drics
fn branch() -> Result<Str, Str> uses Proc {
    let out = proc.run(proc.command("git", ["rev-parse", "--abbrev-ref", "HEAD"]))?
    if out.code != 0 {
        return Err("git: ${out.stderr.trim()}")
    }
    Ok(out.stdout.trim())
}
```

**No shell, ever.** The program and its arguments are a list, given to the OS as they are:
`;`, `|`, `$()`, backticks, quotes and newlines in an argument reach the program as text, and
there is no function that takes a command line. A program is an absolute path or a bare
name, looked up on the absolute entries of `PATH` (never `.`); a relative path such as
`./tool`, or a NUL byte anywhere, stops the run (R710).

**An explicit environment.** The program sees exactly `env`, which is empty by default, and
`PATH` from this process only when `inherit_path` is true (in a sandboxed run that needs
`Env:PATH`). Nothing else of this process's environment, its secrets included, reaches it.

**The sandbox.** In a sandboxed run the program must be granted: `--allow Proc:git` looks
`git` up on `PATH` once, when the run starts, and runs that file whatever `PATH` says later;
`--allow Proc:/usr/bin/git` names it exactly. A program outside the grants is R015 (E702 for
a literal program). The working directory, `dir` or the current directory, must be inside
a `File` grant for reading and writing (R015). The whole of `Proc` is W700: a child process
is outside every rule of Drics. `drics test` denies `Proc` unless `--allow` grants it or
`--fakes` answers it.

**Limits.** `timeout_ms` (30 s by default) ends the program and everything it started (its
process group) with SIGKILL, and `run` gives the output so far with `timed_out` set. Each of
stdout and stderr may be at most `max_output` bytes (16 MiB by default); over that, the group
is killed and the run stops (R709). `code` is the exit code, or 128 + the signal that ended
the program, which is also in `signal`. Output is UTF-8, with U+FFFD for what is not
(`lossy` is then set). `run` is `Err` only if the program could not start.

**The journal.** Each `run` is one `proc.run` event with the whole command and output, so
`drics replay` and `--fakes` (keyed by program and arguments) answer it without running
anything. An argument, `env` value or `stdin` that holds a value of `secret`, or the value
of an `env` variable whose name looks like a secret (`*KEY*`, `*TOKEN*`, `*SECRET*`,
`*PASS*`, `*AUTH*`, ...), is kept only as its SHA-256, and so is an output that holds one;
`secret` itself is withheld. `drics build` refuses this module (E651).

Source: `src/std/proc.drc`

## Contents

- [type `Command`](#type-command): A program to run, and how.
- [type `Output`](#type-output): What a program did: its exit code (or 128 + the signal), the signal that ended it, and its output.
- [fn `command`](#fn-command): A command with an empty environment, no `PATH`, the current directory, an empty stdin, a timeout of 30 seconds, at most 16 MiB of each output, and no secrets.
- [fn `run`](#fn-run): Runs the command and waits for it: `Err` only if the program could not start.

<a id="type-command"></a>

## type `Command`

```drics
pub type Command {
    program: Str,
    args: List<Str>,
    env: List<Tuple<Str, Str>>,
    inherit_path: Bool,
    dir: Option<Str>,
    stdin: Bytes,
    timeout_ms: Int,
    max_output: Int,
    secret: List<Str>,
}
```

Line 49.

A program to run, and how.

<a id="type-output"></a>

## type `Output`

```drics
pub type Output {
    code: Int,
    signal: Option<Int>,
    stdout: Str,
    stderr: Str,
    timed_out: Bool,
    lossy: Bool,
}
```

Line 63.

What a program did: its exit code (or 128 + the signal), the signal that ended it, and its
output.

<a id="fn-command"></a>

## fn `command`

```drics
pub fn command(program: Str, args: List<Str>) -> Command
```

Effects: pure. Line 74.

A command with an empty environment, no `PATH`, the current directory, an empty stdin, a
timeout of 30 seconds, at most 16 MiB of each output, and no secrets.

<a id="fn-run"></a>

## fn `run`

```drics
pub fn run(c: Command) -> Result<Output, Str> uses Proc
```

Effects: Proc. Line 89.

Runs the command and waits for it: `Err` only if the program could not start.
