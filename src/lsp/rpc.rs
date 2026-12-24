//! JSON-RPC 2.0 over the LSP base protocol: `Content-Length` framing, and JSON
//! written back out (RFC 0012, B.4). The reader is `crate::json`; this file adds the
//! writer and the few helpers the server needs. No dependencies.

use std::io::{BufRead, Read, Write};

use crate::diag::json_str;
use crate::json::Json;

/// The largest message body the server reads. A bigger one is read and thrown away.
pub const MAX_BODY: usize = 64 << 20;
/// The longest header line the server reads.
const MAX_HEADER_LINE: u64 = 8 << 10;

// The JSON-RPC and LSP error codes the server sends.
pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;
pub const SERVER_NOT_INITIALIZED: i64 = -32002;
/// LSP's RequestFailed: a valid request the server refuses, such as a rename that would
/// clash with another name.
pub const REQUEST_FAILED: i64 = -32803;

/// What came in on the wire.
#[derive(Debug)]
pub enum Frame {
    /// A message body.
    Body(Vec<u8>),
    /// A header without a usable `Content-Length`, or a body too big: the message is
    /// skipped and the server goes on with the next one.
    Bad(String),
    /// The input ended.
    Eof,
}

/// Reads one message: header lines up to an empty line, then the body.
pub fn read_frame(r: &mut impl BufRead) -> Frame {
    let mut length: Option<usize> = None;
    let mut bad: Option<String> = None;
    let mut any = false;
    loop {
        let mut line = vec![];
        match r
            .by_ref()
            .take(MAX_HEADER_LINE)
            .read_until(b'\n', &mut line)
        {
            Ok(0) | Err(_) => return Frame::Eof,
            Ok(_) => {}
        }
        if !line.ends_with(b"\n") {
            // Too long, or the input ended inside a header.
            if (line.len() as u64) < MAX_HEADER_LINE {
                return Frame::Eof;
            }
            bad = Some("a header line is too long".into());
            continue;
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_end_matches(['\r', '\n']);
        if text.is_empty() {
            if !any {
                // A blank line between messages: not a header yet.
                continue;
            }
            break;
        }
        any = true;
        let Some((name, value)) = text.split_once(':') else {
            bad = Some(format!("`{text}` is not a header"));
            continue;
        };
        if name.trim().eq_ignore_ascii_case("content-length") {
            match value.trim().parse::<usize>() {
                Ok(n) => length = Some(n),
                Err(_) => bad = Some(format!("bad Content-Length `{}`", value.trim())),
            }
        }
    }
    if let Some(why) = bad {
        return Frame::Bad(why);
    }
    let Some(n) = length else {
        return Frame::Bad("no Content-Length header".into());
    };
    if n > MAX_BODY {
        // Throw the body away, so that the next message is read from its start.
        let mut sink = std::io::sink();
        return match std::io::copy(&mut r.by_ref().take(n as u64), &mut sink) {
            Ok(k) if k == n as u64 => Frame::Bad(format!("a message of {n} bytes is too big")),
            _ => Frame::Eof,
        };
    }
    let mut body = vec![0u8; n];
    match r.read_exact(&mut body) {
        Ok(()) => Frame::Body(body),
        Err(_) => Frame::Eof,
    }
}

/// Writes one message with its header.
pub fn write_frame(w: &mut impl Write, msg: &Json) -> std::io::Result<()> {
    let body = to_string(msg);
    write!(w, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    w.flush()
}

/// JSON text for a value.
pub fn to_string(j: &Json) -> String {
    let mut out = String::new();
    write(j, &mut out);
    out
}

fn write(j: &Json, out: &mut String) {
    match j {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Num(n) => out.push_str(n),
        Json::Str(s) => out.push_str(&json_str(s)),
        Json::Arr(items) => {
            out.push('[');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(x, out);
            }
            out.push(']');
        }
        Json::Obj(fields) => {
            out.push('{');
            for (i, (k, v)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&json_str(k));
                out.push(':');
                write(v, out);
            }
            out.push('}');
        }
    }
}

// ---------- building and reading values ----------

pub fn obj(fields: Vec<(&str, Json)>) -> Json {
    Json::Obj(
        fields
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

pub fn s(x: &str) -> Json {
    Json::Str(x.to_string())
}

pub fn num(n: i64) -> Json {
    Json::Num(n.to_string())
}

/// The value at a path of keys, such as `["textDocument", "uri"]`.
pub fn at<'j>(j: &'j Json, path: &[&str]) -> Option<&'j Json> {
    let mut cur = j;
    for k in path {
        cur = cur.get(k)?;
    }
    Some(cur)
}

pub fn str_at<'j>(j: &'j Json, path: &[&str]) -> Option<&'j str> {
    at(j, path).and_then(|v| v.as_str())
}

/// A whole number at a path, if it is one and fits.
pub fn int_at(j: &Json, path: &[&str]) -> Option<i64> {
    match at(j, path)? {
        Json::Num(n) => n.parse::<i64>().ok(),
        _ => None,
    }
}

pub fn arr_at<'j>(j: &'j Json, path: &[&str]) -> &'j [Json] {
    match at(j, path) {
        Some(Json::Arr(items)) => items,
        _ => &[],
    }
}

/// A response with a result.
pub fn response(id: &Json, result: Json) -> Json {
    obj(vec![
        ("jsonrpc", s("2.0")),
        ("id", id.clone()),
        ("result", result),
    ])
}

/// A response with an error.
pub fn error(id: &Json, code: i64, message: &str) -> Json {
    obj(vec![
        ("jsonrpc", s("2.0")),
        ("id", id.clone()),
        (
            "error",
            obj(vec![("code", num(code)), ("message", s(message))]),
        ),
    ])
}

/// A notification from the server.
pub fn notification(method: &str, params: Json) -> Json {
    obj(vec![
        ("jsonrpc", s("2.0")),
        ("method", s(method)),
        ("params", params),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(input: &str) -> Vec<String> {
        let mut r = std::io::BufReader::new(input.as_bytes());
        let mut out = vec![];
        loop {
            match read_frame(&mut r) {
                Frame::Body(b) => out.push(String::from_utf8(b).unwrap()),
                Frame::Bad(why) => out.push(format!("bad: {why}")),
                Frame::Eof => return out,
            }
        }
    }

    #[test]
    fn frames_are_read_by_content_length() {
        let input = "Content-Length: 2\r\n\r\n{}Content-Type: x\r\ncontent-length: 4\r\n\r\nnull";
        assert_eq!(frames(input), vec!["{}", "null"]);
        assert_eq!(
            frames("Content-Length: x\r\n\r\n"),
            vec!["bad: bad Content-Length `x`"]
        );
        assert_eq!(
            frames("Foo: 1\r\n\r\n"),
            vec!["bad: no Content-Length header"]
        );
        // The input ends inside a body.
        assert!(frames("Content-Length: 10\r\n\r\nabc").is_empty());
    }

    #[test]
    fn json_round_trips_with_escapes_and_non_ascii() {
        let text = r#"{"a":[1,-2.5e3,true,null],"b":"x\"y\\z\n\u0001é😀"}"#;
        let j = crate::json::parse(text).unwrap();
        let back = to_string(&j);
        assert_eq!(crate::json::parse(&back).unwrap(), j);
        assert!(back.contains("é😀"));
    }
}
