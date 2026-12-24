#[derive(Debug, Clone, PartialEq)]
struct TextStats {
    lines: i64,
    words: i64,
    chars: i64,
}

fn file_stats(path: &str) -> Result<TextStats, String> {
    let text = std::fs::read_to_string(path).map_err(|_| format!("cannot read {}", path))?;
    let mut lines = text.matches('\n').count() as i64;
    if !text.is_empty() && !text.ends_with('\n') {
        lines += 1;
    }
    let words = text
        .split(|c| c == ' ' || c == '\t' || c == '\n' || c == '\r')
        .filter(|w| !w.is_empty())
        .count() as i64;
    Ok(TextStats { lines, words, chars: text.chars().count() as i64 })
}
