use std::fs;

#[derive(Debug, Clone, PartialEq)]
struct Config {
    name: String,
    port: i64,
    debug: bool,
}

fn load_config(path: &str) -> Result<Config, String> {
    let text = fs::read_to_string(path).map_err(|_| "cannot read file".to_string())?;
    let (mut name, mut port, mut debug) = (None, None, None);
    for (i, line) in text.split('\n').enumerate() {
        let n = i + 1;
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let (key, value) = match t.split_once('=') {
            Some((k, v)) if !k.trim().is_empty() => (k.trim(), v.trim()),
            _ => return Err(format!("line {n}: expected key = value")),
        };
        match key {
            "name" => name = Some(value.to_string()),
            "port" => match value.parse::<i64>() {
                Ok(p) if (1..=65535).contains(&p) => port = Some(p),
                _ => return Err(format!("line {n}: invalid port")),
            },
            "debug" => match value {
                "true" => debug = Some(true),
                "false" => debug = Some(false),
                _ => return Err(format!("line {n}: invalid bool")),
            },
            _ => return Err(format!("line {n}: unknown key {key}")),
        }
    }
    Ok(Config {
        name: name.ok_or("missing key name")?,
        port: port.ok_or("missing key port")?,
        debug: debug.ok_or("missing key debug")?,
    })
}
