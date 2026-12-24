use std::path::Path;

fn walk(dir: &Path, rel: &str, ext: &Option<String>, out: &mut Vec<(String, u64)>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let md = std::fs::symlink_metadata(e.path())?;
        let r = if rel.is_empty() { name.clone() } else { format!("{}/{}", rel, name) };
        if md.file_type().is_symlink() {
            continue;
        }
        if md.is_dir() {
            let _ = walk(&e.path(), &r, ext, out);
        } else if md.is_file() && ext.as_ref().map_or(true, |x| name.ends_with(x.as_str())) {
            out.push((r, md.len()));
        }
    }
    Ok(())
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() {
        eprintln!("usage: PROG ROOT [--ext EXT]");
        std::process::exit(1);
    }
    let ext = if argv.len() == 3 && argv[1] == "--ext" { Some(argv[2].clone()) } else { None };
    let root = Path::new(&argv[0]);
    let mut out = Vec::new();
    if !root.is_dir() || walk(root, "", &ext, &mut out).is_err() {
        eprintln!("cannot read directory {}", argv[0]);
        std::process::exit(1);
    }
    out.sort();
    let mut s = String::new();
    for (p, n) in &out {
        s.push_str(&format!("{}\t{}\n", p, n));
    }
    s.push_str(&format!("total: {} files, {} bytes\n", out.len(), out.iter().map(|x| x.1).sum::<u64>()));
    print!("{}", s);
}
