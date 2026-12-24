use std::collections::HashMap;

fn top_words(text: &str, k: i64) -> Vec<String> {
    if k <= 0 {
        return Vec::new();
    }
    let mut counts: HashMap<String, i64> = HashMap::new();
    for word in text.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()) {
        *counts.entry(word.to_ascii_lowercase()).or_insert(0) += 1;
    }
    let mut words: Vec<(String, i64)> = counts.into_iter().collect();
    words.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    words.into_iter().take(k as usize).map(|(w, _)| w).collect()
}
