[Index](index.md)

# Module `std.cli`

std.cli: command-line arguments onto a record (RFC 0011, 9.2). Pure, and written in Drics,
so it behaves the same on every engine; the effect is only in `args()`.

```drics
type Opts { pattern: Str, max_count: Option<Int>, ignore_case: Bool, files: List<Str> }

test "cli" {
    let o: Opts = cli.decode(["--ignore-case", "--max-count=5", "ERR", "a.log", "b.log"])?
    expect o == Opts { pattern: "ERR", max_count: Some(5), ignore_case: true, files: ["a.log", "b.log"] }
    expect cli.usage(o).starts_with("usage: [flags] <pattern> [files...]")
}
```

`--name=v` or `--name v` sets the field `name`, with `-` read as `_` (`--max-count` sets
`max_count`, and `--type` sets `type_`). A `Bool` field is a switch: `--ignore-case` sets it,
and so does `--ignore-case=true`; left out, it is false. An `Option` field may be left out.
The **last** field, if it is a `List<Str>`, takes the positional arguments; every other `Str`
field without a flag is positional, in order. After `--`, every argument is positional. A
field is a `Str`, `Int`, `Float`, `Bool` or `BigInt`, or an `Option` of one. An unknown flag
is an `Err` that names the closest known one ("did you mean") and lists them all. `--help`
and `-h`, unless the record has a field `help`, give `Err(usage)`.

Source: `src/std/cli.drc`

## Contents

- [fn `decode`](#fn-decode): The arguments as a value of the record type `T`: `let o: Opts = cli.decode(args())?`. An error says which argument is wrong: "cli: `--max-count` expects an Int, found \"x\"".
- [fn `usage`](#fn-usage): The flags and positional arguments of the record type of `example`, one per line. Any value of the type will do: only its type is read (RFC 0011, open question 9, until type arguments at call sites are decided).

<a id="fn-decode"></a>

## fn `decode`

```drics
pub fn decode<T: Data>(args: List<Str>) -> Result<T, Str>
```

Effects: pure. Line 28.

The arguments as a value of the record type `T`: `let o: Opts = cli.decode(args())?`. An
error says which argument is wrong: "cli: `--max-count` expects an Int, found \"x\"".

<a id="fn-usage"></a>

## fn `usage`

```drics
pub fn usage<T: Data>(example: T) -> Str
```

Effects: pure. Line 50.

The flags and positional arguments of the record type of `example`, one per line. Any value
of the type will do: only its type is read (RFC 0011, open question 9, until type arguments
at call sites are decided).

```drics
type Args { name: Str, verbose: Bool }

test "usage" {
    let u = cli.usage(Args { name: "", verbose: false })
    expect u == "usage: [flags] <name>\n  --name <Str>  (or the 1st positional argument)\n  --verbose  (a switch)\n"
}
```
