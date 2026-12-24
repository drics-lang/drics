use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Pair {
    name: String,
    value: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Request {
    method: String,
    path: String,
    query: Vec<Pair>,
    version: String,
    headers: Vec<Pair>,
    body: String,
}

fn decode(s: &str) -> Result<String, String> {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                out.push(' ');
                i += 1;
            }
            b'%' => {
                let code = if i + 2 < b.len() + 0 && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
                    u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap()
                } else {
                    0
                };
                if !(32..=126).contains(&code) {
                    return Err("bad escape in query".to_string());
                }
                out.push(code as char);
                i += 3;
            }
            c => {
                out.push(c as char);
                i += 1;
            }
        }
    }
    Ok(out)
}

fn parse_query(query: &str) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    for piece in query.split('&') {
        if piece.is_empty() {
            continue;
        }
        let (k, v) = piece.split_once('=').unwrap_or((piece, ""));
        let k = decode(k)?;
        let v = decode(v)?;
        if k.is_empty() {
            return Err("empty key in query".to_string());
        }
        out.insert(k, v);
    }
    Ok(out)
}

fn sorted_pairs(m: HashMap<String, String>) -> Vec<Pair> {
    let mut v: Vec<Pair> = m.into_iter().map(|(name, value)| Pair { name, value }).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

fn parse_request(text: &str) -> Result<Request, String> {
    let (head, body) = text.split_once("\r\n\r\n").ok_or("incomplete headers")?;
    let lines: Vec<&str> = head.split("\r\n").collect();
    let parts: Vec<&str> = lines[0].split(' ').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
        return Err("bad request line".to_string());
    }
    let (method, target, version) = (parts[0], parts[1], parts[2]);
    if !method.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err("bad method".to_string());
    }
    if !target.starts_with('/') {
        return Err("bad target".to_string());
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p, parse_query(q)?),
        None => (target, HashMap::new()),
    };
    if version != "HTTP/1.0" && version != "HTTP/1.1" {
        return Err("bad version".to_string());
    }
    let mut headers: HashMap<String, String> = HashMap::new();
    for (i, ln) in lines.iter().enumerate().skip(1) {
        let (name, val) = match ln.split_once(':') {
            Some(nv) if !nv.0.is_empty() && nv.0.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') => nv,
            _ => return Err(format!("bad header at line {}", i + 1)),
        };
        let val = val.trim_matches(|c| c == ' ' || c == '\t');
        headers
            .entry(name.to_ascii_lowercase())
            .and_modify(|e| {
                e.push_str(", ");
                e.push_str(val);
            })
            .or_insert(val.to_string());
    }
    if version == "HTTP/1.1" && !headers.contains_key("host") {
        return Err("missing host".to_string());
    }
    match headers.get("content-length") {
        Some(cl) => {
            if cl.is_empty() || cl.len() > 9 || !cl.bytes().all(|b| b.is_ascii_digit()) {
                return Err("bad content-length".to_string());
            }
            let n: usize = cl.parse().unwrap();
            if body.len() < n {
                return Err("body too short".to_string());
            }
            if body.len() > n {
                return Err("body too long".to_string());
            }
        }
        None => {
            if !body.is_empty() {
                return Err("body without content-length".to_string());
            }
        }
    }
    Ok(Request {
        method: method.to_string(),
        path: path.to_string(),
        query: sorted_pairs(query),
        version: version.to_string(),
        headers: sorted_pairs(headers),
        body: body.to_string(),
    })
}
