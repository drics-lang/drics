use std::collections::{BTreeSet, HashMap, VecDeque};

#[derive(Debug, Clone, PartialEq)]
enum Formula {
    Num(i64),
    Ref(String),
    Sum(String, String),
    Neg(Box<Formula>),
    Bin(String, Box<Formula>, Box<Formula>),
}

fn is_cell(t: &str) -> bool {
    let b = t.as_bytes();
    (b.len() == 2 || b.len() == 3)
        && b[0].is_ascii_uppercase()
        && (b'1'..=b'9').contains(&b[1])
        && b[1..].iter().all(|c| c.is_ascii_digit())
}

fn tokens(src: &str) -> Option<Vec<String>> {
    let cs: Vec<char> = src.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == ' ' {
            i += 1;
        } else if "+-*/():".contains(c) {
            toks.push(c.to_string());
            i += 1;
        } else if c.is_ascii_digit() || c.is_ascii_uppercase() {
            let mut j = i;
            while j < cs.len() && (cs[j].is_ascii_digit() || cs[j].is_ascii_uppercase()) {
                j += 1;
            }
            toks.push(cs[i..j].iter().collect());
            i = j;
        } else {
            return None;
        }
    }
    Some(toks)
}

struct P {
    t: Vec<String>,
    pos: usize,
}

impl P {
    fn peek(&self) -> &str {
        self.t.get(self.pos).map(|s| s.as_str()).unwrap_or("")
    }
    fn expect(&mut self, s: &str) -> Option<()> {
        if self.peek() != s {
            return None;
        }
        self.pos += 1;
        Some(())
    }
    fn cell(&mut self) -> Option<String> {
        let t = self.peek().to_string();
        if !is_cell(&t) {
            return None;
        }
        self.pos += 1;
        Some(t)
    }
    fn add(&mut self) -> Option<Formula> {
        let mut e = self.mul()?;
        while self.peek() == "+" || self.peek() == "-" {
            let op = self.peek().to_string();
            self.pos += 1;
            let r = self.mul()?;
            e = Formula::Bin(op, Box::new(e), Box::new(r));
        }
        Some(e)
    }
    fn mul(&mut self) -> Option<Formula> {
        let mut e = self.unary()?;
        while self.peek() == "*" || self.peek() == "/" {
            let op = self.peek().to_string();
            self.pos += 1;
            let r = self.unary()?;
            e = Formula::Bin(op, Box::new(e), Box::new(r));
        }
        Some(e)
    }
    fn unary(&mut self) -> Option<Formula> {
        let t = self.peek().to_string();
        if t == "-" {
            self.pos += 1;
            return Some(Formula::Neg(Box::new(self.unary()?)));
        }
        if t == "(" {
            self.pos += 1;
            let e = self.add()?;
            self.expect(")")?;
            return Some(e);
        }
        if t == "SUM" {
            self.pos += 1;
            self.expect("(")?;
            let a = self.cell()?;
            self.expect(":")?;
            let b = self.cell()?;
            self.expect(")")?;
            return Some(Formula::Sum(a, b));
        }
        if t.as_bytes().first().map_or(false, |c| c.is_ascii_digit()) {
            if t.len() > 15 || !t.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            self.pos += 1;
            return Some(Formula::Num(t.parse().ok()?));
        }
        Some(Formula::Ref(self.cell()?))
    }
}

fn parse_formula(src: &str) -> Result<Formula, String> {
    let err = || "syntax error".to_string();
    let t = tokens(src).ok_or_else(err)?;
    let mut p = P { t, pos: 0 };
    let e = p.add().ok_or_else(err)?;
    if p.pos != p.t.len() {
        return Err(err());
    }
    Ok(e)
}

fn key(c: &str) -> (u8, i64) {
    (c.as_bytes()[0], c[1..].parse().unwrap_or(0))
}

fn rect(a: &str, b: &str) -> Vec<String> {
    let (ka, kb) = (key(a), key(b));
    let mut out = Vec::new();
    for c in ka.0.min(kb.0)..=ka.0.max(kb.0) {
        for r in ka.1.min(kb.1)..=ka.1.max(kb.1) {
            out.push(format!("{}{}", c as char, r));
        }
    }
    out
}

fn collect(f: &Formula, out: &mut BTreeSet<(u8, i64)>) {
    match f {
        Formula::Num(_) => {}
        Formula::Ref(c) => {
            out.insert(key(c));
        }
        Formula::Sum(a, b) => {
            for c in rect(a, b) {
                out.insert(key(&c));
            }
        }
        Formula::Neg(i) => collect(i, out),
        Formula::Bin(_, l, r) => {
            collect(l, out);
            collect(r, out);
        }
    }
}

fn refs_of(f: &Formula) -> Vec<String> {
    let mut s = BTreeSet::new();
    collect(f, &mut s);
    s.into_iter().map(|(c, r)| format!("{}{}", c as char, r)).collect()
}

#[derive(Clone)]
enum V {
    Int(i64),
    Bad(String),
}

fn look(c: &str, vals: &HashMap<String, V>) -> Result<i64, String> {
    match vals.get(c) {
        Some(V::Int(n)) => Ok(*n),
        Some(V::Bad(e)) => Err(e.clone()),
        None => Ok(0),
    }
}

fn eval(f: &Formula, vals: &HashMap<String, V>) -> Result<i64, String> {
    match f {
        Formula::Num(n) => Ok(*n),
        Formula::Ref(c) => look(c, vals),
        Formula::Sum(a, b) => {
            let mut t = 0;
            for c in rect(a, b) {
                t += look(&c, vals)?;
            }
            Ok(t)
        }
        Formula::Neg(i) => Ok(-eval(i, vals)?),
        Formula::Bin(op, l, r) => {
            let x = eval(l, vals)?;
            let y = eval(r, vals)?;
            match op.as_str() {
                "+" => Ok(x + y),
                "-" => Ok(x - y),
                "*" => Ok(x * y),
                _ => {
                    if y == 0 {
                        Err("#DIV0".to_string())
                    } else {
                        Ok(x / y)
                    }
                }
            }
        }
    }
}

fn literal(s: &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    !body.is_empty() && body.len() <= 15 && body.bytes().all(|c| c.is_ascii_digit())
}

fn eval_sheet(cells: &HashMap<String, String>) -> HashMap<String, String> {
    let mut names: Vec<&String> = cells.keys().collect();
    names.sort_by_key(|n| key(n));
    let mut formulas: HashMap<String, Formula> = HashMap::new();
    let mut vals: HashMap<String, V> = HashMap::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for n in &names {
        let text = &cells[*n];
        if let Some(src) = text.strip_prefix('=') {
            match parse_formula(src) {
                Ok(f) => {
                    formulas.insert((*n).clone(), f);
                }
                Err(_) => {
                    vals.insert((*n).clone(), V::Bad("#PARSE".to_string()));
                    queue.push_back((*n).clone());
                }
            }
        } else {
            let v = if literal(text) { V::Int(text.parse().unwrap()) } else { V::Bad("#PARSE".to_string()) };
            vals.insert((*n).clone(), v);
            queue.push_back((*n).clone());
        }
    }
    let mut waiting: HashMap<String, usize> = HashMap::new();
    let mut users: HashMap<String, Vec<String>> = HashMap::new();
    for n in &names {
        if let Some(f) = formulas.get(*n) {
            let ds: Vec<String> = refs_of(f).into_iter().filter(|d| cells.contains_key(d)).collect();
            waiting.insert((*n).clone(), ds.len());
            if ds.is_empty() {
                queue.push_back((*n).clone());
            }
            for d in ds {
                users.entry(d).or_default().push((*n).clone());
            }
        }
    }
    while let Some(n) = queue.pop_front() {
        if let Some(f) = formulas.get(&n) {
            let v = match eval(f, &vals) {
                Ok(x) => V::Int(x),
                Err(e) => V::Bad(e),
            };
            vals.insert(n.clone(), v);
        }
        if let Some(us) = users.get(&n) {
            for u in us {
                let w = waiting.get_mut(u).unwrap();
                *w -= 1;
                if *w == 0 {
                    queue.push_back(u.clone());
                }
            }
        }
    }
    cells
        .keys()
        .map(|n| {
            let s = match vals.get(n) {
                Some(V::Int(x)) => x.to_string(),
                Some(V::Bad(e)) => e.clone(),
                None => "#CYCLE".to_string(),
            };
            (n.clone(), s)
        })
        .collect()
}
