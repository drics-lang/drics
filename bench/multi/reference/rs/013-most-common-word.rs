use std::collections::HashMap;

fn most_common_word(text: &str) -> Option<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        let w = word.to_lowercase();
        let c = counts.entry(w.clone()).or_insert(0);
        if *c == 0 {
            order.push(w);
        }
        *c += 1;
    }
    let mut best: Option<String> = None;
    for w in order {
        if best.as_ref().map_or(true, |b| counts[&w] > counts[b]) {
            best = Some(w);
        }
    }
    best
}
