use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
struct LogEntry {
    time: i64,
    level: Lvl,
    source: String,
    message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lvl {
    Debug,
    Info,
    Warning,
    Critical,
}

fn parse_log_line(line: &str) -> Result<LogEntry, String> {
    let (t, rest) = line.split_once(' ').ok_or("missing level")?;
    if t.is_empty() || t.len() > 9 || !t.bytes().all(|b| b.is_ascii_digit()) {
        return Err("bad time".to_string());
    }
    let (lv, rest) = rest.split_once(' ').ok_or("missing source")?;
    let level = match lv {
        "DEBUG" => Lvl::Debug,
        "INFO" => Lvl::Info,
        "WARNING" => Lvl::Warning,
        "CRITICAL" => Lvl::Critical,
        _ => return Err(format!("bad level {}", lv)),
    };
    let (src, msg) = rest.split_once(": ").ok_or("missing message")?;
    if src.is_empty() || !src.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err("bad source".to_string());
    }
    Ok(LogEntry { time: t.parse().unwrap(), level, source: src.to_string(), message: msg.to_string() })
}

fn analyze_logs(index_path: &str) -> Result<Vec<String>, String> {
    let index = std::fs::read_to_string(index_path).map_err(|_| format!("cannot read {}", index_path))?;
    let folder = match index_path.rfind('/') {
        Some(i) => &index_path[..=i],
        None => "",
    };
    let mut names: Vec<String> = Vec::new();
    for ln in index.split('\n') {
        let n = ln.trim_matches(|c| c == ' ' || c == '\t');
        if !n.is_empty() && !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    }
    // source -> (entries, warning, critical, first, last)
    let mut stats: BTreeMap<String, (i64, i64, i64, i64, i64)> = BTreeMap::new();
    let mut total = 0;
    for name in &names {
        let text = std::fs::read_to_string(format!("{}{}", folder, name)).map_err(|_| format!("cannot read {}", name))?;
        for (i, ln) in text.split('\n').enumerate() {
            if ln.chars().all(|c| c == ' ') {
                continue;
            }
            let e = parse_log_line(ln).map_err(|m| format!("{}:{}: {}", name, i + 1, m))?;
            let s = stats.entry(e.source.clone()).or_insert((0, 0, 0, e.time, e.time));
            s.0 += 1;
            if e.level == Lvl::Warning {
                s.1 += 1;
            }
            if e.level == Lvl::Critical {
                s.2 += 1;
            }
            s.3 = s.3.min(e.time);
            s.4 = s.4.max(e.time);
            total += 1;
        }
    }
    let mut out: Vec<String> = stats
        .iter()
        .map(|(k, s)| format!("{} entries={} warning={} critical={} first={} last={}", k, s.0, s.1, s.2, s.3, s.4))
        .collect();
    out.push(format!("TOTAL entries={} files={}", total, names.len()));
    Ok(out)
}
