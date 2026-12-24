use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Release {
    name: String,
    version: String,
    deps: Vec<String>,
}

fn parse_version(v: &str) -> Result<(i64, i64, i64), String> {
    let parts: Vec<&str> = v.split('.').collect();
    let ok = parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()));
    if !ok {
        return Err(format!("bad version {}", v));
    }
    Ok((parts[0].parse().unwrap(), parts[1].parse().unwrap(), parts[2].parse().unwrap()))
}

fn satisfies(version: &str, constraint: &str) -> Result<bool, String> {
    let v = parse_version(version)?;
    if constraint == "*" {
        return Ok(true);
    }
    let mut all = true;
    for comp in constraint.split(',') {
        let op = [">=", "<=", ">", "<", "=", "^"]
            .iter()
            .find(|op| comp.starts_with(*op))
            .ok_or(format!("bad constraint {}", constraint))?;
        let w = parse_version(&comp[op.len()..])?;
        let holds = match *op {
            ">=" => v >= w,
            "<=" => v <= w,
            ">" => v > w,
            "<" => v < w,
            "=" => v == w,
            _ => {
                let upper = if w.0 > 0 {
                    (w.0 + 1, 0, 0)
                } else if w.1 > 0 {
                    (0, w.1 + 1, 0)
                } else {
                    (0, 0, w.2 + 1)
                };
                v >= w && v < upper
            }
        };
        all = all && holds;
    }
    Ok(all)
}

fn resolve(releases: &[Release], root: &[String]) -> Result<Vec<String>, String> {
    let mut by_name: HashMap<&str, Vec<&Release>> = HashMap::new();
    for r in releases {
        by_name.entry(r.name.as_str()).or_default().push(r);
    }
    let mut chosen: HashMap<String, (&Release, String)> = HashMap::new();
    let mut queue: Vec<(String, String)> = root.iter().map(|r| (r.clone(), "root".to_string())).collect();
    let mut qi = 0;
    while qi < queue.len() {
        let (req, from) = queue[qi].clone();
        qi += 1;
        let parts: Vec<&str> = req.split(' ').collect();
        if parts.len() != 2 || parts[0].is_empty() {
            return Err(format!("bad requirement {}", req));
        }
        let (name, cons) = (parts[0], parts[1]);
        if let Some((rel, by)) = chosen.get(name) {
            if !satisfies(&rel.version, cons)? {
                return Err(format!("conflict: {}@{} chosen by {} does not satisfy {} from {}", name, rel.version, by, cons, from));
            }
            continue;
        }
        let cands = by_name.get(name).ok_or(format!("unknown package {} from {}", name, from))?;
        let mut best: Option<&Release> = None;
        for r in cands {
            if satisfies(&r.version, cons)? {
                let better = match best {
                    None => true,
                    Some(b) => parse_version(&r.version)? > parse_version(&b.version)?,
                };
                if better {
                    best = Some(r);
                }
            }
        }
        let best = best.ok_or(format!("no version of {} satisfies {} from {}", name, cons, from))?;
        chosen.insert(name.to_string(), (best, from));
        for d in &best.deps {
            queue.push((d.clone(), format!("{}@{}", name, best.version)));
        }
    }
    let mut out: Vec<String> = chosen.iter().map(|(n, (r, _))| format!("{}@{}", n, r.version)).collect();
    out.sort_by(|a, b| a.split('@').next().cmp(&b.split('@').next()));
    Ok(out)
}
