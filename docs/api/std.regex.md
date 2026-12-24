[Index](index.md)

# Module `std.regex`

std.regex: regular expressions with a linear-time engine (RFC 0011, 5; release 0.9.13). Pure.
The engine is the vendored `regex` crate: every search takes time linear in the text, so no
pattern makes a run hang (no ReDoS). The syntax is RE2's, the common part of every regex
dialect, without backreferences (`\1`) or look-around (`(?=...)`), which need backtracking.

```drics
let re = regex.new("(?P<key>\\w+)=(?P<value>\\d+)")?
expect regex.is_match(re, "a=1")
let key = match regex.find(re, "x a=1") {
    Some(m) => m.named["key"],
    None => "",
}
expect key == "a"
expect regex.replace_all(re, "a=1 b=2", "$2") == "1 2"
expect regex.split(regex.new(",\\s*")?, "a, b,c") == ["a", "b", "c"]
```

A pattern in a string literal needs `\\` for each backslash (`"\\d+"`). A literal pattern
that is invalid is an error before the run (E700); another one is an `Err` from `new`. A
pattern is at most 4 KiB, and compiles to at most 1 MiB. Positions count characters, as every
Drics index does. Iterating over all matches (`find_all`, `replace_all`, `split`) can take
O(m * n * n) time in the worst case, as the engine documents. `drics build` does not link
the engine yet, so native code refuses this module (E651).

Source: `src/std/regex.drc`

## Contents

- [type `Regex`](#type-regex): A compiled pattern. It is opaque: only `new` makes one, and it cannot be compared, printed as data or encoded; it prints as `<regex "pattern">`.
- [type `Match`](#type-match): One match: its text, where it starts and ends (`text.slice(start, end)`), every group in order (`None` for a group that took no part in the match), and the named groups (`(?P<name>...)`) that did.
- [fn `new`](#fn-new): The pattern compiled, or why it is not a regex: "the regex `(a` is invalid: unclosed group". Flags go inside: `(?i)` ignores case, `(?m)` makes `^` and `$` match at line ends, `(?s)` lets `.` match a line end, `(?x)` allows spaces and `#` comments.
- [fn `is_match`](#fn-is_match): True if `re` matches anywhere in `text`.
- [fn `find`](#fn-find): The first match, leftmost, with its groups.
- [fn `find_all`](#fn-find_all): Every match, left to right, not overlapping. An empty match is never next to the one before.
- [fn `replace_all`](#fn-replace_all): `text` with every match replaced by `with`, where `$1` is group 1, `$name` the group `name` and `$$` a `$`. Write `${1}` (in a literal, "\${1}") when a letter, digit or `_` follows.
- [fn `split`](#fn-split): The parts of `text` between the matches, empty ones included.
- [fn `escape`](#fn-escape): A pattern that matches `text` and nothing else: `regex.escape("1+1")` is "1\\+1".

<a id="type-regex"></a>

## type `Regex`

```drics
pub type Regex {

}
```

Line 27.

A compiled pattern. It is opaque: only `new` makes one, and it cannot be compared, printed
as data or encoded; it prints as `<regex "pattern">`.

<a id="type-match"></a>

## type `Match`

```drics
pub type Match {
    text: Str,
    start: Int,
    end: Int,
    groups: List<Option<Str>>,
    named: Map<Str, Str>,
}
```

Line 32.

One match: its text, where it starts and ends (`text.slice(start, end)`), every group in
order (`None` for a group that took no part in the match), and the named groups
(`(?P<name>...)`) that did.

<a id="fn-new"></a>

## fn `new`

```drics
pub fn new(pattern: Str) -> Result<Regex, Str>
```

Effects: pure. Line 57.

The pattern compiled, or why it is not a regex: "the regex `(a` is invalid: unclosed group".
Flags go inside: `(?i)` ignores case, `(?m)` makes `^` and `$` match at line ends, `(?s)`
lets `.` match a line end, `(?x)` allows spaces and `#` comments.

<a id="fn-is_match"></a>

## fn `is_match`

```drics
pub fn is_match(re: Regex, text: Str) -> Bool
```

Effects: pure. Line 62.

True if `re` matches anywhere in `text`.

<a id="fn-find"></a>

## fn `find`

```drics
pub fn find(re: Regex, text: Str) -> Option<Match>
```

Effects: pure. Line 67.

The first match, leftmost, with its groups.

<a id="fn-find_all"></a>

## fn `find_all`

```drics
pub fn find_all(re: Regex, text: Str) -> List<Match>
```

Effects: pure. Line 80.

Every match, left to right, not overlapping. An empty match is never next to the one before.

```drics
let re = regex.new("\\d+")?
expect regex.find_all(re, "a1 b22").len() == 2
```

<a id="fn-replace_all"></a>

## fn `replace_all`

```drics
pub fn replace_all(re: Regex, text: Str, with: Str) -> Str
```

Effects: pure. Line 86.

`text` with every match replaced by `with`, where `$1` is group 1, `$name` the group `name`
and `$$` a `$`. Write `${1}` (in a literal, "\${1}") when a letter, digit or `_` follows.

<a id="fn-split"></a>

## fn `split`

```drics
pub fn split(re: Regex, text: Str) -> List<Str>
```

Effects: pure. Line 91.

The parts of `text` between the matches, empty ones included.

<a id="fn-escape"></a>

## fn `escape`

```drics
pub fn escape(text: Str) -> Str
```

Effects: pure. Line 100.

A pattern that matches `text` and nothing else: `regex.escape("1+1")` is "1\\+1".

```drics
expect regex.escape("a.b") == "a\\.b"
```
