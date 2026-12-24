fn censor(text: &str, banned: &[String]) -> String {
    let banned: Vec<String> = banned.iter().map(|b| b.to_lowercase()).collect();
    text.split(' ')
        .map(|w| {
            if banned.contains(&w.to_lowercase()) {
                "*".repeat(w.chars().count())
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
