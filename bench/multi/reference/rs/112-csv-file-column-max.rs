fn is_int(s: &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit())
}

fn column_max(path: &str, column: &str) -> Result<i64, String> {
    let text = std::fs::read_to_string(path).map_err(|_| format!("cannot read {}", path))?;
    if text.is_empty() {
        return Err("empty file".to_string());
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    let header: Vec<&str> = lines[0].split(',').map(|h| h.trim_matches(' ')).collect();
    let col = header
        .iter()
        .position(|h| *h == column)
        .ok_or_else(|| format!("no column {}", column))?;
    let mut best: Option<i64> = None;
    for (i, line) in lines.iter().enumerate().skip(1) {
        if line.trim_matches(' ').is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').map(|f| f.trim_matches(' ')).collect();
        if fields.len() != header.len() {
            return Err(format!("line {}: wrong field count", i + 1));
        }
        if !is_int(fields[col]) {
            return Err(format!("line {}: bad number", i + 1));
        }
        let v: i64 = fields[col].parse().map_err(|_| format!("line {}: bad number", i + 1))?;
        best = Some(best.map_or(v, |b| b.max(v)));
    }
    best.ok_or_else(|| "no rows".to_string())
}
