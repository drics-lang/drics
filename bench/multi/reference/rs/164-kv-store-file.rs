use std::collections::HashMap;

fn is_int(s: &str) -> bool {
    let d = s.strip_prefix('-').unwrap_or(s);
    !d.is_empty() && d.len() <= 12 && d.bytes().all(|b| b.is_ascii_digit())
}

fn set_key(store: &mut HashMap<String, String>, tx: &mut [HashMap<String, Option<String>>], k: &str, v: Option<String>) {
    if let Some(top) = tx.last_mut() {
        if !top.contains_key(k) {
            top.insert(k.to_string(), store.get(k).cloned());
        }
    }
    match v {
        Some(v) => {
            store.insert(k.to_string(), v);
        }
        None => {
            store.remove(k);
        }
    }
}

fn apply_commands(lines: &[String]) -> Result<HashMap<String, String>, String> {
    let mut store: HashMap<String, String> = HashMap::new();
    let mut tx: Vec<HashMap<String, Option<String>>> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let no = i + 1;
        let bad = || format!("line {}: bad command", no);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.as_str() {
            "begin" => {
                tx.push(HashMap::new());
                continue;
            }
            "commit" | "rollback" => {
                let top = tx.pop().ok_or(format!("line {}: no transaction", no))?;
                if line == "rollback" {
                    for (k, old) in top {
                        match old {
                            Some(v) => {
                                store.insert(k, v);
                            }
                            None => {
                                store.remove(&k);
                            }
                        }
                    }
                } else if let Some(outer) = tx.last_mut() {
                    for (k, old) in top {
                        outer.entry(k).or_insert(old);
                    }
                }
                continue;
            }
            _ => {}
        }
        let (cmd, rest) = line.split_once(' ').ok_or_else(bad)?;
        match cmd {
            "set" => {
                let (k, v) = rest.split_once(' ').ok_or_else(bad)?;
                if k.is_empty() {
                    return Err(bad());
                }
                set_key(&mut store, &mut tx, k, Some(v.to_string()));
            }
            "del" => {
                if rest.is_empty() || rest.contains(' ') {
                    return Err(bad());
                }
                set_key(&mut store, &mut tx, rest, None);
            }
            "incr" => {
                let (k, n) = rest.split_once(' ').ok_or_else(bad)?;
                if k.is_empty() || !is_int(n) {
                    return Err(bad());
                }
                let cur = store.get(k).cloned().unwrap_or("0".to_string());
                if !is_int(&cur) {
                    return Err(format!("line {}: not an integer: {}", no, k));
                }
                let sum = cur.parse::<i64>().unwrap() + n.parse::<i64>().unwrap();
                set_key(&mut store, &mut tx, k, Some(sum.to_string()));
            }
            _ => return Err(bad()),
        }
    }
    if !tx.is_empty() {
        return Err("unclosed transaction".to_string());
    }
    Ok(store)
}

fn replay(commands_path: &str, snapshot_path: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(commands_path).map_err(|_| format!("cannot read {}", commands_path))?;
    let mut lines: Vec<String> = text.split('\n').map(|s| s.to_string()).collect();
    if lines.last().map(|s| s.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    let store = apply_commands(&lines)?;
    let mut keys: Vec<&String> = store.keys().collect();
    keys.sort();
    let snap: String = keys.iter().map(|k| format!("{}={}\n", k, store[*k])).collect();
    std::fs::write(snapshot_path, &snap).map_err(|_| format!("cannot write {}", snapshot_path))?;
    std::fs::read_to_string(snapshot_path).map_err(|_| format!("cannot read {}", snapshot_path))
}
