fn count_matching(path: &str, word: &str) -> Result<i64, String> {
    let text = std::fs::read_to_string(path).map_err(|_| format!("cannot read {}", path))?;
    if text.is_empty() {
        return Ok(0);
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    Ok(lines.iter().filter(|l| l.contains(word)).count() as i64)
}
