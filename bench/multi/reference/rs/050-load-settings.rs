use std::collections::HashMap;

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn expand_vars(text: &str, lookup: impl Fn(&str) -> Option<String>) -> Result<String, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && chars.get(i + 1) == Some(&'$') {
            out.push('$');
            i += 2;
        } else if chars[i] == '$' && chars.get(i + 1) == Some(&'{') {
            let Some(len) = chars[i + 2..].iter().position(|&c| c == '}') else {
                return Err(format!("unclosed ${{ at {i}"));
            };
            let name: String = chars[i + 2..i + 2 + len].iter().collect();
            if !valid_name(&name) {
                return Err(format!("bad variable name: \"{name}\""));
            }
            out.push_str(&lookup(&name).ok_or_else(|| format!("undefined variable: {name}"))?);
            i += len + 3;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    Ok(out)
}

fn load_settings(path: &str) -> Result<HashMap<String, String>, String> {
    let text = std::fs::read_to_string(path).map_err(|_| format!("cannot read {path}"))?;
    let mut settings: HashMap<String, String> = HashMap::new();
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=').ok_or_else(|| format!("line {n}: missing ="))?;
        let key = key.trim();
        if !valid_name(key) {
            return Err(format!("line {n}: bad key: \"{key}\""));
        }
        let value = expand_vars(value.trim(), |name| {
            settings.get(name).cloned().or_else(|| std::env::var(name).ok())
        })
        .map_err(|e| format!("line {n}: {e}"))?;
        settings.insert(key.to_string(), value);
    }
    Ok(settings)
}
