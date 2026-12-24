[Index](index.md)

# Module `std.fs`

std.fs: files and directories (RFC 0011, 2.1 and Appendix A; release 0.9.12). Every function
uses `File`, and each one is a single effect call: the sandbox checks it, and the journal
records it (as `fs.list`, and so on), so `drics replay` answers it from the trace.

```drics
fn sizes() -> Result<Int, Str> uses File {
    let mut total = 0
    for r in fs.walk("docs")? {
        // every entry under docs, sorted, depth first
        total += match fs.stat(r?)? {
            Some(s) => s.size,
            None => 0,
        }
    }
    fs.write_bytes("out.bin", "done".bytes())?
    Ok(total)
}
```

Text files are read and written with the prelude's `read_file` and `write_file`; `std.fs` has
no second way to do it (RFC 0011, principle 1).

Errors are values: `Err("PATH: WHAT")`, where WHAT is one of `not found`, `permission denied`,
`already exists`, `is a directory`, `is not a directory`, `the directory is not empty` or,
rarely, the system's own words. `rename` and `copy` name both paths: `Err("A -> B: WHAT")`. A
path the run's `--allow` does not grant is not an error: the run stops with R015, before the
file system is asked (RFC 0011, 3.3). `drics build` does not compile these functions yet
(E651), because native code has no sandbox.

Source: `src/std/fs.drc`

## Contents

- [type `Stat`](#type-stat): What `stat` knows about a path. For a symbolic link, `is_link` is true and the rest describe what it points to (a broken link is neither a file nor a directory, with size 0). `modified_ms` is the last change, in milliseconds since 1970, as `now_ms()` counts.
- [fn `list`](#fn-list): The names in the directory `dir`, sorted, without `.` and `..`; names only, not paths.
- [fn `walk`](#fn-walk): Every file, directory and link under `dir`, as `Ok` of a path that starts with `dir` (`docs/a.md`), depth first: each directory's entries sorted, a directory just before what it holds. `dir` itself is not in the list. Symbolic links are listed but never followed. A directory below `dir` that cannot be read (`permission denied`) is listed, and then one `Err("docs/private: permission denied")` takes the place of its entries, and the walk goes on; only `dir` itself not being readable is the outer `Err`.
- [fn `stat`](#fn-stat): What is at `path`, or `Ok(None)` if nothing is.
- [fn `exists`](#fn-exists): True if anything is at `path`, a broken symbolic link included; false if nothing is, or if the system will not say.
- [fn `make_dir`](#fn-make_dir): Creates the directory `path`, and its parents that are missing. A directory that is already there is `Ok`.
- [fn `remove`](#fn-remove): Removes a file, a symbolic link (not what it points to) or an empty directory.
- [fn `remove_tree`](#fn-remove_tree): Removes `path` and, for a directory, everything in it. Symbolic links inside are removed, never followed.
- [fn `rename`](#fn-rename): Moves `from` to `to`, replacing a file at `to`. Both paths must be granted for writing.
- [fn `copy`](#fn-copy): Copies the file `from` to `to`, replacing a file at `to`. `from` must be granted for reading and `to` for writing.
- [fn `read_bytes`](#fn-read_bytes): The whole of a file, as bytes.
- [fn `write_bytes`](#fn-write_bytes): Writes `data` to the file `path`, replacing what was there.
- [fn `append`](#fn-append): Adds `text` at the end of the file `path`, creating it if it is missing.
- [fn `temp_dir`](#fn-temp_dir): Creates a new, empty directory in the system's temporary directory and gives its path. It is not removed at the end of the run: call `remove_tree` when done. Under `--allow`, the system's temporary directory must be granted for writing.

<a id="type-stat"></a>

## type `Stat`

```drics
pub type Stat {
    is_file: Bool,
    is_dir: Bool,
    is_link: Bool,
    size: Int,
    modified_ms: Int,
}
```

Line 59.

What `stat` knows about a path. For a symbolic link, `is_link` is true and the rest describe
what it points to (a broken link is neither a file nor a directory, with size 0).
`modified_ms` is the last change, in milliseconds since 1970, as `now_ms()` counts.

<a id="fn-list"></a>

## fn `list`

```drics
pub fn list(dir: Str) -> Result<List<Str>, Str> uses File
```

Effects: File. Line 68.

The names in the directory `dir`, sorted, without `.` and `..`; names only, not paths.

<a id="fn-walk"></a>

## fn `walk`

```drics
pub fn walk(dir: Str) -> Result<List<Result<Str, Str>>, Str> uses File
```

Effects: File. Line 82.

Every file, directory and link under `dir`, as `Ok` of a path that starts with `dir`
(`docs/a.md`), depth first: each directory's entries sorted, a directory just before what it
holds. `dir` itself is not in the list. Symbolic links are listed but never followed. A
directory below `dir` that cannot be read (`permission denied`) is listed, and then one
`Err("docs/private: permission denied")` takes the place of its entries, and the walk goes
on; only `dir` itself not being readable is the outer `Err`.

    for r in fs.walk("docs")? {
        match r { Ok(p) => if path.ext(p) == ".md" { ... }, Err(e) => eprint(e) }
    }

<a id="fn-stat"></a>

## fn `stat`

```drics
pub fn stat(path: Str) -> Result<Option<Stat>, Str> uses File
```

Effects: File. Line 87.

What is at `path`, or `Ok(None)` if nothing is.

<a id="fn-exists"></a>

## fn `exists`

```drics
pub fn exists(path: Str) -> Bool uses File
```

Effects: File. Line 104.

True if anything is at `path`, a broken symbolic link included; false if nothing is, or if
the system will not say.

<a id="fn-make_dir"></a>

## fn `make_dir`

```drics
pub fn make_dir(path: Str) -> Result<Unit, Str> uses File
```

Effects: File. Line 110.

Creates the directory `path`, and its parents that are missing. A directory that is already
there is `Ok`.

<a id="fn-remove"></a>

## fn `remove`

```drics
pub fn remove(path: Str) -> Result<Unit, Str> uses File
```

Effects: File. Line 115.

Removes a file, a symbolic link (not what it points to) or an empty directory.

<a id="fn-remove_tree"></a>

## fn `remove_tree`

```drics
pub fn remove_tree(path: Str) -> Result<Unit, Str> uses File
```

Effects: File. Line 121.

Removes `path` and, for a directory, everything in it. Symbolic links inside are removed,
never followed.

<a id="fn-rename"></a>

## fn `rename`

```drics
pub fn rename(from: Str, to: Str) -> Result<Unit, Str> uses File
```

Effects: File. Line 126.

Moves `from` to `to`, replacing a file at `to`. Both paths must be granted for writing.

<a id="fn-copy"></a>

## fn `copy`

```drics
pub fn copy(from: Str, to: Str) -> Result<Unit, Str> uses File
```

Effects: File. Line 132.

Copies the file `from` to `to`, replacing a file at `to`. `from` must be granted for
reading and `to` for writing.

<a id="fn-read_bytes"></a>

## fn `read_bytes`

```drics
pub fn read_bytes(path: Str) -> Result<Bytes, Str> uses File
```

Effects: File. Line 137.

The whole of a file, as bytes.

<a id="fn-write_bytes"></a>

## fn `write_bytes`

```drics
pub fn write_bytes(path: Str, data: Bytes) -> Result<Unit, Str> uses File
```

Effects: File. Line 142.

Writes `data` to the file `path`, replacing what was there.

<a id="fn-append"></a>

## fn `append`

```drics
pub fn append(path: Str, text: Str) -> Result<Unit, Str> uses File
```

Effects: File. Line 147.

Adds `text` at the end of the file `path`, creating it if it is missing.

<a id="fn-temp_dir"></a>

## fn `temp_dir`

```drics
pub fn temp_dir() -> Result<Str, Str> uses File
```

Effects: File. Line 154.

Creates a new, empty directory in the system's temporary directory and gives its path. It
is not removed at the end of the run: call `remove_tree` when done. Under `--allow`, the
system's temporary directory must be granted for writing.
