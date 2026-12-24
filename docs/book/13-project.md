# 13. A complete project: CSV in, JSON out

This chapter builds a small command-line tool from start to finish. It reads a CSV file of sales,
totals them by region, and writes the result as JSON. Along the way it uses modules, an effect
budget, the standard library, tests, property tests, a sandboxed run and a recorded trace.

## The plan

```text
sales/
  drics.toml       the package, and a budget that keeps the logic pure
  summary.drc      the logic: types and pure functions, with tests
  main.drc         the shell: arguments, files, CSV and JSON
  data/sales.csv   some input
```

The rule we follow is the one from chapter 6: **all the logic is pure, and the effects live in a
thin shell**. In this chapter the project folder is the current directory.

## Step 1: the data

<!-- book: as=data/sales.csv -->
```text
date,region,item,qty,cents
2026-12-01,west,pen,3,150
2026-12-01,east,pad,1,325
2026-12-02,west,pad,2,325
2026-12-03,north,pen,10,140
```

Money is in cents, as an `Int`, so no rounding errors creep in.

## Step 2: the package and its budget

<!-- book: as=drics.toml -->
```toml
[package]
name = "sales"
version = "0.1.0"
effects = ["Io", "File", "Env"]

[modules]
"summary" = []
```

`"summary" = []` says the `summary` module may never use an effect. If someone later adds a
`print` or a `read_file` there, `drics check` refuses it (E610).

## Step 3: the logic

<!-- book: as=summary.drc -->
```drics
// summary.drc: the logic, with no effects (drics.toml keeps it pure).

pub type Sale {
    date: Str
    region: Str
    item: Str
    qty: Int
    cents: Int
}

pub type RegionTotal {
    region: Str
    orders: Int
    units: Int
    cents: Int
}

pub fn line_cents(s: Sale) -> Int
    requires s.qty >= 0 and s.cents >= 0
    ensures result >= 0
{
    s.qty * s.cents
}

// One total per region, the biggest first.
pub fn by_region(sales: List<Sale>) -> List<RegionTotal> {
    let groups = sales.group_by(fn(s) { s.region })
    let mut out = []
    for region in groups {
        let rows = groups[region]
        out.push(RegionTotal {
            region,
            orders: rows.len(),
            units: rows.sum_by(fn(s) { s.qty }),
            cents: rows.sum_by(fn(s) { line_cents(s) }),
        })
    }
    out.sort_by(fn(t) { (-t.cents, t.region) })
}

fn sale(region: Str, qty: Int, cents: Int) -> Sale {
    Sale { date: "2026-12-01", region, item: "pen", qty, cents }
}

test "one region adds up" {
    let totals = by_region([sale("west", 2, 100), sale("west", 1, 50)])
    expect totals == [RegionTotal { region: "west", orders: 2, units: 3, cents: 250 }]
}

test "the biggest region comes first" {
    let totals = by_region([sale("a", 1, 10), sale("b", 1, 99)])
    expect totals.map(fn(t) { t.region }) == ["b", "a"]
}

test "no sales, no totals" {
    expect by_region([]).is_empty()
}
```

Some things worth noticing:

- `group_by` gives a `Map<Str, List<Sale>>`, and looping over a map visits its keys in order.
- `sort_by` with the key `(-t.cents, t.region)` sorts by cents, biggest first, then by name. A
  tuple compares element by element.
- `line_cents` states its contract: given non-negative inputs, it never returns a negative number.
- `sale` is a private helper for the tests.

Because the module is pure, its tests need nothing: no files, no setup, no mocks.

```console
$ drics test summary.drc
3 passed, 0 failed
```

## Step 4: the shell

<!-- book: as=main.drc -->
```drics
// main.drc: read a CSV of sales, write a JSON summary.
//   drics run main.drc data/sales.csv out/summary.json
import std.csv
import std.fs
import std.json
import std.path
import summary

fn usage() -> Str {
    "usage: main.drc INPUT.csv OUTPUT.json"
}

fn convert(text: Str) -> Result<Str, Str> {
    let sales: List<summary.Sale> = csv.decode(text)?
    Ok(json.pretty(summary.by_region(sales)))
}

fn main() -> Result<Unit, Str> uses Io, File, Env {
    let words = args()
    if words.len() != 2 {
        eprint(usage())
        exit(2)
    }
    let text = read_file(words[0])?
    let out = convert(text).map_err(fn(e) { "${words[0]}: ${e}" })?
    fs.make_dir(path.parent(words[1]))?
    write_file(words[1], out + "\n")?
    print("wrote ${words[1]}")
    Ok(())
}

test "convert reads CSV and writes JSON" {
    let out = convert("date,region,item,qty,cents\n2026-12-01,west,pen,2,100\n")?
    expect out.contains("\"cents\": 200")
}

test "a bad number names the line and column" {
    expect convert("date,region,item,qty,cents\nx,west,pen,two,100\n")
        == Err("line 2, column qty: expected Int, found \"two\"")
}
```

- `csv.decode` reads each row into a `summary.Sale`, because that is the type the `let` asks for.
  The header names the fields.
- `convert` is pure too: text in, text out. Only `main` touches the world, and its signature says
  how: `uses Io, File, Env`.
- Errors are values all the way up. `?` passes them on, `map_err` adds the file name, and a `main`
  that returns `Err` exits with status 1. A bad command line exits with 2.

Run every test of the program, in both modules:

```console
$ drics test main.drc --verbose
test summary: one region adds up ... ok
test summary: the biggest region comes first ... ok
test summary: no sales, no totals ... ok
test convert reads CSV and writes JSON ... ok
test a bad number names the line and column ... ok

5 passed, 0 failed
```

## Step 5: property tests

`line_cents` has a contract, so `--props` can try it on generated sales:

```console
$ drics test main.drc --props
props (seed 1): 1 passed, 0 failed, 0 skipped
5 passed, 0 failed
```

## Step 6: what does it need?

```console
$ drics capabilities main.drc
main: Env, File, Io
  Env    main → args (line 19)
  File   main → read_file (line 24)
         reading and writing: the narrowest grant is `File.read:PATH,File.write:PATH`
  Io     main → eprint (line 21)
...
summary      pure   (drics.toml:7)               pure
main         Io, File, Env   (package default)   Env, File, Io   main
```

## Step 7: run it in the sandbox

Grant exactly what the tool needs: the terminal, its arguments, reading `./data` and writing
`./out`:

```console
$ drics run main.drc data/sales.csv out/summary.json --allow Io,Env,File.read:./data,File.write:./out
wrote out/summary.json
```

<!-- book: matches=out/summary.json -->
```json
[
  {
    "region": "north",
    "orders": 1,
    "units": 10,
    "cents": 1400
  },
  {
    "region": "west",
    "orders": 2,
    "units": 5,
    "cents": 1100
  },
  {
    "region": "east",
    "orders": 1,
    "units": 1,
    "cents": 325
  }
]
```

With the same grant, the tool cannot write anywhere else, even if it is asked to:

```console
$ drics run main.drc data/sales.csv /tmp/summary.json --allow Io,Env,File.read:./data,File.write:./out
error[R015]: `fs.make_dir` was denied: `/tmp` is outside the granted paths `File.read:./data, File.write:./out` (writing)
  --> main.drc:26:5
   |
26 |     fs.make_dir(path.parent(words[1]))?
   |     ^
   = fix: change the path, or grant it with `--allow File.write:/tmp`
```

And the ordinary failures are ordinary values:

```console
$ drics run main.drc
usage: main.drc INPUT.csv OUTPUT.json
$ drics run main.drc data/missing.csv out/summary.json
main returned Err("data/missing.csv: No such file or directory (os error 2)")
```

## Step 8: record a run

A trace of a real run is a complete bug report, and a regression test:

```console
$ drics run main.drc data/sales.csv out/summary.json --record trace.json
wrote out/summary.json
recorded 5 effect call(s) to trace.json
$ drics replay main.drc trace.json --check
replay: matches the trace (5 of 5 effect call(s))
```

The five calls are `args`, `read_file`, `fs.make_dir`, `write_file` and `print`. The replay reads
nothing from disk; it answers each call from the trace and checks that the program still makes
the same calls with the same arguments.

## Step 9: keep it tidy

```console
$ drics fmt --check .
2 file(s) checked, 0 would be reformatted
```

Add `drics fmt --check .`, `drics test main.drc` and `drics test main.drc --props` to CI, and the
project stays formatted, tested, and inside its budget.

## Ideas to extend it

- Add a `--csv` flag that prints the totals as CSV with `csv.encode`.
- Read from standard input when the file is `-`, with `read_stdin()`.
- Add a `std.time` date filter, keeping the parsing in `summary.drc` so it stays pure.
- Serve the totals over HTTP: a handler that calls `summary.by_region` and answers with
  `http.respond_json`, served by `http.serve` (chapter 10, "Serving HTTP"), with `Net` added to the
  package budget and `--allow Net.listen:8080`.
