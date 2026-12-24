use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Raw(String),
    Subst(String, Vec<String>),
    Each(String, String, Vec<Node>),
}

#[derive(Debug, Clone, PartialEq)]
enum Val {
    Word(String),
    Words(Vec<String>),
}

fn is_ident(s: &str) -> bool {
    let mut first = true;
    for c in s.chars() {
        let ok = c.is_ascii_lowercase() || c == '_' || (!first && c.is_ascii_digit());
        if !ok {
            return false;
        }
        first = false;
    }
    !first
}

fn find_pair(cs: &[char], a: char, b: char, start: usize) -> Option<usize> {
    let mut j = start;
    while j + 1 < cs.len() {
        if cs[j] == a && cs[j + 1] == b {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn parse_template(src: &str) -> Result<Vec<Node>, String> {
    let cs: Vec<char> = src.chars().collect();
    let mut stack: Vec<Vec<Node>> = vec![Vec::new()];
    let mut opens: Vec<(usize, String, String)> = Vec::new();
    let mut raw = String::new();
    let mut i = 0;
    while i < cs.len() {
        let is_tag = i + 1 < cs.len() && cs[i] == '{' && (cs[i + 1] == '{' || cs[i + 1] == '%');
        if !is_tag {
            raw.push(cs[i]);
            i += 1;
            continue;
        }
        if !raw.is_empty() {
            stack.last_mut().unwrap().push(Node::Raw(std::mem::take(&mut raw)));
        }
        let subst = cs[i + 1] == '{';
        let close = if subst { '}' } else { '%' };
        let j = match find_pair(&cs, close, '}', i + 2) {
            Some(j) => j,
            None => return Err(format!("unclosed tag at {}", i)),
        };
        let inner: String = cs[i + 2..j].iter().collect();
        if subst {
            let parts: Vec<String> = inner.split('|').map(|p| p.trim_matches(' ').to_string()).collect();
            if !parts.iter().all(|p| is_ident(p)) {
                return Err(format!("bad tag at {}", i));
            }
            stack.last_mut().unwrap().push(Node::Subst(parts[0].clone(), parts[1..].to_vec()));
        } else {
            let words: Vec<&str> = inner.split(' ').filter(|w| !w.is_empty()).collect();
            if words.len() == 4 && words[0] == "for" && words[2] == "in" && is_ident(words[1]) && is_ident(words[3]) {
                opens.push((i, words[1].to_string(), words[3].to_string()));
                stack.push(Vec::new());
            } else if words == ["endfor"] {
                let (_, item, source) = match opens.pop() {
                    Some(o) => o,
                    None => return Err(format!("unexpected endfor at {}", i)),
                };
                let body = stack.pop().unwrap();
                stack.last_mut().unwrap().push(Node::Each(item, source, body));
            } else {
                return Err(format!("bad tag at {}", i));
            }
        }
        i = j + 2;
    }
    if !raw.is_empty() {
        stack.last_mut().unwrap().push(Node::Raw(raw));
    }
    if let Some((at, _, _)) = opens.last() {
        return Err(format!("unclosed for at {}", at));
    }
    Ok(stack.pop().unwrap())
}

fn lookup(name: &str, scopes: &[(String, Val)], ctx: &HashMap<String, Val>) -> Result<Val, String> {
    for (n, v) in scopes.iter().rev() {
        if n == name {
            return Ok(v.clone());
        }
    }
    ctx.get(name).cloned().ok_or_else(|| format!("unknown variable {}", name))
}

fn apply_filter(f: &str, v: Val) -> Result<Val, String> {
    match f {
        "upper" | "lower" | "trim" => match v {
            Val::Word(t) => Ok(Val::Word(match f {
                "upper" => t.to_ascii_uppercase(),
                "lower" => t.to_ascii_lowercase(),
                _ => t.trim_matches(' ').to_string(),
            })),
            Val::Words(_) => Err(format!("filter {} needs text", f)),
        },
        "len" => Ok(Val::Word(match v {
            Val::Word(t) => t.chars().count().to_string(),
            Val::Words(xs) => xs.len().to_string(),
        })),
        "join" => match v {
            Val::Words(xs) => Ok(Val::Word(xs.join(", "))),
            Val::Word(_) => Err("filter join needs a list".to_string()),
        },
        _ => Err(format!("unknown filter {}", f)),
    }
}

fn render_into(nodes: &[Node], ctx: &HashMap<String, Val>, scopes: &mut Vec<(String, Val)>, out: &mut String) -> Result<(), String> {
    for nd in nodes {
        match nd {
            Node::Raw(t) => out.push_str(t),
            Node::Subst(name, filters) => {
                let mut v = lookup(name, scopes, ctx)?;
                for f in filters {
                    v = apply_filter(f, v)?;
                }
                match v {
                    Val::Word(t) => out.push_str(&t),
                    Val::Words(_) => return Err(format!("not text: {}", name)),
                }
            }
            Node::Each(item, source, body) => {
                let items = match lookup(source, scopes, ctx)? {
                    Val::Words(xs) => xs,
                    Val::Word(_) => return Err(format!("not a list: {}", source)),
                };
                for it in items {
                    scopes.push((item.clone(), Val::Word(it)));
                    let r = render_into(body, ctx, scopes, out);
                    scopes.pop();
                    r?;
                }
            }
        }
    }
    Ok(())
}

fn render(nodes: &[Node], ctx: &HashMap<String, Val>) -> Result<String, String> {
    let mut out = String::new();
    render_into(nodes, ctx, &mut Vec::new(), &mut out)?;
    Ok(out)
}

fn render_template(src: &str, ctx: &HashMap<String, Val>) -> Result<String, String> {
    let nodes = parse_template(src)?;
    render(&nodes, ctx)
}
