use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    category: String,
    amount: i64,
}

fn group_by_category(entries: &[Entry]) -> HashMap<String, Vec<i64>> {
    let mut out: HashMap<String, Vec<i64>> = HashMap::new();
    for e in entries {
        out.entry(e.category.clone()).or_default().push(e.amount);
    }
    out
}
