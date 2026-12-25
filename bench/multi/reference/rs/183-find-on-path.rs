fn find_on_path(var_name: &str, name: &str) -> Result<String, String> {
    if name.is_empty() || name.contains('/') {
        return Err("bad name".to_string());
    }
    let value = std::env::var(var_name).map_err(|_| format!("{} is not set", var_name))?;
    for entry in value.split(':') {
        let dir = if entry.is_empty() { "." } else { entry };
        let cand = if dir.ends_with('/') { format!("{}{}", dir, name) } else { format!("{}/{}", dir, name) };
        if std::fs::read_to_string(&cand).is_ok() {
            return Ok(cand);
        }
    }
    Err(format!("{} not found", name))
}
