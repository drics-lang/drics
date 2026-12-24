#[derive(Debug, Clone, PartialEq)]
struct Setting {
    key: String,
    value: String,
}

fn parse_setting(line: &str) -> Result<Setting, String> {
    let (k, v) = line.split_once('=').ok_or("missing =")?;
    let key = k.trim();
    if key.is_empty() {
        return Err("empty key".to_string());
    }
    Ok(Setting { key: key.to_string(), value: v.trim().to_string() })
}
