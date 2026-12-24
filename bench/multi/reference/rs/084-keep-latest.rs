use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Event {
    id: String,
    ts: i64,
    payload: String,
}

fn keep_latest(events: &[Event]) -> Vec<Event> {
    let mut latest: HashMap<&str, &Event> = HashMap::new();
    for e in events {
        match latest.get(e.id.as_str()) {
            Some(old) if e.ts < old.ts => {}
            _ => {
                latest.insert(e.id.as_str(), e);
            }
        }
    }
    let mut out: Vec<Event> = latest.into_values().cloned().collect();
    out.sort_by(|a, b| a.ts.cmp(&b.ts).then_with(|| a.id.cmp(&b.id)));
    out
}
