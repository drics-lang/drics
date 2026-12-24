use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq)]
struct Emp {
    name: String,
    dept: String,
    age: i64,
    salary: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct SortKey {
    field: String,
    desc: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Query {
    cond: Option<Cond>,
    order: Vec<SortKey>,
    limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
enum Operand {
    IntLit(i64),
    StrLit(String),
}

#[derive(Debug, Clone, PartialEq)]
enum Cond {
    Cmp(String, String, Operand),
    Both(Box<Cond>, Box<Cond>),
    Either(Box<Cond>, Box<Cond>),
}

#[derive(Debug, Clone, PartialEq)]
enum Tk {
    Str(String),
    Comma,
    Op(String),
    Word(String),
}

fn syntax() -> String {
    "syntax error".to_string()
}

fn lex(q: &str) -> Result<Vec<Tk>, String> {
    let cs: Vec<char> = q.chars().collect();
    let n = cs.len();
    let special = |c: char| " ',<>=!".contains(c);
    let mut toks = Vec::new();
    let mut i = 0;
    while i < n {
        let c = cs[i];
        if c == ' ' {
            i += 1;
        } else if c == '\'' {
            let j = (i + 1..n).find(|&j| cs[j] == '\'').ok_or("unclosed string".to_string())?;
            toks.push(Tk::Str(cs[i + 1..j].iter().collect()));
            i = j + 1;
        } else if c == ',' {
            toks.push(Tk::Comma);
            i += 1;
        } else if "<>=!".contains(c) {
            if c != '=' && i + 1 < n && cs[i + 1] == '=' {
                toks.push(Tk::Op(format!("{c}=")));
                i += 2;
            } else {
                toks.push(Tk::Op(c.to_string()));
                i += 1;
            }
        } else {
            let mut j = i;
            while j < n && !special(cs[j]) {
                j += 1;
            }
            toks.push(Tk::Word(cs[i..j].iter().collect()));
            i = j;
        }
    }
    Ok(toks)
}

fn is_int(w: &str) -> bool {
    let body = w.strip_prefix('-').unwrap_or(w);
    (1..=15).contains(&body.len()) && body.bytes().all(|b| b.is_ascii_digit())
}

fn is_text_field(f: &str) -> bool {
    f == "name" || f == "dept"
}

struct Parser {
    t: Vec<Tk>,
    pos: usize,
}

impl Parser {
    fn is_word(&self, w: &str) -> bool {
        matches!(self.t.get(self.pos), Some(Tk::Word(x)) if x == w)
    }

    fn field(&mut self) -> Result<String, String> {
        match self.t.get(self.pos) {
            Some(Tk::Word(w)) => {
                if matches!(w.as_str(), "name" | "dept" | "age" | "salary") {
                    let w = w.clone();
                    self.pos += 1;
                    Ok(w)
                } else {
                    Err(format!("unknown field {w}"))
                }
            }
            _ => Err(syntax()),
        }
    }

    fn cmp(&mut self) -> Result<Cond, String> {
        let f = self.field()?;
        let op = match self.t.get(self.pos) {
            Some(Tk::Op(o)) if o != "!" => o.clone(),
            _ => return Err(syntax()),
        };
        self.pos += 1;
        let operand = match self.t.get(self.pos) {
            Some(Tk::Str(s)) => Operand::StrLit(s.clone()),
            Some(Tk::Word(w)) if is_int(w) => Operand::IntLit(w.parse().unwrap()),
            _ => return Err(syntax()),
        };
        self.pos += 1;
        if is_text_field(&f) != matches!(operand, Operand::StrLit(_)) {
            return Err(format!("type mismatch for {f}"));
        }
        Ok(Cond::Cmp(f, op, operand))
    }

    fn and(&mut self) -> Result<Cond, String> {
        let mut c = self.cmp()?;
        while self.is_word("and") {
            self.pos += 1;
            c = Cond::Both(Box::new(c), Box::new(self.cmp()?));
        }
        Ok(c)
    }

    fn or(&mut self) -> Result<Cond, String> {
        let mut c = self.and()?;
        while self.is_word("or") {
            self.pos += 1;
            c = Cond::Either(Box::new(c), Box::new(self.and()?));
        }
        Ok(c)
    }
}

fn parse_query(q: &str) -> Result<Query, String> {
    let mut p = Parser { t: lex(q)?, pos: 0 };
    let mut cond = None;
    let mut order = Vec::new();
    let mut limit = None;
    if p.is_word("where") {
        p.pos += 1;
        cond = Some(p.or()?);
    }
    if p.is_word("order") {
        p.pos += 1;
        if !p.is_word("by") {
            return Err(syntax());
        }
        p.pos += 1;
        loop {
            let field = p.field()?;
            let mut desc = false;
            if p.is_word("asc") || p.is_word("desc") {
                desc = p.is_word("desc");
                p.pos += 1;
            }
            order.push(SortKey { field, desc });
            if p.t.get(p.pos) == Some(&Tk::Comma) {
                p.pos += 1;
            } else {
                break;
            }
        }
    }
    if p.is_word("limit") {
        p.pos += 1;
        match p.t.get(p.pos) {
            Some(Tk::Word(w)) if is_int(w) && !w.starts_with('-') => limit = Some(w.parse().unwrap()),
            _ => return Err(syntax()),
        }
        p.pos += 1;
    }
    if p.pos != p.t.len() {
        return Err(syntax());
    }
    Ok(Query { cond, order, limit })
}

fn compare_field(e: &Emp, f: &str, other: &Emp) -> Ordering {
    match f {
        "name" => e.name.cmp(&other.name),
        "dept" => e.dept.cmp(&other.dept),
        "age" => e.age.cmp(&other.age),
        _ => e.salary.cmp(&other.salary),
    }
}

fn row_matches(c: &Cond, e: &Emp) -> bool {
    match c {
        Cond::Both(a, b) => row_matches(a, e) && row_matches(b, e),
        Cond::Either(a, b) => row_matches(a, e) || row_matches(b, e),
        Cond::Cmp(f, op, operand) => {
            let ord = match operand {
                Operand::IntLit(v) => (if f == "age" { e.age } else { e.salary }).cmp(v),
                Operand::StrLit(v) => (if f == "name" { &e.name } else { &e.dept }).cmp(v),
            };
            match op.as_str() {
                "=" => ord == Ordering::Equal,
                "!=" => ord != Ordering::Equal,
                "<" => ord == Ordering::Less,
                "<=" => ord != Ordering::Greater,
                ">" => ord == Ordering::Greater,
                _ => ord != Ordering::Less,
            }
        }
    }
}

fn run_query(q: &str, rows: &[Emp]) -> Result<Vec<String>, String> {
    let qq = parse_query(q)?;
    let mut kept: Vec<&Emp> = rows.iter().filter(|r| qq.cond.as_ref().is_none_or(|c| row_matches(c, r))).collect();
    kept.sort_by(|a, b| {
        for k in &qq.order {
            let o = compare_field(a, &k.field, b);
            let o = if k.desc { o.reverse() } else { o };
            if o != Ordering::Equal {
                return o;
            }
        }
        Ordering::Equal
    });
    if let Some(n) = qq.limit {
        kept.truncate(n as usize);
    }
    Ok(kept.into_iter().map(|r| r.name.clone()).collect())
}
