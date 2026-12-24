use std::collections::HashMap;

fn chain_of(managers: &HashMap<String, String>, name: &str) -> Option<Vec<String>> {
    if !managers.contains_key(name) && !managers.values().any(|v| v == name) {
        return None;
    }
    let mut chain = vec![name.to_string()];
    let mut cur = name.to_string();
    while let Some(next) = managers.get(&cur) {
        if chain.contains(next) {
            return None;
        }
        chain.push(next.clone());
        cur = next.clone();
    }
    Some(chain)
}

fn lowest_common(managers: &HashMap<String, String>, a: &str, b: &str) -> Option<String> {
    let ca = chain_of(managers, a)?;
    let cb = chain_of(managers, b)?;
    ca.into_iter().find(|p| cb.contains(p))
}
