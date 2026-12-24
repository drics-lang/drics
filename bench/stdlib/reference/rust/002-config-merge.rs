// ---- JSON: a small parser and printer (the standard library has none) ----
#[derive(Clone, Debug, PartialEq)]
enum J {
    Null,
    Bool(bool),
    Num(String, f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

struct JP<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> JP<'a> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn err<T>(&self, m: &str) -> Result<T, String> {
        Err(format!("{} at byte {}", m, self.i))
    }
    fn value(&mut self) -> Result<J, String> {
        self.ws();
        if self.i >= self.s.len() {
            return self.err("unexpected end");
        }
        match self.s[self.i] {
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.i < self.s.len() && self.s[self.i] == b'}' {
                    self.i += 1;
                    return Ok(J::Obj(v));
                }
                loop {
                    self.ws();
                    if self.i >= self.s.len() || self.s[self.i] != b'"' {
                        return self.err("expected a key");
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.i >= self.s.len() || self.s[self.i] != b':' {
                        return self.err("expected :");
                    }
                    self.i += 1;
                    let x = self.value()?;
                    if let Some(p) = v.iter().position(|(kk, _): &(String, J)| *kk == k) {
                        v[p].1 = x;
                    } else {
                        v.push((k, x));
                    }
                    self.ws();
                    if self.i < self.s.len() && self.s[self.i] == b',' {
                        self.i += 1;
                        continue;
                    }
                    if self.i < self.s.len() && self.s[self.i] == b'}' {
                        self.i += 1;
                        return Ok(J::Obj(v));
                    }
                    return self.err("expected , or }");
                }
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.i < self.s.len() && self.s[self.i] == b']' {
                    self.i += 1;
                    return Ok(J::Arr(v));
                }
                loop {
                    v.push(self.value()?);
                    self.ws();
                    if self.i < self.s.len() && self.s[self.i] == b',' {
                        self.i += 1;
                        continue;
                    }
                    if self.i < self.s.len() && self.s[self.i] == b']' {
                        self.i += 1;
                        return Ok(J::Arr(v));
                    }
                    return self.err("expected , or ]");
                }
            }
            b'"' => Ok(J::Str(self.string()?)),
            b't' => self.lit("true", J::Bool(true)),
            b'f' => self.lit("false", J::Bool(false)),
            b'n' => self.lit("null", J::Null),
            _ => self.number(),
        }
    }
    fn lit(&mut self, w: &str, v: J) -> Result<J, String> {
        if self.s[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Ok(v)
        } else {
            self.err("bad literal")
        }
    }
    fn number(&mut self) -> Result<J, String> {
        let st = self.i;
        let s = self.s;
        if self.i < s.len() && s[self.i] == b'-' {
            self.i += 1;
        }
        let d0 = self.i;
        while self.i < s.len() && s[self.i].is_ascii_digit() {
            self.i += 1;
        }
        if self.i == d0 || (s[d0] == b'0' && self.i - d0 > 1) {
            return self.err("bad number");
        }
        if self.i < s.len() && s[self.i] == b'.' {
            self.i += 1;
            let f0 = self.i;
            while self.i < s.len() && s[self.i].is_ascii_digit() {
                self.i += 1;
            }
            if self.i == f0 {
                return self.err("bad number");
            }
        }
        if self.i < s.len() && (s[self.i] == b'e' || s[self.i] == b'E') {
            self.i += 1;
            if self.i < s.len() && (s[self.i] == b'+' || s[self.i] == b'-') {
                self.i += 1;
            }
            let e0 = self.i;
            while self.i < s.len() && s[self.i].is_ascii_digit() {
                self.i += 1;
            }
            if self.i == e0 {
                return self.err("bad number");
            }
        }
        let raw = std::str::from_utf8(&s[st..self.i]).unwrap().to_string();
        let f: f64 = raw.parse().map_err(|_| "bad number".to_string())?;
        Ok(J::Num(raw, f))
    }
    fn hex4(&mut self) -> Result<u32, String> {
        if self.i + 4 > self.s.len() {
            return self.err("bad escape");
        }
        let h = std::str::from_utf8(&self.s[self.i..self.i + 4]).map_err(|_| "bad escape".to_string())?;
        let v = u32::from_str_radix(h, 16).map_err(|_| "bad escape".to_string())?;
        self.i += 4;
        Ok(v)
    }
    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            if self.i >= self.s.len() {
                return self.err("unterminated string");
            }
            let c = self.s[self.i];
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    if self.i >= self.s.len() {
                        return self.err("bad escape");
                    }
                    let e = self.s[self.i];
                    self.i += 1;
                    let ch: char = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut u = self.hex4()?;
                            if (0xD800..0xDC00).contains(&u) && self.s[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let lo = self.hex4()?;
                                u = 0x10000 + ((u - 0xD800) << 10) + (lo.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            char::from_u32(u).unwrap_or('\u{FFFD}')
                        }
                        _ => return self.err("bad escape"),
                    };
                    let mut b = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
                }
                c if c < 0x20 => return self.err("control character in string"),
                c => out.push(c),
            }
        }
        String::from_utf8(out).map_err(|_| "invalid UTF-8".to_string())
    }
}

fn json_parse(text: &str) -> Result<J, String> {
    let mut p = JP { s: text.as_bytes(), i: 0 };
    let v = p.value()?;
    p.ws();
    if p.i != p.s.len() {
        return p.err("trailing text");
    }
    Ok(v)
}

fn json_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn json_write(v: &J, out: &mut String) {
    match v {
        J::Null => out.push_str("null"),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Num(raw, _) => out.push_str(raw),
        J::Str(s) => json_str(s, out),
        J::Arr(xs) => {
            out.push('[');
            for (i, x) in xs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_write(x, out);
            }
            out.push(']');
        }
        J::Obj(kv) => {
            out.push('{');
            for (i, (k, x)) in kv.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_str(k, out);
                out.push(':');
                json_write(x, out);
            }
            out.push('}');
        }
    }
}

fn json_text(v: &J) -> String {
    let mut s = String::new();
    json_write(v, &mut s);
    s
}

fn jget<'a>(v: &'a J, k: &str) -> Option<&'a J> {
    match v {
        J::Obj(kv) => kv.iter().find(|(kk, _)| kk == k).map(|(_, x)| x),
        _ => None,
    }
}

fn fail(m: &str) -> ! {
    eprintln!("{}", m);
    std::process::exit(1)
}

fn load(path: &str) -> J {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(&format!("{}: {}", path, e)));
    match json_parse(&text) {
        Ok(v @ J::Obj(_)) => v,
        Ok(_) => fail(&format!("{}: not a JSON object", path)),
        Err(e) => fail(&format!("{}: {}", path, e)),
    }
}

fn merge(a: J, b: J) -> J {
    match (a, b) {
        (J::Obj(mut x), J::Obj(y)) => {
            for (k, v) in y {
                if let Some(p) = x.iter().position(|(kk, _)| *kk == k) {
                    let old = std::mem::replace(&mut x[p].1, J::Null);
                    x[p].1 = merge(old, v);
                } else {
                    x.push((k, v));
                }
            }
            J::Obj(x)
        }
        (_, b) => b,
    }
}

fn set_path(obj: &mut J, keys: &[String], value: J) {
    if let J::Obj(kv) = obj {
        let p = match kv.iter().position(|(k, _)| *k == keys[0]) {
            Some(p) => p,
            None => {
                kv.push((keys[0].clone(), J::Null));
                kv.len() - 1
            }
        };
        if keys.len() == 1 {
            kv[p].1 = value;
        } else {
            if !matches!(kv[p].1, J::Obj(_)) {
                kv[p].1 = J::Obj(Vec::new());
            }
            set_path(&mut kv[p].1, &keys[1..], value);
        }
    }
}

fn parse_value(s: &str) -> J {
    json_parse(s).unwrap_or_else(|_| J::Str(s.to_string()))
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.len() < 2 {
        fail("usage: PROG DEFAULTS CONFIG [--set KEY=VALUE]...");
    }
    let mut sets = Vec::new();
    let mut i = 2;
    while i < argv.len() {
        if argv[i] != "--set" || i + 1 >= argv.len() {
            fail(&format!("bad argument: {}", argv[i]));
        }
        let kv = &argv[i + 1];
        match kv.split_once('=') {
            Some((k, v)) => sets.push((k.to_string(), v.to_string())),
            None => fail(&format!("bad --set argument (no =): {}", kv)),
        }
        i += 2;
    }
    let mut cfg = merge(load(&argv[0]), load(&argv[1]));
    let mut env: Vec<(String, String)> = std::env::vars().filter(|(k, _)| k.starts_with("APP_")).collect();
    env.sort();
    for (k, v) in env {
        let keys: Vec<String> = k[4..].to_lowercase().split("__").map(|s| s.to_string()).collect();
        set_path(&mut cfg, &keys, parse_value(&v));
    }
    for (k, v) in sets {
        let keys: Vec<String> = k.split('.').map(|s| s.to_string()).collect();
        set_path(&mut cfg, &keys, parse_value(&v));
    }
    println!("{}", json_text(&cfg));
}
