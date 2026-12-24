const BOUND: i64 = 1_000_000_000_000_000;

fn lex(src: &str) -> Result<Vec<String>, String> {
    let cs: Vec<char> = src.chars().collect();
    for (k, &c) in cs.iter().enumerate() {
        if !(c == ' ' || c.is_ascii_digit() || c.is_ascii_lowercase() || "+-*/^(),".contains(c)) {
            return Err(format!("bad character at {}", k));
        }
    }
    let mut toks = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == ' ' {
            i += 1;
        } else if c.is_ascii_digit() || c.is_ascii_lowercase() {
            let digit = c.is_ascii_digit();
            let mut j = i;
            while j < cs.len() && (if digit { cs[j].is_ascii_digit() } else { cs[j].is_ascii_lowercase() }) {
                j += 1;
            }
            toks.push(cs[i..j].iter().collect());
            i = j;
        } else {
            toks.push(c.to_string());
            i += 1;
        }
    }
    Ok(toks)
}

fn known(name: &str) -> bool {
    matches!(name, "abs" | "max" | "min" | "gcd" | "clamp")
}

fn arity_ok(name: &str, k: u64) -> bool {
    match name {
        "abs" => k == 1,
        "gcd" => k == 2,
        "clamp" => k == 3,
        _ => k >= 1,
    }
}

fn strip_zeros(t: &str) -> String {
    let s = t.trim_start_matches('0');
    if s.is_empty() { "0".to_string() } else { s.to_string() }
}

struct Parser {
    t: Vec<String>,
    pos: usize,
    out: Vec<String>,
}

impl Parser {
    fn peek(&self) -> &str {
        if self.pos < self.t.len() { &self.t[self.pos] } else { "" }
    }
    fn expr(&mut self) -> Result<(), String> {
        self.term()?;
        while self.peek() == "+" || self.peek() == "-" {
            let op = self.peek().to_string();
            self.pos += 1;
            self.term()?;
            self.out.push(op);
        }
        Ok(())
    }
    fn term(&mut self) -> Result<(), String> {
        self.unary()?;
        while self.peek() == "*" || self.peek() == "/" {
            let op = self.peek().to_string();
            self.pos += 1;
            self.unary()?;
            self.out.push(op);
        }
        Ok(())
    }
    fn unary(&mut self) -> Result<(), String> {
        if self.peek() == "-" {
            self.pos += 1;
            self.unary()?;
            self.out.push("neg".to_string());
            Ok(())
        } else {
            self.power()
        }
    }
    fn power(&mut self) -> Result<(), String> {
        self.atom()?;
        if self.peek() == "^" {
            self.pos += 1;
            self.unary()?;
            self.out.push("^".to_string());
        }
        Ok(())
    }
    fn atom(&mut self) -> Result<(), String> {
        let tok = self.peek().to_string();
        let syntax = || "syntax error".to_string();
        let c = match tok.chars().next() {
            Some(c) => c,
            None => return Err(syntax()),
        };
        if c.is_ascii_digit() {
            self.pos += 1;
            self.out.push(strip_zeros(&tok));
            Ok(())
        } else if c.is_ascii_lowercase() {
            if !known(&tok) {
                return Err(format!("unknown function {}", tok));
            }
            self.pos += 1;
            if self.peek() != "(" {
                return Err(syntax());
            }
            self.pos += 1;
            let mut k = 0u64;
            if self.peek() == ")" {
                self.pos += 1;
            } else {
                loop {
                    self.expr()?;
                    k += 1;
                    if self.peek() == "," {
                        self.pos += 1;
                    } else if self.peek() == ")" {
                        self.pos += 1;
                        break;
                    } else {
                        return Err(syntax());
                    }
                }
            }
            if !arity_ok(&tok, k) {
                return Err(format!("wrong arity for {}", tok));
            }
            self.out.push(format!("{}/{}", tok, k));
            Ok(())
        } else if tok == "(" {
            self.pos += 1;
            self.expr()?;
            if self.peek() != ")" {
                return Err(syntax());
            }
            self.pos += 1;
            Ok(())
        } else {
            Err(syntax())
        }
    }
}

fn to_rpn(src: &str) -> Result<Vec<String>, String> {
    let t = lex(src)?;
    let mut p = Parser { t, pos: 0, out: Vec::new() };
    p.expr()?;
    if p.pos != p.t.len() {
        return Err("syntax error".to_string());
    }
    Ok(p.out)
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn check(v: i64) -> Result<i64, String> {
    if v.abs() > BOUND { Err("overflow".to_string()) } else { Ok(v) }
}

fn mul(a: i64, b: i64) -> Result<i64, String> {
    if a != 0 && b.abs() > BOUND / a.abs() {
        return Err("overflow".to_string());
    }
    Ok(a * b)
}

fn power(a: i64, b: i64) -> Result<i64, String> {
    if b < 0 {
        return Err("negative exponent".to_string());
    }
    if b == 0 {
        return Ok(1);
    }
    if a == 0 || a == 1 {
        return Ok(a);
    }
    if a == -1 {
        return Ok(if b % 2 == 0 { 1 } else { -1 });
    }
    let mut r = 1;
    let mut i = 0;
    while i < b {
        r = mul(r, a)?;
        i += 1;
    }
    Ok(r)
}

fn gcd(x: i64, y: i64) -> i64 {
    let (mut a, mut b) = (x.abs(), y.abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn int_token(t: &str) -> Option<i64> {
    let (neg, body) = match t.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, t),
    };
    if !all_digits(body) {
        return None;
    }
    let d = strip_zeros(body);
    let v = if d.len() > 16 { BOUND + 1 } else { d.parse::<i64>().unwrap() };
    Some(if neg { -v } else { v })
}

fn eval_rpn(tokens: &[String]) -> Result<i64, String> {
    let mut st: Vec<i64> = Vec::new();
    let under = || "stack underflow".to_string();
    for t in tokens {
        let t = t.as_str();
        if let Some(v) = int_token(t) {
            st.push(check(v)?);
        } else if matches!(t, "+" | "-" | "*" | "/" | "^") {
            if st.len() < 2 {
                return Err(under());
            }
            let b = st.pop().unwrap();
            let a = st.pop().unwrap();
            let r = match t {
                "+" => a + b,
                "-" => a - b,
                "*" => mul(a, b)?,
                "/" => {
                    if b == 0 {
                        return Err("division by zero".to_string());
                    }
                    a / b
                }
                _ => power(a, b)?,
            };
            st.push(check(r)?);
        } else if t == "neg" {
            let a = st.pop().ok_or_else(under)?;
            st.push(-a);
        } else {
            let bad = || format!("bad token {}", t);
            let (name, ks) = t.split_once('/').ok_or_else(bad)?;
            if !known(name) || !all_digits(ks) {
                return Err(bad());
            }
            let kd = strip_zeros(ks);
            let k: u64 = if kd.len() > 9 { 1_000_000_000 } else { kd.parse().unwrap() };
            if !arity_ok(name, k) {
                return Err(format!("wrong arity for {}", name));
            }
            let k = k as usize;
            if st.len() < k {
                return Err(under());
            }
            let vals = st.split_off(st.len() - k);
            let r = match name {
                "abs" => vals[0].abs(),
                "max" => *vals.iter().max().unwrap(),
                "min" => *vals.iter().min().unwrap(),
                "gcd" => gcd(vals[0], vals[1]),
                _ => vals[0].max(vals[1]).min(vals[2]),
            };
            st.push(r);
        }
    }
    if st.len() != 1 {
        return Err(format!("stack has {} values", st.len()));
    }
    Ok(st[0])
}

fn calc(src: &str) -> Result<i64, String> {
    eval_rpn(&to_rpn(src)?)
}
