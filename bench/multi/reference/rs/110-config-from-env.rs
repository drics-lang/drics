#[derive(Debug, Clone, PartialEq)]
struct ServerConf {
    host: String,
    port: i64,
    workers: i64,
    debug: bool,
}

fn number_var(name: &str, fallback: i64, lo: i64, hi: i64, what: &str) -> Result<i64, String> {
    let raw = match std::env::var(name) {
        Ok(v) => v,
        Err(_) => return Ok(fallback),
    };
    let raw = raw.trim_matches(' ');
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("bad {}", what));
    }
    let n: i64 = raw.parse().map_err(|_| format!("bad {}", what))?;
    if n < lo || n > hi {
        return Err(format!("{} out of range", what));
    }
    Ok(n)
}

fn conf_from_env(prefix: &str) -> Result<ServerConf, String> {
    let host = match std::env::var(format!("{}HOST", prefix)) {
        Ok(v) => v.trim_matches(' ').to_string(),
        Err(_) => "localhost".to_string(),
    };
    if host.is_empty() {
        return Err("empty host".to_string());
    }
    let port = number_var(&format!("{}PORT", prefix), 8080, 1, 65535, "port")?;
    let workers = number_var(&format!("{}WORKERS", prefix), 4, 1, 64, "workers")?;
    let debug = match std::env::var(format!("{}DEBUG", prefix)) {
        Err(_) => false,
        Ok(v) => match v.trim_matches(' ') {
            "true" | "1" => true,
            "false" | "0" => false,
            _ => return Err("bad debug".to_string()),
        },
    };
    Ok(ServerConf { host, port, workers, debug })
}
