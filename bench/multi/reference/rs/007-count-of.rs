fn count_of(items: &[String], target: &str) -> i64 {
    items.iter().filter(|s| s.as_str() == target).count() as i64
}
