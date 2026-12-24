fn bucket(flag: &str, user: &str) -> i64 {
    let mut h: i64 = 0;
    for c in format!("{}:{}", flag, user).chars() {
        h = (h * 31 + c as i64) % 1000003;
    }
    h % 100
}

fn eval_rule(flag: &str, rule: &str, user: &str, groups: &[String]) -> Result<bool, String> {
    let mut all = true;
    for clause in rule.split(';') {
        let (neg, body) = match clause.strip_prefix('!') {
            Some(b) => (true, b),
            None => (false, clause),
        };
        let holds = if body.is_empty() {
            return Err("empty clause".to_string());
        } else if body == "on" {
            true
        } else if body == "off" {
            false
        } else if let Some(names) = body.strip_prefix("users:") {
            let ns: Vec<&str> = names.split('|').collect();
            if ns.iter().any(|n| n.is_empty()) {
                return Err("empty name in users".to_string());
            }
            ns.contains(&user)
        } else if let Some(names) = body.strip_prefix("groups:") {
            let ns: Vec<&str> = names.split('|').collect();
            if ns.iter().any(|n| n.is_empty()) {
                return Err("empty name in groups".to_string());
            }
            let set: std::collections::HashSet<&str> = ns.into_iter().collect();
            groups.iter().any(|g| set.contains(g.as_str()))
        } else if let Some(n) = body.strip_prefix("percent:") {
            let ok = !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit());
            let v: i64 = if ok { n.parse().unwrap() } else { 999 };
            if v > 100 {
                return Err(format!("bad percent {}", n));
            }
            bucket(flag, user) < v
        } else {
            return Err(format!("unknown clause {}", body));
        };
        all = all && (holds != neg);
    }
    Ok(all)
}

fn enabled_flags(flags: &[String], user: &str, groups: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for f in flags {
        if out.contains(f) {
            continue;
        }
        let rule = match std::env::var(format!("DRICSBENCH_FLAG_{}", f.to_uppercase())) {
            Ok(r) => r,
            Err(_) => continue,
        };
        if eval_rule(f, &rule, user, groups).map_err(|m| format!("{}: {}", f, m))? {
            out.push(f.clone());
        }
    }
    Ok(out)
}
