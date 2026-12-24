use std::collections::HashMap;

fn char_histogram(text: &str) -> HashMap<String, i64> {
    let mut counts = HashMap::new();
    for c in text.chars() {
        if c == ' ' || c == '\n' {
            continue;
        }
        *counts.entry(c.to_ascii_lowercase().to_string()).or_insert(0) += 1;
    }
    counts
}
