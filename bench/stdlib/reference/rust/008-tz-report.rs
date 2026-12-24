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

// ---- calendar arithmetic (days since 1970-01-01, proleptic Gregorian) ----
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 },
    }
}

/// 0 = Monday ... 6 = Sunday
fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7)
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `YYYY-MM-DD`, a real date, as days since 1970.
fn parse_date(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !all_digits(&s[0..4]) || !all_digits(&s[5..7]) || !all_digits(&s[8..10]) {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (s[0..4].parse().ok()?, s[5..7].parse().ok()?, s[8..10].parse().ok()?);
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// RFC 3339 (`2026-11-20T09:00:00+01:00`, `...Z`, maybe a fraction) as whole UTC seconds since 1970.
fn parse_rfc3339(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 20 {
        return None;
    }
    let day = parse_date(&s[0..10])?;
    let b = s.as_bytes();
    if !(b[10] == b'T' || b[10] == b't' || b[10] == b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    if !all_digits(&s[11..13]) || !all_digits(&s[14..16]) || !all_digits(&s[17..19]) {
        return None;
    }
    let (hh, mm, ss): (i64, i64, i64) = (s[11..13].parse().ok()?, s[14..16].parse().ok()?, s[17..19].parse().ok()?);
    let mut i = 19;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let f0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == f0 {
            return None;
        }
    }
    let rest = &s[i..];
    let off = if rest == "Z" || rest == "z" {
        0
    } else {
        let r = rest.as_bytes();
        if r.len() != 6 || (r[0] != b'+' && r[0] != b'-') || r[3] != b':' || !all_digits(&rest[1..3]) || !all_digits(&rest[4..6]) {
            return None;
        }
        let v: i64 = rest[1..3].parse::<i64>().ok()? * 3600 + rest[4..6].parse::<i64>().ok()? * 60;
        if r[0] == b'-' { -v } else { v }
    };
    Some(day * 86400 + hh * 3600 + mm * 60 + ss - off)
}

// ---- time zones: TZif files (RFC 8536) and their POSIX TZ footer, read by hand ----
struct Rule {
    std_off: i64,
    dst: Option<(i64, RuleDate, i64, RuleDate, i64)>, // dst offset, start, start time, end, end time
}

#[derive(Clone, Copy)]
enum RuleDate {
    M(i64, i64, i64),
    J(i64),
    N(i64),
}

struct Zone {
    trans: Vec<i64>,
    idx: Vec<usize>,
    offs: Vec<(i64, bool)>,
    rule: Option<Rule>,
}

fn be32(b: &[u8]) -> i64 {
    i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as i64
}

fn be64(b: &[u8]) -> i64 {
    i64::from_be_bytes(b[..8].try_into().unwrap())
}

fn load_zone(name: &str) -> Option<Zone> {
    if name.is_empty() || name.starts_with('/') || name.split('/').any(|p| p == ".." || p == "." || p.is_empty()) {
        return None;
    }
    let data = std::fs::read(format!("/usr/share/zoneinfo/{}", name)).ok()?;
    if data.len() < 44 || &data[0..4] != b"TZif" {
        return None;
    }
    let counts = |h: &[u8]| -> [usize; 6] {
        let mut c = [0usize; 6];
        for i in 0..6 {
            c[i] = be32(&h[20 + 4 * i..]) as usize;
        }
        c
    };
    let [isut, isstd, leap, timecnt, typecnt, charcnt] = counts(&data);
    let version = data[4];
    let (mut p, tsize, body) = if version >= b'2' {
        let v1 = timecnt * 5 + typecnt * 6 + charcnt + leap * 8 + isstd + isut;
        let h2 = 44 + v1;
        if data.len() < h2 + 44 {
            return None;
        }
        (h2 + 44, 8, counts(&data[h2..]))
    } else {
        (44, 4, [isut, isstd, leap, timecnt, typecnt, charcnt])
    };
    let [isut, isstd, leap, timecnt, typecnt, charcnt] = body;
    let rd = |b: &[u8]| if tsize == 8 { be64(b) } else { be32(b) };
    let mut trans = Vec::new();
    for i in 0..timecnt {
        trans.push(rd(&data[p + i * tsize..]));
    }
    p += timecnt * tsize;
    let idx: Vec<usize> = data[p..p + timecnt].iter().map(|&b| b as usize).collect();
    p += timecnt;
    let mut offs = Vec::new();
    for i in 0..typecnt {
        offs.push((be32(&data[p + 6 * i..]), data[p + 6 * i + 4] != 0));
    }
    p += typecnt * 6 + charcnt + leap * (tsize + 4) + isstd + isut;
    let mut rule = None;
    if version >= b'2' && p < data.len() && data[p] == b'\n' {
        if let Some(end) = data[p + 1..].iter().position(|&b| b == b'\n') {
            let footer = String::from_utf8_lossy(&data[p + 1..p + 1 + end]).into_owned();
            rule = parse_posix(&footer);
        }
    }
    Some(Zone { trans, idx, offs, rule })
}

fn parse_posix(s: &str) -> Option<Rule> {
    let b = s.as_bytes();
    let mut i = 0;
    let name = |i: &mut usize| -> bool {
        if *i < b.len() && b[*i] == b'<' {
            while *i < b.len() && b[*i] != b'>' {
                *i += 1;
            }
            *i += 1;
            true
        } else {
            let st = *i;
            while *i < b.len() && b[*i].is_ascii_alphabetic() {
                *i += 1;
            }
            *i > st
        }
    };
    let time = |i: &mut usize| -> Option<i64> {
        let mut sign = 1;
        if *i < b.len() && (b[*i] == b'+' || b[*i] == b'-') {
            if b[*i] == b'-' {
                sign = -1;
            }
            *i += 1;
        }
        let mut parts = [0i64; 3];
        for k in 0..3 {
            let st = *i;
            while *i < b.len() && b[*i].is_ascii_digit() {
                *i += 1;
            }
            if *i == st {
                if k == 0 {
                    return None;
                }
                break;
            }
            parts[k] = s[st..*i].parse().ok()?;
            if *i < b.len() && b[*i] == b':' && k < 2 {
                *i += 1;
            } else {
                break;
            }
        }
        Some(sign * (parts[0] * 3600 + parts[1] * 60 + parts[2]))
    };
    if !name(&mut i) {
        return None;
    }
    let std_off = -time(&mut i)?;
    if i >= b.len() {
        return Some(Rule { std_off, dst: None });
    }
    if !name(&mut i) {
        return None;
    }
    let mut dst_off = std_off + 3600;
    if i < b.len() && b[i] != b',' {
        dst_off = -time(&mut i)?;
    }
    let date = |i: &mut usize| -> Option<(RuleDate, i64)> {
        if *i >= b.len() || b[*i] != b',' {
            return None;
        }
        *i += 1;
        let rd = if b[*i] == b'M' {
            *i += 1;
            let rest = &s[*i..];
            let end = rest.find(|c: char| c == ',' || c == '/').unwrap_or(rest.len());
            let v: Vec<i64> = rest[..end].split('.').filter_map(|x| x.parse().ok()).collect();
            *i += end;
            if v.len() != 3 {
                return None;
            }
            RuleDate::M(v[0], v[1], v[2])
        } else {
            let j = b[*i] == b'J';
            if j {
                *i += 1;
            }
            let st = *i;
            while *i < b.len() && b[*i].is_ascii_digit() {
                *i += 1;
            }
            let n: i64 = s[st..*i].parse().ok()?;
            if j { RuleDate::J(n) } else { RuleDate::N(n) }
        };
        let mut t = 7200;
        if *i < b.len() && b[*i] == b'/' {
            *i += 1;
            t = time(i)?;
        }
        Some((rd, t))
    };
    let (sd, st) = date(&mut i)?;
    let (ed, et) = date(&mut i)?;
    Some(Rule { std_off, dst: Some((dst_off, sd, st, ed, et)) })
}

fn rule_day(y: i64, d: RuleDate) -> i64 {
    let leap = days_in_month(y, 2) == 29;
    match d {
        RuleDate::M(m, w, wd) => {
            let first = days_from_civil(y, m, 1);
            let fw = (first + 4).rem_euclid(7); // 0 = Sunday
            let mut day = 1 + (wd - fw).rem_euclid(7) + (w - 1) * 7;
            while day > days_in_month(y, m) {
                day -= 7;
            }
            days_from_civil(y, m, day)
        }
        RuleDate::J(n) => days_from_civil(y, 1, 1) + n - 1 + if leap && n >= 60 { 1 } else { 0 },
        RuleDate::N(n) => days_from_civil(y, 1, 1) + n,
    }
}

fn rule_offset(r: &Rule, t: i64) -> i64 {
    let (dst_off, sd, stime, ed, etime) = match r.dst {
        None => return r.std_off,
        Some(x) => x,
    };
    let (y, _, _) = civil_from_days((t + r.std_off).div_euclid(86400));
    let start = rule_day(y, sd) * 86400 + stime - r.std_off;
    let end = rule_day(y, ed) * 86400 + etime - dst_off;
    let in_dst = if start < end { t >= start && t < end } else { !(t >= end && t < start) };
    if in_dst { dst_off } else { r.std_off }
}

fn zone_offset(z: &Zone, t: i64) -> i64 {
    if z.trans.is_empty() || t < z.trans[0] {
        if z.trans.is_empty() {
            if let Some(r) = &z.rule {
                return rule_offset(r, t);
            }
        }
        let first = z.offs.iter().find(|o| !o.1).or(z.offs.first());
        return first.map(|o| o.0).unwrap_or(0);
    }
    let last = *z.trans.last().unwrap();
    if t >= last {
        if let Some(r) = &z.rule {
            return rule_offset(r, t);
        }
    }
    let k = match z.trans.binary_search(&t) {
        Ok(k) => k,
        Err(k) => k - 1,
    };
    z.offs[z.idx[k]].0
}

fn fail(m: &str) -> ! {
    eprintln!("{}", m);
    std::process::exit(1)
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_default();
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| fail(&format!("{}: {}", path, e)));
    let doc = json_parse(&text).unwrap_or_else(|e| fail(&e));
    let zones: Vec<String> = match jget(&doc, "zones") {
        Some(J::Arr(z)) => z.iter().map(|x| if let J::Str(s) = x { s.clone() } else { fail("bad zone") }).collect(),
        _ => fail("no zones"),
    };
    let mut loaded = Vec::new();
    for z in &zones {
        match load_zone(z) {
            Some(zz) => loaded.push(zz),
            None => fail(&format!("unknown time zone: {}", z)),
        }
    }
    let meetings = match jget(&doc, "meetings") {
        Some(J::Arr(m)) => m.clone(),
        _ => fail("no meetings"),
    };
    let mut out = String::new();
    for m in &meetings {
        let title = match jget(m, "title") { Some(J::Str(s)) => s.clone(), _ => fail("bad title") };
        let start = match jget(m, "start") {
            Some(J::Str(s)) => parse_rfc3339(s).unwrap_or_else(|| fail("bad start")),
            _ => fail("bad start"),
        };
        let mins = match jget(m, "minutes") { Some(J::Num(_, f)) => *f as i64, _ => fail("bad minutes") };
        let end = start + mins * 60;
        out.push_str(&title);
        out.push('\n');
        for (name, z) in zones.iter().zip(&loaded) {
            let so = zone_offset(z, start);
            let eo = zone_offset(z, end);
            let ls = start + so;
            let le = end + eo;
            let (sd, ed) = (ls.div_euclid(86400), le.div_euclid(86400));
            let (y, mo, d) = civil_from_days(sd);
            let hm = |t: i64| {
                let s = t.rem_euclid(86400);
                format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
            };
            let extra = if ed != sd { format!(" +{}d", ed - sd) } else { String::new() };
            let a = so.abs() / 60;
            out.push_str(&format!("  {}: {:04}-{:02}-{:02} {}-{}{} (UTC{}{:02}:{:02})\n", name, y, mo, d, hm(ls), hm(le), extra,
                                  if so < 0 { "-" } else { "+" }, a / 60, a % 60));
        }
    }
    print!("{}", out);
}
