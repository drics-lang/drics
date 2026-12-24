use std::collections::HashSet;

fn first_repeated(items: &[String]) -> Option<String> {
    let mut seen = HashSet::new();
    items.iter().find(|s| !seen.insert(s.as_str())).cloned()
}
