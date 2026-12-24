use std::collections::HashSet;

fn dedupe_words(words: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    words
        .iter()
        .filter(|w| seen.insert(w.to_ascii_lowercase()))
        .cloned()
        .collect()
}
