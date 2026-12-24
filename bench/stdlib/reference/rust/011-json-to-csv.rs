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

fn cell(v: Option<&J>) -> String {
    let s = match v {
        None | Some(J::Null) => return String::new(),
        Some(J::Bool(b)) => return b.to_string(),
        Some(J::Num(raw, f)) => {
            if !raw.contains(|c| c == '.' || c == 'e' || c == 'E') {
                return raw.trim_start_matches('+').to_string();
            }
            if f.fract() == 0.0 && f.abs() < 1e18 {
                return format!("{}", *f as i64);
            }
            return format!("{}", f);
        }
        Some(J::Str(s)) => s.clone(),
        Some(_) => unreachable!(),
    };
    if s.contains(|c| c == ',' || c == '"' || c == '\r' || c == '\n') || s.starts_with(' ') || s.ends_with(' ') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.len() != 2 {
        fail("usage: PROG INPUT_JSON OUTPUT_CSV");
    }
    let text = std::fs::read_to_string(&argv[0]).unwrap_or_else(|e| fail(&format!("{}: {}", argv[0], e)));
    let rows = match json_parse(&text) {
        Ok(J::Arr(r)) => r,
        Ok(_) => fail("not an array of objects"),
        Err(e) => fail(&e),
    };
    let mut cols: Vec<String> = Vec::new();
    for (n, r) in rows.iter().enumerate() {
        let kv = match r {
            J::Obj(kv) => kv,
            _ => fail("not an array of objects"),
        };
        for (k, v) in kv {
            if matches!(v, J::Obj(_) | J::Arr(_)) {
                fail(&format!("row {}: {} is not a scalar", n + 1, k));
            }
            if !cols.contains(k) {
                cols.push(k.clone());
            }
        }
    }
    let mut out = String::new();
    if !rows.is_empty() {
        out.push_str(&cols.iter().map(|c| cell(Some(&J::Str(c.clone())))).collect::<Vec<_>>().join(","));
        out.push('\n');
        for r in &rows {
            out.push_str(&cols.iter().map(|c| cell(jget(r, c))).collect::<Vec<_>>().join(","));
            out.push('\n');
        }
    }
    std::fs::write(&argv[1], out).unwrap_or_else(|e| fail(&format!("{}: {}", argv[1], e)));
    println!("wrote {} rows, {} columns", rows.len(), cols.len());
}
