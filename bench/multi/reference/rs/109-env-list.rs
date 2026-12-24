fn env_list(name: &str, fallback: &[String]) -> Vec<String> {
    match std::env::var(name) {
        Ok(value) => value
            .split(',')
            .map(|item| item.trim_matches(' ').to_string())
            .filter(|item| !item.is_empty())
            .collect(),
        Err(_) => fallback.to_vec(),
    }
}
