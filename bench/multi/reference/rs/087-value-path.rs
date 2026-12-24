use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Num(i64),
    Text(String),
    Arr(Vec<Value>),
    Obj(HashMap<String, Value>),
}

fn segment_index(seg: &str) -> Option<usize> {
    if seg.is_empty() || !seg.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if seg.len() > 1 && seg.starts_with('0') {
        return None;
    }
    seg.parse::<usize>().ok()
}

fn value_at(v: &Value, path: &str) -> Option<Value> {
    if path.is_empty() {
        return Some(v.clone());
    }
    let mut cur = v;
    for seg in path.split('.') {
        cur = match cur {
            Value::Obj(m) => m.get(seg)?,
            Value::Arr(items) => items.get(segment_index(seg)?)?,
            _ => return None,
        };
    }
    Some(cur.clone())
}
