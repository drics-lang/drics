//! The effectful intrinsics of `std.fs` (RFC 0011, Appendix A; release 0.9.12): the Rust
//! half of `src/std/fs.drc`. The interpreter calls `call` from `Interp::perform`, after the
//! `File` grants (`sandbox::file_access`) and before nothing else, so every result here
//! goes through the journal like `read_file`'s.
//!
//! Errors are values: each function returns `Err(text)` for anything the file system
//! refuses, and the text is the path, then what went wrong in a few fixed words
//! (`data/x.md: not found`), not the operating system's message (programs/DOGFOOD.md, F14).
//! A denial by the sandbox is not an error here: it stops the run with R015, as RFC 0011,
//! 3.3 says, before this module is reached.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::interp::{Text, Value};

/// `path: what`, in the words a program can match on.
pub fn error_text(path: &str, e: &std::io::Error) -> String {
    format!("{path}: {}", reason(e))
}

/// What went wrong, as a few fixed words for the common cases.
pub fn reason(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => "not found".into(),
        ErrorKind::PermissionDenied => "permission denied".into(),
        ErrorKind::AlreadyExists => "already exists".into(),
        ErrorKind::IsADirectory => "is a directory".into(),
        ErrorKind::NotADirectory => "is not a directory".into(),
        ErrorKind::DirectoryNotEmpty => "the directory is not empty".into(),
        ErrorKind::InvalidData => "is not valid UTF-8 text".into(),
        _ => {
            // The operating system's text, without its `(os error N)`, lowercased first.
            let t = e.to_string();
            let t = match t.rfind(" (os error ") {
                Some(k) => t[..k].to_string(),
                None => t,
            };
            let mut cs = t.chars();
            match cs.next() {
                Some(c) => c.to_lowercase().chain(cs).collect(),
                None => "failed".into(),
            }
        }
    }
}

fn ok(v: Value) -> Value {
    Value::Ok(Box::new(v))
}

fn err(text: String) -> Value {
    Value::Err(Box::new(Value::Str(Text::from(text))))
}

fn str_val(s: impl Into<String>) -> Value {
    Value::Str(Text::from(s.into()))
}

fn unit_or(path: &str, r: std::io::Result<()>) -> Value {
    match r {
        Ok(()) => ok(Value::Unit),
        Err(e) => err(error_text(path, &e)),
    }
}

/// `dir` joined with `name` the way `std.path.join` does: one `/` between them.
fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() || dir == "." {
        name.to_string()
    } else if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// The names in `dir`, sorted by their bytes, with the type of each entry as the entry
/// itself says it (a symbolic link is a link, not what it points to).
fn names(dir: &str) -> Result<Vec<(String, std::fs::FileType)>, String> {
    let rd = std::fs::read_dir(if dir.is_empty() { "." } else { dir })
        .map_err(|e| error_text(dir, &e))?;
    entries(dir, rd)
}

/// `names` for `fs.walk`, which never follows a symbolic link: `dir` must be a directory
/// itself, not a link to one, and on Linux it is listed through the directory it was when it
/// was checked (the open file's `/proc/self/fd` entry, after its device and inode were compared
/// with the checked ones), so a link swapped in after the check cannot lead the walk out of a
/// grant (RFC 0011, 11, "walk never follows symbolic links"; 0.9.24, security review G3).
fn names_nofollow(dir: &str) -> Result<Vec<(String, std::fs::FileType)>, String> {
    let at = if dir.is_empty() { "." } else { dir };
    let before = std::fs::symlink_metadata(at).map_err(|e| error_text(dir, &e))?;
    if !before.is_dir() {
        return Err(format!("{dir}: is not a directory"));
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        use std::os::unix::io::AsRawFd;
        let f = std::fs::File::open(at).map_err(|e| error_text(dir, &e))?;
        let m = f.metadata().map_err(|e| error_text(dir, &e))?;
        if (m.dev(), m.ino()) != (before.dev(), before.ino()) {
            return Err(format!("{dir}: changed while it was walked"));
        }
        if let Ok(rd) = std::fs::read_dir(format!("/proc/self/fd/{}", f.as_raw_fd())) {
            return entries(dir, rd);
        }
    }
    names(dir)
}

fn entries(dir: &str, rd: std::fs::ReadDir) -> Result<Vec<(String, std::fs::FileType)>, String> {
    let mut out = vec![];
    for entry in rd {
        let entry = entry.map_err(|e| error_text(dir, &e))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(format!(
                "{}: the name is not valid UTF-8",
                join(dir, &name.to_string_lossy())
            ));
        };
        let ty = entry
            .file_type()
            .map_err(|e| error_text(&join(dir, name), &e))?;
        out.push((name.to_string(), ty));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Every entry under `dir`, depth first, each directory's entries in sorted order, and
/// a directory before what it holds, each as `Ok(path)`. Symbolic links are listed and
/// never followed. A directory below `dir` that cannot be listed is `Ok(path)` and then one
/// `Err("path: why")` where its entries would be, and the walk goes on (programs/DOGFOOD.md,
/// F18; 0.9.13). `dir` itself not being listable is the caller's outer `Err`.
fn walk(dir: &str, ns: Vec<(String, std::fs::FileType)>, out: &mut Vec<Value>) {
    for (name, ty) in ns {
        let p = join(dir, &name);
        out.push(ok(str_val(p.clone())));
        if ty.is_dir() {
            match names_nofollow(&p) {
                Ok(inner) => walk(&p, inner, out),
                Err(e) => out.push(err(e)),
            }
        }
    }
}

fn millis(t: std::io::Result<std::time::SystemTime>) -> i64 {
    t.ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

static TEMP_COUNT: AtomicU64 = AtomicU64::new(0);

/// The directory `fs.temp_dir` creates its directories in: the system's temporary directory
/// (`TMPDIR`) when the run may read `TMPDIR` (`env` is true: no `--allow`, or a grant of
/// `Env` or `Env:TMPDIR`), else `/tmp`. Reading `TMPDIR` is reading the environment, which a
/// `File` grant alone does not allow (proofs/FINDINGS.md, F-16, M1).
pub fn temp_base(env: bool) -> std::path::PathBuf {
    if env {
        std::env::temp_dir()
    } else {
        std::path::PathBuf::from("/tmp")
    }
}

/// 64 random bits from the operating system (`/dev/urandom`, else std's per-process random
/// `RandomState` keys), never from the clock.
fn os_random() -> u64 {
    use std::io::Read as _;
    let mut b = [0u8; 8];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_ok()
    {
        return u64::from_le_bytes(b);
    }
    use std::hash::{BuildHasher as _, Hasher as _};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(TEMP_COUNT.load(Ordering::Relaxed));
    h.finish()
}

/// The directory `fs.temp_dir` would create next: a new name in `base`, unique to this call
/// by a counter and 64 random bits from the operating system (not the clock, which a `File`
/// grant does not allow reading: F-16, M1).
pub fn next_temp_dir(base: &Path) -> std::path::PathBuf {
    let n = TEMP_COUNT.fetch_add(1, Ordering::Relaxed);
    base.join(format!("drics-{:016x}-{n}", os_random()))
}

/// `fs.temp_dir()`: makes a new directory in `base` (`temp_base`).
pub fn temp_dir(base: &Path) -> Value {
    let mut last = None;
    for _ in 0..8 {
        let d = next_temp_dir(base);
        match std::fs::create_dir(&d) {
            Ok(()) => return ok(str_val(d.to_string_lossy().into_owned())),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => {
                return err(error_text(&d.to_string_lossy(), &e));
            }
        }
    }
    let e = last.unwrap_or_else(|| std::io::Error::other("failed"));
    err(error_text(&base.to_string_lossy(), &e))
}

/// Performs the intrinsic `name` (`__fs_list` and the others) on `args`, which the
/// checker has typed. The outer `Err` is a mistake in the call itself (R006).
pub fn call(name: &str, args: Vec<Value>) -> Result<Value, String> {
    let mut strs = vec![];
    let mut bytes: Option<Arc<[u8]>> = None;
    for a in &args {
        match a {
            Value::Str(s) => strs.push(s.as_str().to_string()),
            Value::Bytes(b) => bytes = Some(b.clone()),
            v => {
                return Err(format!(
                    "`{}` needs Str paths, not {}",
                    crate::builtins::public_name(name),
                    v.type_name()
                ));
            }
        }
    }
    let p = strs.first().cloned().unwrap_or_default();
    let q = strs.get(1).cloned().unwrap_or_default();
    Ok(match name {
        "__fs_read_bytes" => match std::fs::read(&p) {
            Ok(b) => ok(Value::Bytes(b.into())),
            Err(e) => err(error_text(&p, &e)),
        },
        "__fs_write_bytes" => {
            let data = bytes.unwrap_or_else(|| Arc::from(&[][..]));
            unit_or(&p, std::fs::write(&p, &data[..]))
        }
        "__fs_append" => {
            use std::io::Write as _;
            let r = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&p)
                .and_then(|mut f| f.write_all(q.as_bytes()));
            unit_or(&p, r)
        }
        "__fs_list" => match names(&p) {
            Ok(ns) => ok(Value::List(Arc::new(
                ns.into_iter().map(|(n, _)| str_val(n)).collect(),
            ))),
            Err(e) => err(e),
        },
        "__fs_walk" => match std::fs::symlink_metadata(&p) {
            Err(e) => err(error_text(&p, &e)),
            Ok(m) if !m.is_dir() => err(format!("{p}: is not a directory")),
            Ok(_) => match names_nofollow(&p) {
                Ok(ns) => {
                    let mut out = vec![];
                    walk(&p, ns, &mut out);
                    ok(Value::List(Arc::new(out)))
                }
                Err(e) => err(e),
            },
        },
        "__fs_stat" => match std::fs::symlink_metadata(&p) {
            Err(e) if e.kind() == ErrorKind::NotFound => ok(Value::None),
            Err(e) => err(error_text(&p, &e)),
            Ok(m) => {
                let link = m.file_type().is_symlink();
                // A link reports what it points to; a broken one is neither file nor dir.
                let target = if link {
                    std::fs::metadata(&p).ok()
                } else {
                    Some(m.clone())
                };
                let (file, dir, size, modified) = match &target {
                    Some(t) => (
                        t.is_file(),
                        t.is_dir(),
                        t.len() as i64,
                        millis(t.modified()),
                    ),
                    None => (false, false, 0, millis(m.modified())),
                };
                ok(Value::Some(Box::new(Value::Tuple(vec![
                    Value::Bool(file),
                    Value::Bool(dir),
                    Value::Bool(link),
                    Value::Int(size),
                    Value::Int(modified),
                ]))))
            }
        },
        "__fs_exists" => Value::Bool(std::fs::symlink_metadata(&p).is_ok()),
        "__fs_make_dir" => unit_or(&p, std::fs::create_dir_all(&p)),
        "__fs_remove" => match std::fs::symlink_metadata(&p) {
            Err(e) => err(error_text(&p, &e)),
            Ok(m) if m.is_dir() => unit_or(&p, std::fs::remove_dir(&p)),
            Ok(_) => unit_or(&p, std::fs::remove_file(&p)),
        },
        // `remove_dir_all` does not follow symbolic links: a link inside the tree is
        // removed, never what it points to.
        "__fs_remove_tree" => match std::fs::symlink_metadata(&p) {
            Err(e) => err(error_text(&p, &e)),
            Ok(m) if m.is_dir() => unit_or(&p, std::fs::remove_dir_all(&p)),
            Ok(_) => unit_or(&p, std::fs::remove_file(&p)),
        },
        "__fs_rename" => match std::fs::rename(&p, &q) {
            Ok(()) => ok(Value::Unit),
            Err(e) => err(format!("{p} -> {q}: {}", reason(&e))),
        },
        "__fs_copy" => {
            if Path::new(&p).is_dir() {
                err(format!("{p}: is a directory"))
            } else {
                match std::fs::copy(&p, &q) {
                    Ok(_) => ok(Value::Unit),
                    Err(e) => err(format!("{p} -> {q}: {}", reason(&e))),
                }
            }
        }
        "__fs_temp_dir" => temp_dir(&temp_base(true)),
        _ => return Err(format!("unknown function `{name}`")),
    })
}
