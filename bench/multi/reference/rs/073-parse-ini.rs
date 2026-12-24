use std::collections::HashMap;

fn parse_ini(text: &str) -> Result<HashMap<String, HashMap<String, String>>, String> {
    let mut res: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut section: Option<String> = None;
    for (i, raw) in text.split('\n').enumerate() {
        let no = i + 1;
        let line = raw.trim_matches(' ');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if line.len() < 2 || !line.ends_with(']') {
                return Err(format!("line {}: bad section header", no));
            }
            let name = line[1..line.len() - 1].trim_matches(' ');
            if name.is_empty() {
                return Err(format!("line {}: empty section name", no));
            }
            res.entry(name.to_string()).or_default();
            section = Some(name.to_string());
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("line {}: expected key = value", no));
        };
        let key = k.trim_matches(' ');
        if key.is_empty() {
            return Err(format!("line {}: empty key", no));
        }
        let Some(sec) = &section else {
            return Err(format!("line {}: key outside section", no));
        };
        let m = res.get_mut(sec).unwrap();
        if m.contains_key(key) {
            return Err(format!("line {}: duplicate key {}", no, key));
        }
        m.insert(key.to_string(), v.trim_matches(' ').to_string());
    }
    Ok(res)
}
