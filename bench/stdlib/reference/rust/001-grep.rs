use std::io::Write;

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let (mut i_flag, mut n_flag, mut v_flag, mut c_flag) = (false, false, false, false);
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "-i" => i_flag = true,
            "-n" => n_flag = true,
            "-v" => v_flag = true,
            "-c" => c_flag = true,
            a if a.starts_with('-') && a.len() > 1 => {
                eprintln!("grep: unknown option {}", a);
                std::process::exit(2);
            }
            _ => break,
        }
        i += 1;
    }
    if argv.len() < i + 2 {
        eprintln!("usage: grep [-i] [-n] [-v] [-c] PATTERN FILE...");
        std::process::exit(2);
    }
    let fold = |s: &str| if i_flag { s.to_ascii_lowercase() } else { s.to_string() };
    let pat = fold(&argv[i]);
    let files = &argv[i + 1..];
    let multi = files.len() > 1;
    let mut out = String::new();
    let (mut selected, mut bad) = (0usize, false);
    for name in files {
        let text = match std::fs::read(name) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(_) => {
                eprintln!("grep: {}: cannot read", name);
                bad = true;
                continue;
            }
        };
        let mut lines: Vec<&str> = text.split('\n').collect();
        if text.ends_with('\n') || text.is_empty() {
            lines.pop();
        }
        let mut count = 0;
        for (n, line) in lines.iter().enumerate() {
            if fold(line).contains(&pat) != v_flag {
                count += 1;
                if !c_flag {
                    if multi {
                        out.push_str(name);
                        out.push(':');
                    }
                    if n_flag {
                        out.push_str(&format!("{}:", n + 1));
                    }
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
        if c_flag {
            if multi {
                out.push_str(&format!("{}:", name));
            }
            out.push_str(&format!("{}\n", count));
        }
        selected += count;
    }
    std::io::stdout().write_all(out.as_bytes()).unwrap();
    std::process::exit(if bad { 2 } else if selected > 0 { 0 } else { 1 });
}
