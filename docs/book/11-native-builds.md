# 11. Native builds

`drics run` and `drics test` run your program on Drics's own virtual machine, which needs nothing
else installed. When you want a standalone, fast binary, `drics build` compiles the program to
native code. It is at an **early stage**: it compiles a large subset of the language, and refuses
the rest clearly.

## `drics build`

<!-- book: as=fib.drc -->
```drics
fn fib(n: Int) -> Int
    requires n >= 0
{
    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
}

fn main() uses Io {
    print(fib(30)) // output: 832040
}
```

```console
$ drics build fib.drc -o fib
...
```

```sh
./fib          # 832040, exactly as `drics run fib.drc` prints
```

`drics build` writes C and runs the system's C compiler: `DRICS_CC` if you set it (such as
`gcc-14` or `zig cc`), otherwise the first of `cc`, `gcc`, `clang` and `zig cc` on your `PATH`.
Without one it stops with E650, which says how to install one. The first line it prints names the
compiler it used.

| Option | Does |
|---|---|
| `-o OUT` | the binary's name (default: the file name without `.drc`) |
| `-O0` ... `-O3` | the C compiler's optimization level (default `-O2`) |
| `--release` | the release profile (see contracts, below) |
| `--emit-c` | write the C source instead of a binary; no C compiler needed |
| `-g` | debug information: gdb, lldb and perf show `.drc` files and lines (0.9.23) |

A native binary behaves like `drics run`: the same output, and the same run-time errors (R001,
R003, R005, ...) with the same messages and exit status.

## Debugging a native binary: `-g`

With `-g`, `drics build` marks every line of the C it writes with the `.drc` line it comes from
(C's `#line` directive) and asks the C compiler for debug information, so a debugger and a
profiler see your Drics source, not the C:

```console
$ drics build -g -O0 fib.drc -o fib-debug
...
```

```sh
gdb ./fib-debug
(gdb) break fib.drc:4     # stop in `fib`, at its `if`
(gdb) run
(gdb) bt                  # each frame at its .drc line: fib.drc:4, fib.drc:9, ...
perf record ./fib-debug && perf report   # time by function and .drc line
```

The frames are still named after the C functions (`drc_f0`, ...), but their files and lines are
your program's. `-O0` steps line by line best; `-O2` works too, with the usual surprises of
optimized code. The binary is larger, since it carries the debug information, and it is
reproducible: the same command gives the same bytes in any directory. Without `-g`, nothing
changes. A run-time error names its `.drc` line either way, as `drics run` does.

## Contracts in native code

A default (debug) build checks every `requires` and `ensures`, as `drics run` does. A
`--release` build keeps only the `requires` of `pub` functions, the promises a module makes to
its callers, and drops the rest for speed. So a release binary can go on where `drics run` would
stop:

<!-- book: as=halves.drc exit=1 -->
```drics
fn half(n: Int) -> Int
    requires n % 2 == 0
{
    n / 2
}

pub fn halve(n: Int) -> Int
    requires n >= 0
{
    half(n) // runtime error: R001
}

fn main() uses Io {
    print(halve(3))
}
```

Under `drics run` and a debug build, `halve(3)` stops with R001, because `half` needs an even
number. A `--release` build skips that private `requires` and prints `1`.

## What native code refuses today: E651

Every function that `main` reaches must stay inside the supported subset. If anything is outside
it, the whole program is refused, with E651 naming the first construct and listing the others.
Nothing is ever half-compiled, and native code is never mixed with the VM.

Supported so far: `Int`, `Float`, `Bool`, `Str`, `List`, `Map`, `Heap`, `BigInt`, `Option`,
`Result`, tuples, records and enums, function values and closures, generic functions, contracts,
and the methods of these types; `print`, `eprint`, `args`, `exit`, `read_line`, `read_stdin`,
`cwd` and `env_vars`.

Refused today:

- **Files**: `read_file`, `write_file` and `std.fs`, because a native binary has no sandbox yet,
  so it could not honour `--allow` or record a trace.
- `env_var` and `now_ms` (use `env_vars()` for the environment).
- `Set` and `Bytes`, and the list methods `chunks`, `windows`, `unique`, `flat_map`,
  `filter_map`, `group_by` and `sum_by`.
- `std.regex`, `std.time`, `std.random`, `std.hash`, `std.crypto`, `std.http` and `std.url`.
- Generic records and enums, and a generic function used as a value.

(`std.json`, `std.csv`, `std.path`, `std.base64` and `std.hex` are written in Drics and build.)

<!-- book: as=wordset.drc -->
```drics
fn main() -> Result<Unit, Str> uses Io, File {
    let text = read_file("notes.txt")?
    let mut words = Set()
    for w in text.words() {
        words.insert(w)
    }
    print(words.len())
    Ok(())
}
```

```console
$ drics build wordset.drc
error[E651]: `drics build` does not support the built-in function `read_file` yet
 --> wordset.drc:2:16
  |
2 |     let text = read_file("notes.txt")?
  |                ^
  = note: it also does not support 1 more construct(s) of this program:
  = note: the built-in function `Set`, at wordset.drc:3:21
...
  = fix: run the program with `drics run`, which supports the whole language
```

The fix is what it says: such programs run with `drics run`, which supports the whole language.
`drics build` grows with every release.
