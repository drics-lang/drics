use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Lit(i64),
    Name(String),
    Neg(Box<Expr>),
    Bin(String, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
enum Stmt {
    Define(String, Expr),
    Assign(String, Expr),
    Show(Expr),
    Blank,
}

const SYNTAX: &str = "syntax error";

fn tokens(line: &str) -> Result<Vec<String>, String> {
    let cs: Vec<char> = line.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == ' ' {
            i += 1;
        } else if "+-*/%()=".contains(c) {
            toks.push(c.to_string());
            i += 1;
        } else if c.is_ascii_digit() {
            let mut j = i;
            while j < cs.len() && cs[j].is_ascii_digit() {
                j += 1;
            }
            toks.push(cs[i..j].iter().collect());
            i = j;
        } else if c.is_ascii_lowercase() {
            let mut j = i;
            while j < cs.len() && (cs[j].is_ascii_lowercase() || cs[j].is_ascii_digit() || cs[j] == '_') {
                j += 1;
            }
            toks.push(cs[i..j].iter().collect());
            i = j;
        } else {
            return Err(SYNTAX.to_string());
        }
    }
    Ok(toks)
}

fn is_name(t: &str) -> bool {
    t.starts_with(|c: char| c.is_ascii_lowercase()) && t != "let" && t != "print"
}

struct Parser<'a> {
    t: &'a [String],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &str {
        self.t.get(self.pos).map(|s| s.as_str()).unwrap_or("")
    }

    fn add(&mut self) -> Result<Expr, String> {
        let mut e = self.mul()?;
        while self.peek() == "+" || self.peek() == "-" {
            let op = self.peek().to_string();
            self.pos += 1;
            let r = self.mul()?;
            e = Expr::Bin(op, Box::new(e), Box::new(r));
        }
        Ok(e)
    }

    fn mul(&mut self) -> Result<Expr, String> {
        let mut e = self.unary()?;
        while matches!(self.peek(), "*" | "/" | "%") {
            let op = self.peek().to_string();
            self.pos += 1;
            let r = self.unary()?;
            e = Expr::Bin(op, Box::new(e), Box::new(r));
        }
        Ok(e)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        let t = self.peek().to_string();
        if t == "-" {
            self.pos += 1;
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        if t == "(" {
            self.pos += 1;
            let e = self.add()?;
            if self.peek() != ")" {
                return Err(SYNTAX.to_string());
            }
            self.pos += 1;
            return Ok(e);
        }
        if t.starts_with(|c: char| c.is_ascii_digit()) {
            self.pos += 1;
            return t.parse::<i64>().map(Expr::Lit).map_err(|_| SYNTAX.to_string());
        }
        if is_name(&t) {
            self.pos += 1;
            return Ok(Expr::Name(t));
        }
        Err(SYNTAX.to_string())
    }
}

fn expr_from(t: &[String], at: usize) -> Result<Expr, String> {
    let mut p = Parser { t, pos: at };
    let e = p.add()?;
    if p.pos != t.len() {
        return Err(SYNTAX.to_string());
    }
    Ok(e)
}

fn parse_line(line: &str) -> Result<Stmt, String> {
    let code = match line.find('#') {
        Some(k) => &line[..k],
        None => line,
    };
    let t = tokens(code)?;
    if t.is_empty() {
        return Ok(Stmt::Blank);
    }
    if t[0] == "let" {
        if t.len() < 3 || !is_name(&t[1]) || t[2] != "=" {
            return Err(SYNTAX.to_string());
        }
        return Ok(Stmt::Define(t[1].clone(), expr_from(&t, 3)?));
    }
    if t[0] == "print" {
        return Ok(Stmt::Show(expr_from(&t, 1)?));
    }
    if is_name(&t[0]) && t.len() >= 2 && t[1] == "=" {
        return Ok(Stmt::Assign(t[0].clone(), expr_from(&t, 2)?));
    }
    Err(SYNTAX.to_string())
}

fn eval(e: &Expr, env: &HashMap<String, i64>, n: usize) -> Result<i64, String> {
    match e {
        Expr::Lit(v) => Ok(*v),
        Expr::Name(name) => env.get(name).copied().ok_or_else(|| format!("line {}: undefined {}", n, name)),
        Expr::Neg(inner) => Ok(-eval(inner, env, n)?),
        Expr::Bin(op, l, r) => {
            let a = eval(l, env, n)?;
            let b = eval(r, env, n)?;
            match op.as_str() {
                "+" => Ok(a + b),
                "-" => Ok(a - b),
                "*" => Ok(a * b),
                _ => {
                    if b == 0 {
                        return Err(format!("line {}: division by zero", n));
                    }
                    Ok(if op == "/" { a / b } else { a % b })
                }
            }
        }
    }
}

fn run_program(src: &str) -> Result<Vec<i64>, String> {
    let mut stmts = Vec::new();
    for (i, line) in src.split('\n').enumerate() {
        match parse_line(line) {
            Ok(s) => stmts.push(s),
            Err(_) => return Err(format!("line {}: syntax error", i + 1)),
        }
    }
    let mut env: HashMap<String, i64> = HashMap::new();
    let mut out = Vec::new();
    for (i, s) in stmts.iter().enumerate() {
        let n = i + 1;
        match s {
            Stmt::Define(name, e) => {
                let v = eval(e, &env, n)?;
                if env.contains_key(name) {
                    return Err(format!("line {}: {} already defined", n, name));
                }
                env.insert(name.clone(), v);
            }
            Stmt::Assign(name, e) => {
                let v = eval(e, &env, n)?;
                if !env.contains_key(name) {
                    return Err(format!("line {}: assignment to undefined {}", n, name));
                }
                env.insert(name.clone(), v);
            }
            Stmt::Show(e) => out.push(eval(e, &env, n)?),
            Stmt::Blank => {}
        }
    }
    Ok(out)
}
