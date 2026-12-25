use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq)]
struct CacheEntry {
    key: String,
    stored_at: i64,
    ttl: i64,
}

fn fresh_keys(entries: &[CacheEntry]) -> Result<Vec<String>, String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    for e in entries {
        if e.ttl < 0 {
            return Err(format!("bad ttl for {}", e.key));
        }
        if e.stored_at > now {
            return Err(format!("entry {} from the future", e.key));
        }
    }
    let mut latest: BTreeMap<&str, &CacheEntry> = BTreeMap::new();
    for e in entries {
        match latest.get(e.key.as_str()) {
            Some(old) if e.stored_at < old.stored_at => {}
            _ => {
                latest.insert(&e.key, e);
            }
        }
    }
    Ok(latest.iter().filter(|(_, e)| now < e.stored_at + e.ttl).map(|(k, _)| k.to_string()).collect())
}
