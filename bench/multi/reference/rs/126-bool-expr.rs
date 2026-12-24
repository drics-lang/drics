use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Lit(bool),
    Var(String),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
}

fn tokens(src: &str) -> Result<Vec<String>, String> {
    let cs: Vec<char> = src.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == ' ' {
            i += 1;
        } else if "!&|()".contains(c) {
            toks.push(c.to_string());
            i += 1;
        } else if c.is_ascii_lowercase() {
            let mut j = i;
            while j < cs.len() && cs[j].is_ascii_lowercase() {
                j += 1;
            }
            toks.push(cs[i..j].iter().collect());
            i = j;
        } else {
            return Err(format!("bad character at {}", i));
        }
    }
    Ok(toks)
}

struct P {
    t: Vec<String>,
    pos: usize,
}

impl P {
    fn peek(&self) -> Option<&str> {
        self.t.get(self.pos).map(|s| s.as_str())
    }
    fn or(&mut self) -> Result<Expr, String> {
        let mut e = self.and()?;
        while self.peek() == Some("|") {
            self.pos += 1;
            e = Expr::Or(Box::new(e), Box::new(self.and()?));
        }
        Ok(e)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut e = self.not()?;
        while self.peek() == Some("&") {
            self.pos += 1;
            e = Expr::And(Box::new(e), Box::new(self.not()?));
        }
        Ok(e)
    }
    fn not(&mut self) -> Result<Expr, String> {
        let err = || "syntax error".to_string();
        let t = self.peek().ok_or_else(err)?.to_string();
        self.pos += 1;
        match t.as_str() {
            "!" => Ok(Expr::Not(Box::new(self.not()?))),
            "(" => {
                let e = self.or()?;
                if self.peek() != Some(")") {
                    return Err(err());
                }
                self.pos += 1;
                Ok(e)
            }
            "&" | "|" | ")" => Err(err()),
            "true" => Ok(Expr::Lit(true)),
            "false" => Ok(Expr::Lit(false)),
            _ => Ok(Expr::Var(t)),
        }
    }
}

fn parse_bool(src: &str) -> Result<Expr, String> {
    let mut p = P { t: tokens(src)?, pos: 0 };
    let e = p.or()?;
    if p.pos != p.t.len() {
        return Err("syntax error".to_string());
    }
    Ok(e)
}

fn eval_bool(e: &Expr, env: &HashMap<String, bool>) -> Result<bool, String> {
    Ok(match e {
        Expr::Lit(b) => *b,
        Expr::Var(n) => *env.get(n).ok_or_else(|| format!("unbound {}", n))?,
        Expr::Not(x) => !eval_bool(x, env)?,
        Expr::And(a, b) => eval_bool(a, env)? && eval_bool(b, env)?,
        Expr::Or(a, b) => eval_bool(a, env)? || eval_bool(b, env)?,
    })
}

fn vars(e: &Expr, out: &mut BTreeSet<String>) {
    match e {
        Expr::Lit(_) => {}
        Expr::Var(n) => {
            out.insert(n.clone());
        }
        Expr::Not(x) => vars(x, out),
        Expr::And(a, b) | Expr::Or(a, b) => {
            vars(a, out);
            vars(b, out);
        }
    }
}

fn truth_table(src: &str) -> Result<Vec<String>, String> {
    let e = parse_bool(src)?;
    let mut set = BTreeSet::new();
    vars(&e, &mut set);
    let names: Vec<String> = set.into_iter().collect();
    let n = names.len();
    let mut rows = Vec::new();
    for k in 0..(1usize << n) {
        let mut env = HashMap::new();
        let mut cells = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let bit = (k >> (n - 1 - i)) & 1;
            env.insert(name.clone(), bit == 1);
            cells.push(bit.to_string());
        }
        cells.push(if eval_bool(&e, &env)? { "1".to_string() } else { "0".to_string() });
        rows.push(cells.join(" "));
    }
    Ok(rows)
}
