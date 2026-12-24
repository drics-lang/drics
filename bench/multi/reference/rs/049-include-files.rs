fn include_target(line: &str) -> Option<String> {
    let rest = line.strip_prefix("#include ")?;
    let target = rest.trim_matches([' ', '\t']);
    if target.is_empty() || target.chars().any(char::is_whitespace) {
        None
    } else {
        Some(target.to_string())
    }
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap()
}

fn expand_file(path: &str, text: &str, chain: &mut Vec<String>, out: &mut String) -> Result<(), String> {
    let dir = &path[..path.rfind('/').map_or(0, |i| i + 1)];
    for (i, line) in text.lines().enumerate() {
        let Some(target) = include_target(line) else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let tpath = format!("{dir}{target}");
        if chain.contains(&tpath) {
            let names: Vec<&str> = chain.iter().map(|p| name(p)).collect();
            return Err(format!("include cycle: {} -> {}", names.join(" -> "), name(&tpath)));
        }
        let Ok(sub) = std::fs::read_to_string(&tpath) else {
            return Err(format!("{} line {}: cannot include {}", name(path), i + 1, target));
        };
        chain.push(tpath.clone());
        expand_file(&tpath, &sub, chain, out)?;
        chain.pop();
    }
    Ok(())
}

fn expand(path: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|_| format!("cannot read {}", name(path)))?;
    let mut out = String::new();
    expand_file(path, &text, &mut vec![path.to_string()], &mut out)?;
    Ok(out)
}
