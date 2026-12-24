use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
struct Member {
    key: String,
    value: Json,
}

#[derive(Debug, Clone, PartialEq)]
enum Json {
    JNull,
    JBool(bool),
    JNum(i64),
    JStr(String),
    JArr(Vec<Json>),
    JObj(Vec<Member>),
}

struct P {
    cs: Vec<char>,
    pos: usize,
}

impl P {
    fn ws(&mut self) {
        while self.pos < self.cs.len() && matches!(self.cs[self.pos], ' ' | '\t' | '\n' | '\r') {
            self.pos += 1;
        }
    }

    fn need(&self) -> Result<char, String> {
        self.cs.get(self.pos).copied().ok_or_else(|| "unexpected end".to_string())
    }

    fn lit(&mut self, word: &str, v: Json) -> Result<Json, String> {
        for c in word.chars() {
            if self.need()? != c {
                return Err(format!("unexpected character at {}", self.pos));
            }
            self.pos += 1;
        }
        Ok(v)
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        let neg = self.cs[self.pos] == '-';
        if neg {
            self.pos += 1;
            if !self.need()?.is_ascii_digit() {
                return Err(format!("bad number at {}", start));
            }
        }
        let d0 = self.pos;
        let mut n: i64 = 0;
        while self.pos < self.cs.len() && self.cs[self.pos].is_ascii_digit() {
            n = n * 10 + (self.cs[self.pos] as i64 - '0' as i64);
            self.pos += 1;
        }
        if self.cs[d0] == '0' && self.pos - d0 > 1 {
            return Err(format!("bad number at {}", start));
        }
        if self.pos < self.cs.len() && matches!(self.cs[self.pos], '.' | 'e' | 'E') {
            return Err(format!("bad number at {}", start));
        }
        Ok(Json::JNum(if neg { -n } else { n }))
    }

    fn string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            let c = self.need()?;
            if c == '"' {
                self.pos += 1;
                return Ok(out);
            }
            if (c as u32) < 32 {
                return Err(format!("control character at {}", self.pos));
            }
            if c != '\\' {
                out.push(c);
                self.pos += 1;
                continue;
            }
            let b = self.pos;
            self.pos += 1;
            let e = self.need()?;
            let simple = match e {
                '"' => Some('"'),
                '\\' => Some('\\'),
                '/' => Some('/'),
                'b' => Some('\u{8}'),
                'f' => Some('\u{c}'),
                'n' => Some('\n'),
                'r' => Some('\r'),
                't' => Some('\t'),
                _ => None,
            };
            if let Some(ch) = simple {
                out.push(ch);
                self.pos += 1;
            } else if e == 'u' {
                self.pos += 1;
                let mut code: u32 = 0;
                for _ in 0..4 {
                    let h = self.need()?;
                    let d = match h.to_digit(16) {
                        Some(d) => d,
                        None => return Err(format!("bad escape at {}", b)),
                    };
                    code = code * 16 + d;
                    self.pos += 1;
                }
                match char::from_u32(code) {
                    Some(ch) => out.push(ch),
                    None => return Err(format!("bad escape at {}", b)),
                }
            } else {
                return Err(format!("bad escape at {}", b));
            }
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        let c = self.need()?;
        match c {
            'n' => self.lit("null", Json::JNull),
            't' => self.lit("true", Json::JBool(true)),
            'f' => self.lit("false", Json::JBool(false)),
            '-' | '0'..='9' => self.number(),
            '"' => Ok(Json::JStr(self.string()?)),
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                self.ws();
                if self.need()? == ']' {
                    self.pos += 1;
                    return Ok(Json::JArr(items));
                }
                loop {
                    items.push(self.value()?);
                    self.ws();
                    let d = self.need()?;
                    self.pos += 1;
                    if d == ']' {
                        return Ok(Json::JArr(items));
                    }
                    if d != ',' {
                        return Err(format!("unexpected character at {}", self.pos - 1));
                    }
                }
            }
            '{' => {
                self.pos += 1;
                let mut members = Vec::new();
                let mut keys = HashSet::new();
                self.ws();
                if self.need()? == '}' {
                    self.pos += 1;
                    return Ok(Json::JObj(members));
                }
                loop {
                    self.ws();
                    if self.need()? != '"' {
                        return Err(format!("unexpected character at {}", self.pos));
                    }
                    let k = self.string()?;
                    if !keys.insert(k.clone()) {
                        return Err(format!("duplicate key {}", k));
                    }
                    self.ws();
                    if self.need()? != ':' {
                        return Err(format!("unexpected character at {}", self.pos));
                    }
                    self.pos += 1;
                    let v = self.value()?;
                    members.push(Member { key: k, value: v });
                    self.ws();
                    let d = self.need()?;
                    self.pos += 1;
                    if d == '}' {
                        return Ok(Json::JObj(members));
                    }
                    if d != ',' {
                        return Err(format!("unexpected character at {}", self.pos - 1));
                    }
                }
            }
            _ => Err(format!("unexpected character at {}", self.pos)),
        }
    }
}

fn parse_json(src: &str) -> Result<Json, String> {
    let mut p = P { cs: src.chars().collect(), pos: 0 };
    let v = p.value()?;
    p.ws();
    if p.pos < p.cs.len() {
        return Err(format!("trailing data at {}", p.pos));
    }
    Ok(v)
}

fn quote(t: &str, out: &mut String) {
    out.push('"');
    for c in t.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 32 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_json(j: &Json, out: &mut String) {
    match j {
        Json::JNull => out.push_str("null"),
        Json::JBool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::JNum(n) => out.push_str(&n.to_string()),
        Json::JStr(s) => quote(s, out),
        Json::JArr(items) => {
            out.push('[');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json(x, out);
            }
            out.push(']');
        }
        Json::JObj(members) => {
            out.push('{');
            for (i, m) in members.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote(&m.key, out);
                out.push(':');
                write_json(&m.value, out);
            }
            out.push('}');
        }
    }
}

fn stringify(j: &Json) -> String {
    let mut out = String::new();
    write_json(j, &mut out);
    out
}

fn json_normalize(src: &str) -> Result<String, String> {
    Ok(stringify(&parse_json(src)?))
}
