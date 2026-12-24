fn align_columns(rows: &[Vec<String>], aligns: &str) -> Result<Vec<String>, String> {
    if let Some(bad) = aligns.chars().find(|c| !"lrc".contains(*c)) {
        return Err(format!("bad alignment {}", bad));
    }
    let al: Vec<char> = aligns.chars().collect();
    let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut widths = vec![0usize; ncols];
    for r in rows {
        for (j, cell) in r.iter().enumerate() {
            widths[j] = widths[j].max(cell.len());
        }
    }
    let mut out = Vec::new();
    for r in rows {
        let mut cells = Vec::new();
        for j in 0..ncols {
            let cell = r.get(j).map(|s| s.as_str()).unwrap_or("");
            let pad = widths[j] - cell.len();
            let padded = match al.get(j).copied().unwrap_or('l') {
                'l' => format!("{}{}", cell, " ".repeat(pad)),
                'r' => format!("{}{}", " ".repeat(pad), cell),
                _ => format!("{}{}{}", " ".repeat(pad / 2), cell, " ".repeat(pad - pad / 2)),
            };
            cells.push(padded);
        }
        out.push(cells.join("  ").trim_end_matches(' ').to_string());
    }
    Ok(out)
}
