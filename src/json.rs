//! A small JSON reader and the JSON form of Drics values, for effect traces
//! (`--record`, `replay`, `--fakes`) and `--props` counterexamples. No dependencies.
//!
//! Values are written as: `()` → `null`; Bool → `true`/`false`; Int → a number with no
//! fraction; Float → a number with a `.` or an exponent (`1.0`); Str → a string; List →
//! an array; `Some(x)`, `None`, `Ok(x)`, `Err(x)` → `{"Some": x}`, `{"None": null}`,
//! `{"Ok": x}`, `{"Err": x}`; a tuple → `{"Tuple": [...]}`; a map → `{"Map": [[k, v], ...]}`
//! (a `hashmap.HashMap` → `{"HashMap": [[k, v], ...]}`, in insertion order);
//! a record → `{"Point": {"x": 1, "y": 2}}`; an enum variant → `{"Circle": [1.0]}`; a BigInt →
//! `{"BigInt": "123"}`; a heap → `{"Heap": [...]}`, smallest first (written only, as for
//! `--props` counterexamples: no effectful built-in takes or gives one).

use std::sync::Arc;

use crate::diag::json_str;
use crate::interp::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// The number as written, so that Int and Float stay apart.
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
}

/// Parses a JSON document. The error says where and what.
pub fn parse(text: &str) -> Result<Json, String> {
    let mut p = Parser {
        s: text.as_bytes(),
        i: 0,
    };
    p.ws();
    let v = p.value(0)?;
    p.ws();
    if p.i != p.s.len() {
        return Err(p.err("unexpected text after the JSON value"));
    }
    Ok(v)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn err(&self, what: &str) -> String {
        let before = &self.s[..self.i.min(self.s.len())];
        let line = before.iter().filter(|b| **b == b'\n').count() + 1;
        let col = before.iter().rev().take_while(|b| **b != b'\n').count() + 1;
        format!("{what} at line {line}, column {col}")
    }

    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn eat(&mut self, lit: &str) -> bool {
        if self.s[self.i..].starts_with(lit.as_bytes()) {
            self.i += lit.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 200 {
            return Err(self.err("JSON nested too deeply"));
        }
        match self.s.get(self.i) {
            None => Err(self.err("unexpected end of the JSON text")),
            Some(b'n') if self.eat("null") => Ok(Json::Null),
            Some(b't') if self.eat("true") => Ok(Json::Bool(true)),
            Some(b'f') if self.eat("false") => Ok(Json::Bool(false)),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b'[') => {
                self.i += 1;
                let mut items = vec![];
                self.ws();
                if self.eat("]") {
                    return Ok(Json::Arr(items));
                }
                loop {
                    self.ws();
                    items.push(self.value(depth + 1)?);
                    self.ws();
                    if self.eat(",") {
                        continue;
                    }
                    if self.eat("]") {
                        return Ok(Json::Arr(items));
                    }
                    return Err(self.err("expected `,` or `]`"));
                }
            }
            Some(b'{') => {
                self.i += 1;
                let mut fields = vec![];
                self.ws();
                if self.eat("}") {
                    return Ok(Json::Obj(fields));
                }
                loop {
                    self.ws();
                    if self.s.get(self.i) != Some(&b'"') {
                        return Err(self.err("expected a string key"));
                    }
                    let k = self.string()?;
                    self.ws();
                    if !self.eat(":") {
                        return Err(self.err("expected `:`"));
                    }
                    self.ws();
                    let v = self.value(depth + 1)?;
                    fields.push((k, v));
                    self.ws();
                    if self.eat(",") {
                        continue;
                    }
                    if self.eat("}") {
                        return Ok(Json::Obj(fields));
                    }
                    return Err(self.err("expected `,` or `}`"));
                }
            }
            Some(c) if *c == b'-' || c.is_ascii_digit() => {
                let start = self.i;
                self.i += 1;
                while self.i < self.s.len()
                    && matches!(
                        self.s[self.i],
                        b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-'
                    )
                {
                    self.i += 1;
                }
                let n = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
                if n.parse::<f64>().is_err() {
                    return Err(self.err(&format!("`{n}` is not a number")));
                }
                Ok(Json::Num(n.to_string()))
            }
            Some(_) => Err(self.err("expected a JSON value")),
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let h = self
            .s
            .get(self.i..self.i + 4)
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|t| u32::from_str_radix(t, 16).ok())
            .ok_or_else(|| self.err("bad `\\u` escape"))?;
        self.i += 4;
        Ok(h)
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // the opening quote
        let mut out = String::new();
        loop {
            let start = self.i;
            while self.i < self.s.len() && self.s[self.i] != b'"' && self.s[self.i] != b'\\' {
                self.i += 1;
            }
            out.push_str(
                std::str::from_utf8(&self.s[start..self.i])
                    .map_err(|_| self.err("the text is not UTF-8"))?,
            );
            match self.s.get(self.i) {
                None => return Err(self.err("unterminated string")),
                Some(b'"') => {
                    self.i += 1;
                    return Ok(out);
                }
                _ => {
                    self.i += 1;
                    let Some(c) = self.s.get(self.i).copied() else {
                        return Err(self.err("unterminated string"));
                    };
                    self.i += 1;
                    match c {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'u' => {
                            let mut cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp) && self.eat("\\u") {
                                let lo = self.hex4()?;
                                // Only a low surrogate completes the pair; anything else
                                // is refused below instead of overflowing here.
                                if !(0xDC00..0xE000).contains(&lo) {
                                    return Err(self.err("bad `\\u` escape"));
                                }
                                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                            }
                            out.push(
                                char::from_u32(cp).ok_or_else(|| self.err("bad `\\u` escape"))?,
                            );
                        }
                        _ => return Err(self.err("unknown escape in a string")),
                    }
                }
            }
        }
    }
}

/// A Drics value as JSON (see the module comment).
pub fn value_to_json(v: &Value) -> String {
    let list = |items: &[Value]| {
        items
            .iter()
            .map(value_to_json)
            .collect::<Vec<_>>()
            .join(",")
    };
    match v {
        Value::Unit => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(x) if !x.is_finite() => json_str(&x.to_string()),
        Value::Float(x) => {
            let s = format!("{x:?}");
            if s.contains(['.', 'e', 'E']) {
                s
            } else {
                format!("{s}.0")
            }
        }
        Value::Str(s) => json_str(s),
        Value::List(items) => format!("[{}]", list(items)),
        Value::Tuple(items) => format!("{{\"Tuple\":[{}]}}", list(items)),
        Value::Map(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("[{},{}]", value_to_json(k), value_to_json(v)))
                .collect();
            format!("{{\"Map\":[{}]}}", parts.join(","))
        }
        Value::HMap(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("[{},{}]", value_to_json(k), value_to_json(v)))
                .collect();
            format!("{{\"HashMap\":[{}]}}", parts.join(","))
        }
        Value::Struct(shape, vals) => {
            let parts: Vec<String> = shape
                .fields
                .iter()
                .zip(vals.iter())
                .map(|(k, v)| format!("{}:{}", json_str(k), value_to_json(v)))
                .collect();
            format!("{{{}:{{{}}}}}", json_str(&shape.name), parts.join(","))
        }
        // A redacted secret, only in traces (`journal::redacted`).
        Value::Variant(tag, vals) if tag.enum_name == crate::journal::REDACTED => format!(
            "{{\"$redacted\":{}}}",
            vals.first().map_or("null".to_string(), value_to_json)
        ),
        Value::Variant(tag, vals) => format!("{{{}:[{}]}}", json_str(&tag.name), list(vals)),
        // Written only (a `--props` counterexample): no effectful built-in takes one.
        Value::Func(_) | Value::Regex(_) | Value::Rng(_) => json_str(&v.repr()),
        // A handle (0.9.21): its kind and number, so a replay hands out the same ones.
        Value::Handle(h) => format!("{{\"$handle\":[{},{}]}}", json_str(h.kind), h.id),
        Value::Big(n) => format!("{{\"BigInt\":{}}}", json_str(&n.to_string())),
        Value::Heap(h) => format!("{{\"Heap\":[{}]}}", list(&h.sorted())),
        Value::Set(items) => format!("{{\"Set\":[{}]}}", list(&items.to_vec())),
        Value::Bytes(b) => {
            let parts: Vec<String> = b.iter().map(|x| x.to_string()).collect();
            format!("{{\"Bytes\":[{}]}}", parts.join(","))
        }
        Value::Some(x) => format!("{{\"Some\":{}}}", value_to_json(x)),
        Value::None => "{\"None\":null}".into(),
        Value::Ok(x) => format!("{{\"Ok\":{}}}", value_to_json(x)),
        Value::Err(x) => format!("{{\"Err\":{}}}", value_to_json(x)),
    }
}

/// Reads back the values the effectful built-ins take and give: `null`, Bool, Int,
/// Float, Str, lists, tuples, maps, and `Some`/`None`/`Ok`/`Err`. Records and enum
/// variants need the program's types, and no built-in returns one, so they are refused.
pub fn json_to_value(j: &Json) -> Result<Value, String> {
    Ok(match j {
        Json::Null => Value::Unit,
        Json::Bool(b) => Value::Bool(*b),
        Json::Num(n) if n.contains(['.', 'e', 'E']) => {
            Value::Float(n.parse().map_err(|_| format!("`{n}` is not a Float"))?)
        }
        Json::Num(n) => Value::Int(n.parse().map_err(|_| format!("`{n}` is not an Int"))?),
        Json::Str(s) => Value::Str(crate::interp::Text::from(s.clone())),
        Json::Arr(items) => Value::List(Arc::new(
            items
                .iter()
                .map(json_to_value)
                .collect::<Result<Vec<_>, _>>()?,
        )),
        Json::Obj(fields) if fields.len() == 1 => {
            let (k, v) = &fields[0];
            match k.as_str() {
                "$redacted" => match v {
                    Json::Str(what) => crate::journal::redacted(what),
                    _ => return Err("`$redacted` needs a string".into()),
                },
                "$handle" => match v {
                    Json::Arr(kn) if kn.len() == 2 => match (&kn[0], &kn[1]) {
                        (Json::Str(kind), Json::Num(n)) => {
                            let id = n.parse::<i64>().map_err(|_| "`$handle` needs a number")?;
                            match crate::stdtcp::Handle::recorded(kind, id) {
                                Some(h) => Value::Handle(Arc::new(h)),
                                None => return Err(format!("`{kind}` is not a kind of handle")),
                            }
                        }
                        _ => return Err("`$handle` needs [kind, number]".into()),
                    },
                    _ => return Err("`$handle` needs [kind, number]".into()),
                },
                "Some" => Value::Some(Box::new(json_to_value(v)?)),
                "None" => Value::None,
                "Ok" => Value::Ok(Box::new(json_to_value(v)?)),
                "Err" => Value::Err(Box::new(json_to_value(v)?)),
                "Tuple" => match &json_to_value(v)? {
                    Value::List(items) => Value::Tuple(items.to_vec()),
                    _ => return Err("`Tuple` needs an array".into()),
                },
                "Map" | "HashMap" => {
                    let Json::Arr(pairs) = v else {
                        return Err(format!("`{k}` needs an array of [key, value] pairs"));
                    };
                    let mut entries = vec![];
                    for p in pairs {
                        match p {
                            Json::Arr(kv) if kv.len() == 2 => {
                                entries.push((json_to_value(&kv[0])?, json_to_value(&kv[1])?))
                            }
                            _ => {
                                return Err(format!("`{k}` needs an array of [key, value] pairs"));
                            }
                        }
                    }
                    if k == "Map" {
                        Value::Map(Arc::new(crate::interp::MapItems::from_entries(entries)))
                    } else {
                        Value::HMap(Arc::new(crate::interp::HashItems::from_entries(entries)))
                    }
                }
                "Set" => match &json_to_value(v)? {
                    Value::List(items) => Value::Set(Arc::new(crate::interp::SetItems(
                        items
                            .iter()
                            .map(|x| crate::interp::MapKey(x.clone()))
                            .collect(),
                    ))),
                    _ => return Err("`Set` needs an array".into()),
                },
                "Bytes" => match &json_to_value(v)? {
                    Value::List(items) => {
                        let mut out = vec![];
                        for x in items.iter() {
                            match x {
                                Value::Int(n) if (0..=255).contains(n) => out.push(*n as u8),
                                _ => {
                                    return Err(
                                        "`Bytes` needs an array of Ints from 0 to 255".into()
                                    );
                                }
                            }
                        }
                        Value::Bytes(out.into())
                    }
                    _ => return Err("`Bytes` needs an array of Ints from 0 to 255".into()),
                },
                other => return Err(format!("a `{other}` value cannot appear in a trace")),
            }
        }
        Json::Obj(_) => return Err("an object here must have exactly one key".into()),
    })
}
