use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Sexp {
    Atom(String),
    Num(i64),
    Items(Vec<Sexp>),
}

fn tokenize(src: &str) -> Vec<String> {
    let mut toks = Vec::new();
    let mut cur = String::new();
    for c in src.chars() {
        if c == ' ' || c == '\t' || c == '\n' || c == '(' || c == ')' {
            if !cur.is_empty() {
                toks.push(std::mem::take(&mut cur));
            }
            if c == '(' || c == ')' {
                toks.push(c.to_string());
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        toks.push(cur);
    }
    toks
}

fn is_number(w: &str) -> bool {
    let body = w.strip_prefix('-').unwrap_or(w);
    !body.is_empty() && body.chars().all(|c| c.is_ascii_digit())
}

fn parse_at(toks: &[String], pos: &mut usize) -> Result<Sexp, String> {
    if *pos >= toks.len() {
        return Err("unclosed (".to_string());
    }
    let t = toks[*pos].as_str();
    *pos += 1;
    match t {
        ")" => Err("unexpected )".to_string()),
        "(" => {
            let mut items = Vec::new();
            loop {
                if *pos >= toks.len() {
                    return Err("unclosed (".to_string());
                }
                if toks[*pos] == ")" {
                    *pos += 1;
                    return Ok(Sexp::Items(items));
                }
                items.push(parse_at(toks, pos)?);
            }
        }
        _ if is_number(t) => Ok(Sexp::Num(t.parse::<i64>().map_err(|e| e.to_string())?)),
        _ => Ok(Sexp::Atom(t.to_string())),
    }
}

fn parse_sexp(src: &str) -> Result<Sexp, String> {
    let toks = tokenize(src);
    if toks.is_empty() {
        return Err("empty input".to_string());
    }
    let mut pos = 0;
    let e = parse_at(&toks, &mut pos)?;
    if pos != toks.len() {
        return Err("trailing input".to_string());
    }
    Ok(e)
}

fn eval_sexp(e: &Sexp, env: &HashMap<String, i64>) -> Result<i64, String> {
    let items = match e {
        Sexp::Num(v) => return Ok(*v),
        Sexp::Atom(n) => return env.get(n).copied().ok_or_else(|| format!("unbound {}", n)),
        Sexp::Items(xs) => xs,
    };
    if items.is_empty() {
        return Err("empty list".to_string());
    }
    let op = match &items[0] {
        Sexp::Atom(n) => n.as_str(),
        _ => return Err("bad operator".to_string()),
    };
    let args = &items[1..];
    match op {
        "let" => {
            let binds = match (args.len(), args.first()) {
                (2, Some(Sexp::Items(bs))) => bs,
                _ => return Err("bad let".to_string()),
            };
            let mut pairs = Vec::new();
            for b in binds {
                match b {
                    Sexp::Items(p) if p.len() == 2 => match &p[0] {
                        Sexp::Atom(name) => pairs.push((name.clone(), &p[1])),
                        _ => return Err("bad let".to_string()),
                    },
                    _ => return Err("bad let".to_string()),
                }
            }
            let mut local = env.clone();
            for (name, ex) in pairs {
                let v = eval_sexp(ex, &local)?;
                local.insert(name, v);
            }
            eval_sexp(&args[1], &local)
        }
        "if" => {
            if args.len() != 3 {
                return Err("bad arity for if".to_string());
            }
            if eval_sexp(&args[0], env)? != 0 {
                eval_sexp(&args[1], env)
            } else {
                eval_sexp(&args[2], env)
            }
        }
        "+" | "*" | "-" | "/" | "<" | "=" => {
            let bad = match op {
                "-" => args.is_empty(),
                "/" | "<" | "=" => args.len() != 2,
                _ => false,
            };
            if bad {
                return Err(format!("bad arity for {}", op));
            }
            let mut vals = Vec::with_capacity(args.len());
            for a in args {
                vals.push(eval_sexp(a, env)?);
            }
            Ok(match op {
                "+" => vals.iter().sum(),
                "*" => vals.iter().product(),
                "-" => {
                    if vals.len() == 1 {
                        -vals[0]
                    } else {
                        vals[1..].iter().fold(vals[0], |acc, v| acc - v)
                    }
                }
                "/" => {
                    if vals[1] == 0 {
                        return Err("division by zero".to_string());
                    }
                    vals[0] / vals[1]
                }
                "<" => (vals[0] < vals[1]) as i64,
                _ => (vals[0] == vals[1]) as i64,
            })
        }
        _ => Err(format!("unknown operator {}", op)),
    }
}

fn run_lisp(src: &str) -> Result<i64, String> {
    eval_sexp(&parse_sexp(src)?, &HashMap::new())
}
