fn sum_from_env(name: &str) -> Result<i64, String> {
    let path = std::env::var(name).map_err(|_| format!("{} is not set", name))?;
    if path.is_empty() {
        return Err(format!("{} is empty", name));
    }
    let text = std::fs::read_to_string(&path).map_err(|_| format!("cannot read {}", path))?;
    let mut total = 0i64;
    for (i, raw) in text.split('\n').enumerate() {
        let line = raw.trim_matches(|c| c == ' ' || c == '\t');
        if line.is_empty() {
            continue;
        }
        let body = line.strip_prefix('-').unwrap_or(line);
        if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("line {}: not a number", i + 1));
        }
        total += line.parse::<i64>().map_err(|_| format!("line {}: not a number", i + 1))?;
    }
    Ok(total)
}
