use std::env;

fn port_from_env(name: &str) -> Result<i64, String> {
    let Ok(value) = env::var(name) else {
        return Ok(8080);
    };
    let port: i64 = value.trim().parse().map_err(|_| "invalid port".to_string())?;
    if !(1..=65535).contains(&port) {
        return Err("port out of range".to_string());
    }
    Ok(port)
}
