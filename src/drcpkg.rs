//! `.drcpkg`, the source archive of a package (RFC 0012, A.7 [pkg.archive]).
//!
//! A header, `drcpkg 1\n`, then the files in byte order of their paths, each as the
//! path's length (4 bytes, big-endian), the path, the content's length (8 bytes,
//! big-endian) and the content. No compression, timestamps, owners, modes or links, so
//! a package has one archive and one hash. Paths are relative and `/`-separated, with
//! no `..`, `.` or empty segment, no `\`, no NUL, and no two that differ only by case.
//! Only `drics.toml`, `.drc` files, `README.md`, `LICENSE*`, `NOTICE` and files under
//! `data/` are packed, at most [`LIMIT`] bytes in all; in every file but those under
//! `data/`, `\r\n` line ends are packed as `\n`.

use std::path::Path;

/// The header of every archive.
pub const MAGIC: &[u8] = b"drcpkg 1\n";
/// The most bytes of content a package may have (RFC 0012, A.7: 10 MB).
pub const LIMIT: u64 = 10_000_000;

/// Whether a path, already checked to be well formed, is a file the archive may hold.
pub fn allowed(path: &str) -> bool {
    let top = !path.contains('/');
    path.ends_with(".drc")
        || path.starts_with("data/")
        || (top
            && (path == "drics.toml"
                || path == "README.md"
                || path == "NOTICE"
                || path.starts_with("LICENSE")))
}

/// Why a path cannot be in an archive, if it cannot.
pub fn bad_path(path: &str) -> Option<&'static str> {
    if path.is_empty() {
        return Some("is empty");
    }
    if path.contains('\\') {
        return Some("has a `\\`");
    }
    if path.contains('\0') {
        return Some("has a NUL");
    }
    if path.starts_with('/') {
        return Some("is absolute");
    }
    for seg in path.split('/') {
        match seg {
            "" => return Some("has an empty segment"),
            "." | ".." => return Some("has a `.` or `..` segment"),
            _ => {}
        }
    }
    None
}

/// The files of the package in `dir` that the archive holds, as (path, content), in byte
/// order of their paths. Hidden files and directories (`.git`), `target/` and `vendor/`
/// are not looked at; any other file that is not [`allowed`] is left out.
pub fn files(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = vec![];
    walk(dir, "", &mut out)?;
    out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    check(&out)?;
    Ok(out)
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("cannot read `{prefix}`: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read `{prefix}`: {e}"))?;
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            return Err(format!(
                "a file name under `{prefix}` is not UTF-8: {:?}",
                entry.file_name()
            ));
        };
        if name.starts_with('.') || (prefix.is_empty() && (name == "target" || name == "vendor")) {
            continue;
        }
        let path = format!("{prefix}{name}");
        let kind = entry
            .file_type()
            .map_err(|e| format!("cannot read `{path}`: {e}"))?;
        if kind.is_symlink() {
            if allowed(&path) {
                return Err(format!("`{path}` is a symbolic link"));
            }
            continue;
        }
        if kind.is_dir() {
            walk(&entry.path(), &format!("{path}/"), out)?;
        } else if allowed(&path) {
            if let Some(why) = bad_path(&path) {
                return Err(format!("the path `{path}` {why}"));
            }
            let bytes =
                std::fs::read(entry.path()).map_err(|e| format!("cannot read `{path}`: {e}"))?;
            out.push((path.clone(), text_lf(&path, bytes)));
        }
    }
    Ok(())
}

/// True for a path that packing never looks at, as [`files`] walks a directory: under a
/// hidden file or directory (`.git`), or under `target/` or `vendor/` at the top.
pub fn skipped(path: &str) -> bool {
    let mut parts = path.split('/');
    let first = parts.next().unwrap_or("");
    first == "target" || first == "vendor" || path.split('/').any(|p| p.starts_with('.'))
}

/// One entry of a git tree, for [`from_tree`].
pub enum TreeItem {
    /// A file, with a function that reads its bytes (only called for files that are kept).
    File(Box<dyn FnOnce() -> Result<Vec<u8>, String>>),
    Link,
    /// A submodule: a checkout has an empty directory there, which packing leaves out.
    Submodule,
}

/// The files of a package from the entries of a git tree (path, item), by the same rules
/// as [`files`] on a checkout of it, so a commit packs to the same archive and hash as the
/// directory it checks out to.
pub fn from_tree(items: Vec<(String, TreeItem)>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = vec![];
    let mut total = 0u64;
    for (path, item) in items {
        if skipped(&path) {
            continue;
        }
        match item {
            TreeItem::Submodule => {}
            TreeItem::Link => {
                if allowed(&path) {
                    return Err(format!("`{path}` is a symbolic link"));
                }
            }
            TreeItem::File(read) => {
                if !allowed(&path) {
                    continue;
                }
                if let Some(why) = bad_path(&path) {
                    return Err(format!("the path `{path}` {why}"));
                }
                let bytes = read()?;
                total += bytes.len() as u64;
                if total > LIMIT {
                    return Err(format!("its files are over the limit of {LIMIT} bytes"));
                }
                out.push((path.clone(), text_lf(&path, bytes)));
            }
        }
    }
    out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    check(&out)?;
    Ok(out)
}

/// The text files of a package (all but `data/`) are packed with `\n` line ends, so a
/// checkout that writes `\r\n` (git on Windows) packs to the same archive and hash.
fn text_lf(path: &str, bytes: Vec<u8>) -> Vec<u8> {
    if path.starts_with("data/") || !bytes.contains(&b'\r') {
        return bytes;
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut it = bytes.iter().peekable();
    while let Some(&b) = it.next() {
        if b == b'\r' && it.peek() == Some(&&b'\n') {
            continue;
        }
        out.push(b);
    }
    out
}

/// The rules every archive's file list keeps: allowed, well-formed paths, strictly in
/// byte order (so no duplicates), none differing from another only by case, and within
/// the size limit.
fn check(files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let mut total = 0u64;
    let mut lower = std::collections::HashMap::new();
    for (k, (path, bytes)) in files.iter().enumerate() {
        if let Some(why) = bad_path(path) {
            return Err(format!("the path `{path}` {why}"));
        }
        if !allowed(path) {
            return Err(format!("`{path}` is not a file a package may hold"));
        }
        if k > 0 && files[k - 1].0.as_bytes() >= path.as_bytes() {
            return Err(format!("`{path}` is out of order or given twice"));
        }
        if let Some(other) = lower.insert(path.to_lowercase(), path) {
            return Err(format!("`{other}` and `{path}` differ only by case"));
        }
        total += bytes.len() as u64;
    }
    if total > LIMIT {
        return Err(format!(
            "its files are {total} bytes, over the limit of {LIMIT}"
        ));
    }
    if !files.iter().any(|(p, _)| p == "drics.toml") {
        return Err("it has no drics.toml".to_string());
    }
    Ok(())
}

/// The archive of the files, which [`files`] gives in order.
pub fn pack(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for (path, bytes) in files {
        out.extend((path.len() as u32).to_be_bytes());
        out.extend(path.as_bytes());
        out.extend((bytes.len() as u64).to_be_bytes());
        out.extend(bytes);
    }
    out
}

/// The files of an archive, checked by the same rules as packing; any other byte
/// sequence is an error (E289).
pub fn unpack(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut rest = data
        .strip_prefix(MAGIC)
        .ok_or("it does not start with `drcpkg 1`")?;
    let mut out = vec![];
    while !rest.is_empty() {
        let (n, r) = take(rest, 4)?;
        let n = u32::from_be_bytes(n.try_into().unwrap()) as usize;
        let (path, r) = take(r, n)?;
        let path = std::str::from_utf8(path)
            .map_err(|_| "a path is not UTF-8".to_string())?
            .to_string();
        let (len, r) = take(r, 8)?;
        let len = u64::from_be_bytes(len.try_into().unwrap());
        if len > LIMIT {
            return Err(format!(
                "`{path}` is {len} bytes, over the limit of {LIMIT}"
            ));
        }
        let (bytes, r) = take(r, len as usize)?;
        out.push((path, bytes.to_vec()));
        rest = r;
    }
    check(&out)?;
    Ok(out)
}

fn take(data: &[u8], n: usize) -> Result<(&[u8], &[u8]), String> {
    if data.len() < n {
        return Err("it ends in the middle of a file".to_string());
    }
    Ok(data.split_at(n))
}

/// `sha256:` and the hex SHA-256 of the archive: the hash in `drics.lock`.
pub fn hash(archive: &[u8]) -> String {
    let hex: String = crate::stdcrypto::sha256(archive)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{hex}")
}
