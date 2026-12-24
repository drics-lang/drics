fn reverse_words(text: &str) -> String {
    text.split(' ')
        .filter(|w| !w.is_empty())
        .rev()
        .collect::<Vec<_>>()
        .join(" ")
}
