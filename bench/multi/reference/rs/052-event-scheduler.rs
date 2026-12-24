use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug, Clone, PartialEq)]
struct Event {
    time: i64,
    name: String,
}

fn simulate(start: &[Event], handler: impl Fn(&Event) -> Vec<Event>, limit: i64) -> Result<Vec<String>, String> {
    assert!(limit > 0, "limit must be positive");
    let mut pending = BinaryHeap::new();
    let mut seq = 0u64;
    for e in start {
        pending.push(Reverse((e.time, seq, e.name.clone())));
        seq += 1;
    }
    let mut log = Vec::new();
    let mut taken = 0;
    while let Some(Reverse((time, _, name))) = pending.pop() {
        if taken == limit {
            return Err(format!("stopped after {limit} events"));
        }
        taken += 1;
        log.push(format!("{time} {name}"));
        let event = Event { time, name };
        for next in handler(&event) {
            if next.time < time {
                return Err(format!("{} at {} schedules {} at {} in the past", event.name, time, next.name, next.time));
            }
            pending.push(Reverse((next.time, seq, next.name)));
            seq += 1;
        }
    }
    Ok(log)
}
