[Index](index.md)

# Module `std.path`

std.path: paths as text (RFC 0011, 2.1; release 0.9.12). Pure, and written in Drics, so it
behaves the same on every engine. Paths are separated by `/`.

```drics
expect path.join("docs", "guide.md") == "docs/guide.md"
expect path.parent("docs/ref/a.md") == "docs/ref"
expect path.name("docs/ref/a.md") == "a.md"
expect path.stem("a.tar.gz") == "a.tar"
expect path.ext("a.tar.gz") == ".gz"
expect path.normalize("a/./b/../c/") == "a/c"
expect path.glob_match("docs/**/*.md", "docs/ref/a.md")
```

Nothing here reads the file system. `normalize` works on the text alone, so it does not know
where a symbolic link leads: `link/..` becomes `.` even when `link` points elsewhere. The
sandbox resolves links itself before it compares a path with a grant (see `std.fs`).

Source: `src/std/path.drc`

## Contents

- [fn `join`](#fn-join): `b` after `a`, with one `/` between them. An absolute `b` is the result on its own, and an empty side gives the other. The result is not normalized: `join("a", "../b")` is `a/../b`.
- [fn `parent`](#fn-parent): The directory that holds `p`, from its text: `parent("a/b")` is `a`, `parent("a")` is `.`, `parent("/a")` and `parent("/")` are `/`. Slashes at the end of `p` are ignored.
- [fn `name`](#fn-name): The last part of `p`: `name("a/b.md")` is `b.md`. Slashes at the end are ignored, and the root and the empty path have no name (`""`).
- [fn `stem`](#fn-stem): The name of `p` without its extension: `stem("a.tar.gz")` is `a.tar`, `stem(".bashrc")` is `.bashrc`. Always `stem(p) + ext(p) == name(p)`.
- [fn `ext`](#fn-ext): The extension of `p`'s name, with its dot: `ext("a.tar.gz")` is `.gz`, `ext("Makefile")` and `ext(".bashrc")` are `""`.
- [fn `normalize`](#fn-normalize): `p` with `.` parts, repeated `/`s and a `/` at the end removed, and each `..` taking away the part before it, from the text alone: `normalize("a/./b/../c/")` is `a/c`. A relative path keeps the `..`s that climb above it (`../x`); at the root, `..` stays at the root. The empty path is `.`.
- [fn `glob_match`](#fn-glob_match): True if `path` matches the glob `pattern`, part by part between `/`s: `*`, `?` and `[...]` match within one part, and a part that is `**` matches any number of whole parts, none included (`docs/**/*.md` matches `docs/a.md` and `docs/x/y/a.md`). There are no braces (`{a,b}`), and `*` also matches names that start with `.`. Both are compared as text, so normalize them first if they may hold `.` or `..`.

<a id="fn-join"></a>

## fn `join`

```drics
pub fn join(a: Str, b: Str) -> Str
```

Effects: pure. Line 46.

`b` after `a`, with one `/` between them. An absolute `b` is the result on its own, and an
empty side gives the other. The result is not normalized: `join("a", "../b")` is `a/../b`.

```drics
expect path.join("a", "/b") == "/b"
```

<a id="fn-parent"></a>

## fn `parent`

```drics
pub fn parent(p: Str) -> Str
```

Effects: pure. Line 64.

The directory that holds `p`, from its text: `parent("a/b")` is `a`, `parent("a")` is `.`,
`parent("/a")` and `parent("/")` are `/`. Slashes at the end of `p` are ignored.

```drics
expect path.parent("a.md") == "."
```

<a id="fn-name"></a>

## fn `name`

```drics
pub fn name(p: Str) -> Str
```

Effects: pure. Line 77.

The last part of `p`: `name("a/b.md")` is `b.md`. Slashes at the end are ignored, and the
root and the empty path have no name (`""`).

<a id="fn-stem"></a>

## fn `stem`

```drics
pub fn stem(p: Str) -> Str
```

Effects: pure. Line 103.

The name of `p` without its extension: `stem("a.tar.gz")` is `a.tar`, `stem(".bashrc")` is
`.bashrc`. Always `stem(p) + ext(p) == name(p)`.

<a id="fn-ext"></a>

## fn `ext`

```drics
pub fn ext(p: Str) -> Str
```

Effects: pure. Line 110.

The extension of `p`'s name, with its dot: `ext("a.tar.gz")` is `.gz`, `ext("Makefile")` and
`ext(".bashrc")` are `""`.

<a id="fn-normalize"></a>

## fn `normalize`

```drics
pub fn normalize(p: Str) -> Str
```

Effects: pure. Line 119.

`p` with `.` parts, repeated `/`s and a `/` at the end removed, and each `..` taking away the
part before it, from the text alone: `normalize("a/./b/../c/")` is `a/c`. A relative path
keeps the `..`s that climb above it (`../x`); at the root, `..` stays at the root. The empty
path is `.`.

<a id="fn-glob_match"></a>

## fn `glob_match`

```drics
pub fn glob_match(pattern: Str, path: Str) -> Bool
```

Effects: pure. Line 233.

True if `path` matches the glob `pattern`, part by part between `/`s: `*`, `?` and `[...]`
match within one part, and a part that is `**` matches any number of whole parts, none
included (`docs/**/*.md` matches `docs/a.md` and `docs/x/y/a.md`). There are no braces
(`{a,b}`), and `*` also matches names that start with `.`. Both are compared as text, so
normalize them first if they may hold `.` or `..`.

```drics
expect path.glob_match("*.md", "a.md")
expect not path.glob_match("*.md", "docs/a.md")
```
