# 10. A tour of the standard library

The standard library is a set of modules whose names start with `std.`. They come inside the
`drics` binary, so they need no files and no downloads. You import them like your own modules,
and use their names qualified: `import std.json`, then `json.decode(...)`. Nothing from them enters
the global namespace, so a new release can never clash with your names.

Most of them are pure. The ones with effects say so in their signatures, as everything does:
`std.fs` uses `File`, `std.random` uses `Random`, and `time.now` uses `Clock`.

| Module | For |
|---|---|
| `std.json` | reading and writing JSON, straight into your own types |
| `std.csv` | reading and writing CSV |
| `std.base64`, `std.hex` | encoding `Bytes` as text |
| `std.path` | joining and splitting paths (pure text) |
| `std.fs` | listing, walking, copying and removing files (`uses File`) |
| `std.regex` | regular expressions, in linear time |
| `std.time` | instants, durations, dates and time zones |
| `std.random` | random numbers (`uses Random`) |
| `std.hash` | SHA-256 and SHA-512 |
| `std.crypto` | HMAC, constant-time comparison, password hashing |

## `std.json`

`json.decode` reads JSON into whatever type you ask for, checking it on the way. The type comes
from what the result must be, here the annotation on `let`:

```drics
import std.json

type Item {
    name: Str
    qty: Int
    note: Option<Str>
}

fn main() -> Result<Unit, Str> uses Io {
    let items: List<Item> = json.decode("[{\"name\": \"pen\", \"qty\": 2}]")?
    print(items[0].name)      // output: pen
    print(json.encode(items)) // output: [{"name":"pen","qty":2,"note":null}]
    let bad: Result<Item, Str> = json.decode("{\"name\": \"pen\", \"qty\": \"two\"}")
    print(bad) // output: Err("at /qty: expected Int, found Str \"two\" (line 1, column 24)")
    Ok(())
}
```

An `Option` field may be missing, unknown keys are ignored, and errors say where they are (as a
JSON Pointer, `/qty`). `json.pretty` indents the output. For JSON of unknown shape, decode into
`json.Value` and `match` on its variants (`Null`, `Bool`, `Int`, `Str`, `Arr`, `Obj`, ...).
A field named `type_` reads and writes the key `"type"`, since `type` is a keyword.

## `std.csv`

`csv.decode` reads rows into records; the first row names the fields. `csv.parse` gives plain
lists of strings, and `csv.encode` and `csv.format` write CSV:

```drics
import std.csv

type Sale {
    region: Str
    amount: Int
}

fn main() -> Result<Unit, Str> uses Io {
    let sales: List<Sale> = csv.decode("region,amount\nwest,10\neast,5\nwest,7\n")?
    let west = sales.filter(fn(s) { s.region == "west" }).sum_by(fn(s) { s.amount })
    print(west)                       // output: 17
    print(csv.parse("a,\"b, c\"\n")?) // output: [["a", "b, c"]]
    Ok(())
}
```

A bad cell gives an error such as `line 3, column amount: expected Int, found "x"`.

## `std.base64` and `std.hex`

```drics
import std.base64
import std.hex

fn main() -> Result<Unit, Str> uses Io {
    let b = "hi!".bytes()
    print(base64.encode(b))               // output: aGkh
    print(hex.encode(b))                  // output: 686921
    print(base64.decode("aGkh")?.utf8()?) // output: hi!
    Ok(())
}
```

`base64.encode_url` and `decode_url` use the URL-safe alphabet without padding.

## `std.path`

Pure functions on `/`-separated text. They never touch the disk:

```drics
import std.path

fn main() uses Io {
    let p = path.join("docs/book", "intro.md")
    print(p)                                  // output: docs/book/intro.md
    print(path.ext(p))                        // output: .md
    print(path.stem(p))                       // output: intro
    print(path.parent(p))                     // output: docs/book
    print(path.normalize("a/./b/../c/"))      // output: a/c
    print(path.glob_match("docs/**/*.md", p)) // output: true
}
```

## `std.fs`

Every function uses `File`, so `--allow File:...` (chapter 7) controls it, and the trace records
it. Text files are still read with `read_file` and written with `write_file`.

<!-- book: as=notes/a.md -->
```text
# A
```

<!-- book: as=notes/sub/b.md -->
```text
# B
```

```drics
import std.fs
import std.path

fn markdown_files(dir: Str) -> Result<List<Str>, Str> uses File {
    let mut out = []
    for entry in fs.walk(dir)? {
        let p = entry?
        if path.ext(p) == ".md" {
            out.push(p)
        }
    }
    Ok(out)
}

fn main() -> Result<Unit, Str> uses Io, File {
    print(markdown_files("notes")?)      // output: ["notes/a.md", "notes/sub/b.md"]
    print(fs.exists("notes/missing.md")) // output: false
    Ok(())
}
```

`fs.walk` lists every path under a folder, sorted, and never follows links. Its errors are short and
regular: `notes/x.md: not found`, `permission denied`, `already exists`, and so on. The module also
has `list`, `stat`, `make_dir`, `remove`, `remove_tree`, `rename`, `copy`, `read_bytes`,
`write_bytes`, `append` and `temp_dir`.

## `std.regex`

Regular expressions in RE2 syntax. Matching always takes linear time, so a pattern can never hang
your program; the price is no backreferences and no look-around. These are module functions:
`regex.find(re, text)`, not `re.find(text)`.

```drics
import std.regex

fn main() -> Result<Unit, Str> uses Io {
    let re = regex.new("(?P<key>\\w+)=(?P<value>\\d+)")?
    let found = regex.find_all(re, "a=1, b=22, c=x")
    print(found.map(fn(m) { m.named["key"] }))         // output: ["a", "b"]
    print(regex.replace_all(re, "x=5", "$value=$key")) // output: 5=x
    print(regex.is_match(re, "nothing here"))          // output: false
    Ok(())
}
```

In a string literal each backslash is doubled (`"\\d+"`). A literal pattern that is not valid is
caught by `drics check` (E700), before the program runs.

## `std.time`

Instants, durations, calendar dates and named time zones. The time zone database is built in, so
conversions are pure and give the same answer on every machine. Only reading the clock is an
effect:

```drics
import std.time

fn main() -> Result<Unit, Str> uses Io {
    let t = time.parse_rfc3339("2026-03-29T07:00:00Z")?
    let berlin = time.in_zone(t, "Europe/Berlin")?
    print(time.format(berlin, "%a %H:%M in Berlin")?) // output: Sun 09:00 in Berlin
    let later = time.add(t, time.hours(36))
    print(time.format_rfc3339(later)) // output: 2026-03-30T19:00:00Z
    let d = time.date(2026, 12, 23)?
    print(time.weekday(d))                              // output: 3
    print(time.days_between(d, time.date(2027, 1, 1)?)) // output: 9
    Ok(())
}
```

`time.now()` (`uses Clock`) gives the current `Instant`. `drics run --clock ...` fakes it
(chapter 8).

## `std.random`

Every draw is `uses Random`, so a pure function never sees one, and `--seed` makes runs
repeatable:

<!-- book: run="--seed 7" -->
```drics
import std.random

fn main() uses Io, Random {
    let die = random.int(1, 7)
    print(die >= 1 and die <= 6)           // output: true
    print(random.shuffle([1, 2, 3]).len()) // output: 3
    print(random.uuid().len())             // output: 36
}
```

`random.token(16)` makes a secret token. Tokens are never seeded outside `drics test`, even with
`--seed`, and traces store only their hash. For pure, seeded sequences (simulations, games), use
`random.seeded(n)` and `random.next_int(g, lo, hi)`, which return the next generator along with the
number.

## `std.hash`

```drics
import std.hash
import std.hex

fn main() uses Io {
    print(hex.encode(hash.sha256("abc".bytes()))) // output: ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
}
```

`hash.sha512` is there too, and `hash.legacy_sha1` for old protocols such as git (not for
security). There is no MD5.

## `std.crypto`

```drics
import std.crypto
import std.hex

fn sign(key: Str, message: Str) -> Str {
    hex.encode(crypto.hmac_sha256(key.bytes(), message.bytes()))
}

fn main() uses Io, Random {
    let mac = crypto.hmac_sha256("key".bytes(), "hello".bytes())
    let again = crypto.hmac_sha256("key".bytes(), "hello".bytes())
    print(crypto.equal(mac, again))   // output: true
    print(sign("key", "hello").len()) // output: 64
    let stored = crypto.password_hash("correct horse")
    print(crypto.password_verify("correct horse", stored)) // output: true
    print(crypto.password_verify("wrong", stored))         // output: false
}
```

- Compare MACs, tokens and hashes with `crypto.equal`, which takes constant time, not `==`.
- `crypto.password_hash` uses Argon2id with a random salt (so it `uses Random`), and returns a
  standard `$argon2id$...` string to store. Check a password with `crypto.password_verify`.
- There are no raw ciphers on purpose.
