fn count_words(text: &str) -> i64 {
    text.split(' ').filter(|w| !w.is_empty()).count() as i64
}
