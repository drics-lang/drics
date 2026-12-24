fn column_total(csv: &str, column: &str) -> Result<i64, String> {
    if csv.trim().is_empty() {
        return Err("empty input".to_string());
    }
    let mut lines = csv.split('\n');
    let header: Vec<&str> = lines.next().unwrap_or("").split(',').map(str::trim).collect();
    let idx = header
        .iter()
        .position(|&h| h == column)
        .ok_or_else(|| format!("no column {column}"))?;
    let mut total = 0;
    for (row, line) in lines.filter(|l| !l.trim().is_empty()).enumerate() {
        let row = row + 1;
        let cell = line
            .split(',')
            .nth(idx)
            .ok_or_else(|| format!("row {row}: missing value"))?;
        total += cell
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("row {row}: not a number"))?;
    }
    Ok(total)
}
