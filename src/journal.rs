//! The effect journal: `drics run --record`, `drics replay` and `drics test --fakes`
//! (RFC 0006, "the effect journal"; PLAN-TO-RANK-1, section 5, step 2).
//!
//! **Why a trace is complete.** A Drics program can reach the outside world only through
//! a built-in function with an effect label (`FUNCTIONS` in `builtins.rs`): user code has
//! no other way to read a file, the clock or the environment, or to print, because every
//! effect must be declared with `uses` and only built-ins perform one (all methods are
//! pure). The interpreter sends every call of an effectful built-in through one place,
//! `Interp::effect_call`, which is where the journal records and answers. So a trace of
//! those calls is everything the program saw and did; replaying it reproduces the run.
//!
//! The trace format (`"drics_trace": 1`) is JSON:
//!
//! ```json
//! {"drics_trace": 1, "drics": "<the drics version>", "program": "app.drc", "events": [
//!   {"call": "read_file", "effect": "File", "args": ["data.txt"], "result": {"Ok": "1\n2\n"}},
//!   {"call": "print", "effect": "Io", "args": ["3"], "result": null}
//! ]}
//! ```
//!
//! Arguments and results use the value form in `json.rs`. `print` and `eprint` record the
//! text they printed. A trace holds file contents and environment values, so it can hold
//! secrets: treat it like the data it records.
//!
//! **Redaction** (RFC 0011, 3.4; since 0.9.16). The secrets that Drics makes itself are never
//! written in clear: the result of `random.token` and `crypto.password_hash` is recorded as
//! `{"$redacted":"sha256:<hex>"}`, the SHA-256 of the value, and the password that
//! `crypto.password_hash` takes as `{"$redacted":"withheld"}` (a hash of a password would be
//! open to guessing). A replay or `--fakes` that needs such a result stops with R700, and a
//! recording run that redacted one says so with W701. Output is not redacted: a program that
//! prints a token records the line it printed.

use crate::diag::{Diag, json_str};
use crate::interp::Value;
use crate::json::{self, Json, json_to_value, value_to_json};

/// The version of the trace format this build writes and reads.
pub const TRACE_VERSION: i64 = 1;

/// One call of an effectful built-in.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub call: String,
    pub effect: String,
    pub args: Vec<Value>,
    pub result: Value,
    /// In a program of several modules (RFC 0009, 8.6), the module of the named
    /// function that made the call. Readers that do not know it ignore it, so the
    /// trace version stays 1; a program of one file never writes it.
    pub module: Option<String>,
}

impl Event {
    /// The call as source text, as in `read_file("a.txt")`.
    pub fn show(&self) -> String {
        show_call(&self.call, &self.args)
    }

    fn is_output(&self) -> bool {
        is_output(&self.call)
    }
}

/// True for the calls that print (`print`, `eprint`): their text is the program's output.
/// The other `Io` calls (`read_line`, `read_stdin`, `exit`) are answered like any effect.
pub fn is_output(name: &str) -> bool {
    matches!(name, "print" | "eprint")
}

pub fn show_call(name: &str, args: &[Value]) -> String {
    let args: Vec<String> = args
        .iter()
        .map(|a| {
            if redacted_what(a).is_some() {
                return "<redacted>".to_string();
            }
            let r = a.repr();
            // Keep messages short: a file's whole text is not useful here.
            if r.chars().count() > 60 {
                format!("{}...\"", r.chars().take(56).collect::<String>())
            } else {
                r
            }
        })
        .collect();
    format!("{name}({})", args.join(", "))
}

/// A recorded run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trace {
    pub program: String,
    pub events: Vec<Event>,
    /// The `--seed` the run was recorded with (RFC 0011, 3.4), or None. With `tzdb`, it is
    /// one of the header keys that a reader of version 1 ignores, as it ignores `module`.
    pub seed: Option<u64>,
}

impl Trace {
    /// The trace as JSON, one event per line so that traces diff well.
    pub fn to_json(&self) -> String {
        let events: Vec<String> = self
            .events
            .iter()
            .map(|e| {
                let args: Vec<String> = e.args.iter().map(value_to_json).collect();
                let module = match &e.module {
                    Some(m) => format!(",\"module\":{}", json_str(m)),
                    None => String::new(),
                };
                format!(
                    "  {{\"call\":{},\"effect\":{},\"args\":[{}],\"result\":{}{module}}}",
                    json_str(&e.call),
                    json_str(&e.effect),
                    args.join(","),
                    value_to_json(&e.result)
                )
            })
            .collect();
        let seed = match self.seed {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        format!(
            "{{\"drics_trace\":{TRACE_VERSION},\"drics\":{},\"program\":{},\"seed\":{seed},\"tzdb\":{},\"events\":[\n{}\n]}}\n",
            json_str(env!("CARGO_PKG_VERSION")),
            json_str(&self.program),
            json_str(crate::stdtime::TZDB_VERSION),
            events.join(",\n")
        )
    }

    /// Reads a trace. The error is the reason, for E445.
    pub fn parse(text: &str) -> Result<Trace, String> {
        let doc = json::parse(text)?;
        match doc.get("drics_trace") {
            Some(Json::Num(n)) if n == "1" => {}
            Some(Json::Num(n)) => {
                return Err(format!(
                    "it is trace format version {n}, and this Drics reads version {TRACE_VERSION}"
                ));
            }
            _ => {
                return Err(
                    "it has no `\"drics_trace\": 1` field, so it is not a Drics trace".into(),
                );
            }
        }
        let program = doc
            .get("program")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        let Some(Json::Arr(items)) = doc.get("events") else {
            return Err("it has no `events` array".into());
        };
        let mut events = vec![];
        for (i, item) in items.iter().enumerate() {
            let bad = |why: &str| format!("event {} {why}", i + 1);
            let call = item
                .get("call")
                .and_then(Json::as_str)
                .ok_or_else(|| bad("has no `call` name"))?;
            // `fs.list` and the other library calls are intrinsics (`__fs_list`).
            let Some(b) = crate::builtins::function(&crate::builtins::from_public_name(call))
                .filter(|_| !crate::builtins::is_intrinsic(call))
            else {
                return Err(bad(&format!("calls `{call}`, which is not a built-in")));
            };
            let Some(effect) = b.effect else {
                return Err(bad(&format!("calls `{call}`, which has no effect")));
            };
            if let Some(e) = item.get("effect").and_then(Json::as_str)
                && e != effect
            {
                return Err(bad(&format!(
                    "says `{call}` has effect `{e}`, but it has `{effect}`"
                )));
            }
            let args = match item.get("args") {
                Some(Json::Arr(a)) => a
                    .iter()
                    .map(json_to_value)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| bad(&e))?,
                _ => return Err(bad("has no `args` array")),
            };
            let result =
                json_to_value(item.get("result").unwrap_or(&Json::Null)).map_err(|e| bad(&e))?;
            let module = item.get("module").and_then(Json::as_str).map(String::from);
            events.push(Event {
                call: call.to_string(),
                effect: effect.to_string(),
                args,
                result,
                module,
            });
        }
        let seed = match doc.get("seed") {
            None | Some(Json::Null) => None,
            Some(Json::Num(n)) => Some(n.parse::<u64>().map_err(|_| {
                format!("its `seed` is `{n}`, and a seed is a whole number from 0")
            })?),
            Some(_) => return Err("its `seed` is not a number or null".into()),
        };
        Ok(Trace {
            program,
            events,
            seed,
        })
    }

    /// Reads a trace file, or gives the E445 diagnostic.
    pub fn load(path: &str) -> Result<Trace, Diag> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            trace_error(path, &e.to_string())
                .with_fix("give the path of a file written by `drics run --record`")
        })?;
        Trace::parse(&text).map_err(|why| {
            trace_error(path, &why)
                .with_fix("record it again with `drics run <file.drc> --record <trace.json>`")
        })
    }
}

fn trace_error(path: &str, why: &str) -> Diag {
    Diag::error("E445", format!("cannot use the trace `{path}`: {why}"), 0)
}

/// The arguments as the journal keeps them: `print` and `eprint` keep the text printed, and
/// `crypto.password_hash` keeps no password.
pub fn journal_args(name: &str, args: &[Value]) -> Vec<Value> {
    match name {
        "print" | "eprint" => vec![Value::Str(crate::interp::Text::from(
            args.first().map(|v| v.show()).unwrap_or_default(),
        ))],
        "__crypto_password_hash" => args.iter().map(|_| redacted("withheld")).collect(),
        "__http_send" | "__http_send_all" => crate::stdhttp::journal_args(name, args),
        "__proc_run" => crate::stdproc::journal_args(args),
        "__http_reply" => crate::stdserve::journal_reply(args),
        _ => args.to_vec(),
    }
}

/// True for the calls whose result is a secret, which a trace keeps only as its SHA-256.
pub fn is_secret(call: &str) -> bool {
    matches!(call, "random.token" | "crypto.password_hash")
}

/// The enum name of the trace-only value `{"$redacted": ...}`, which no program can name.
pub const REDACTED: &str = "$redacted";

/// The trace-only value `{"$redacted": what}`.
pub fn redacted(what: &str) -> Value {
    Value::Variant(
        std::sync::Arc::new(crate::interp::VariantTag {
            enum_name: REDACTED.into(),
            name: REDACTED.into(),
        }),
        std::sync::Arc::new([Value::Str(crate::interp::Text::from(what.to_string()))]),
    )
}

/// What a `{"$redacted": what}` value says, if `v` is one.
pub fn redacted_what(v: &Value) -> Option<&str> {
    match v {
        Value::Variant(tag, vals) if tag.enum_name == REDACTED => match vals.first() {
            Some(Value::Str(s)) => Some(s.as_str()),
            _ => Some(""),
        },
        _ => None,
    }
}

/// True if `v` is or holds a `{"$redacted": ...}` value: a result the trace cannot answer
/// with (`http.send` with a `set-cookie` header, say).
pub fn has_redacted(v: &Value) -> bool {
    if redacted_what(v).is_some() {
        return true;
    }
    match v {
        Value::Ok(x) | Value::Err(x) | Value::Some(x) => has_redacted(x),
        Value::Tuple(xs) => xs.iter().any(has_redacted),
        Value::List(xs) => xs.iter().any(has_redacted),
        Value::Variant(_, xs) => xs.iter().any(has_redacted),
        _ => false,
    }
}

/// A secret result as the trace keeps it: `{"$redacted": "sha256:<hex>"}` of its text.
pub fn redact(v: &Value) -> Value {
    let text = match v {
        Value::Str(s) => s.as_str().to_string(),
        other => other.repr(),
    };
    let hex: String = crate::stdcrypto::sha256(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    redacted(&format!("sha256:{hex}"))
}

/// The calls of `events` whose results were redacted, each once, in order (for W701).
pub fn redacted_calls(events: &[Event]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for e in events {
        if has_redacted(&e.result) && !out.contains(&e.call) {
            out.push(e.call.clone());
        }
    }
    out
}

/// How the effectful built-ins behave in this run.
#[derive(Debug, Default)]
pub enum Mode {
    /// They touch the world, as usual.
    #[default]
    Live,
    /// They touch the world, and each call is kept.
    Record(Vec<Event>),
    /// They are answered from a trace, in order (`drics replay`).
    Replay(Replayer),
    /// They are answered from a trace by call and arguments (`drics test --fakes`).
    Fakes(Fakes),
}

/// The answers of `drics replay`.
#[derive(Debug)]
pub struct Replayer {
    /// The calls to answer, in order. With `--diff`, output calls are not among them.
    pub events: Vec<Event>,
    pub pos: usize,
    /// `--diff`: output is compared at the end, not call by call.
    pub output_apart: bool,
    /// With `output_apart`, the recorded output lines.
    pub recorded_output: Vec<String>,
}

impl Replayer {
    pub fn new(trace: Trace, output_apart: bool) -> Self {
        let mut recorded_output = vec![];
        let mut events = vec![];
        for e in trace.events {
            if output_apart && e.is_output() {
                recorded_output.push(e.args.first().map(|v| v.show()).unwrap_or_default());
            } else {
                events.push(e);
            }
        }
        Replayer {
            events,
            pos: 0,
            output_apart,
            recorded_output,
        }
    }

    /// The recorded answer to this call, or why the run diverged (R016's message).
    pub fn answer(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        let k = self.pos + 1;
        let shown = show_call(name, args);
        let Some(e) = self.events.get(self.pos) else {
            return Err(format!(
                "the replay diverged at effect call {k}: the program called `{shown}`, but the trace ends after {} call(s)",
                self.events.len()
            ));
        };
        if e.call != name {
            return Err(format!(
                "the replay diverged at effect call {k}: the program called `{shown}`, but the trace has `{}`",
                e.show()
            ));
        }
        if e.args != args {
            return Err(format!(
                "the replay diverged at effect call {k}: the program called `{shown}` with different arguments; the trace has `{}`",
                e.show()
            ));
        }
        self.pos += 1;
        Ok(e.result.clone())
    }

    /// After the program ends: the recorded calls it did not make, as R016's message.
    pub fn leftover(&self) -> Option<String> {
        let e = self.events.get(self.pos)?;
        Some(format!(
            "the replay diverged at effect call {}: the program finished, but the trace has {} more call(s), starting with `{}`",
            self.pos + 1,
            self.events.len() - self.pos,
            e.show()
        ))
    }
}

/// The answers of `drics test --fakes`: the recorded results of each call, by call and
/// arguments, used in order and the last one again when they run out. `write_file`,
/// `fs.write_bytes` and `fs.append` are matched by their path alone. Every test starts again from the first answer.
#[derive(Debug, Default)]
pub struct Fakes {
    /// (call, the arguments that select it, the recorded results, how many are used).
    answers: Vec<(String, Vec<Value>, Vec<Value>, usize)>,
}

impl Fakes {
    pub fn new(trace: &Trace) -> Self {
        let mut f = Fakes::default();
        for e in &trace.events {
            if e.is_output() {
                continue;
            }
            let args = Self::key(&e.call, &e.args);
            match f.find(&e.call, &args) {
                Some(i) => f.answers[i].2.push(e.result.clone()),
                None => f
                    .answers
                    .push((e.call.clone(), args, vec![e.result.clone()], 0)),
            }
        }
        f
    }

    fn key(name: &str, args: &[Value]) -> Vec<Value> {
        // `http.send`: the method, URL and body (RFC 0011, 3.5).
        if let Some(k) = crate::stdhttp::fakes_key(name, args) {
            return k;
        }
        // The server and `std.tcp` (RFC 0011, Appendix A; 0.9.21).
        if let Some(k) = crate::stdtcp::fakes_key(name, args) {
            return k;
        }
        match name {
            // `proc.run`: the program and its arguments (RFC 0011, Appendix A; 0.9.20).
            "proc.run" => crate::stdproc::fakes_key(args),
            // A write is answered by its path, whatever it writes (RFC 0011, 3.5).
            "write_file" | "fs.write_bytes" | "fs.append" => args.iter().take(1).cloned().collect(),
            // Draws and the clock are one sequence each, whatever they are asked (RFC 0011, 3.5).
            _ if name.starts_with("random.") || name == "time.sleep" => vec![],
            _ => args.to_vec(),
        }
    }

    fn find(&self, name: &str, args: &[Value]) -> Option<usize> {
        self.answers
            .iter()
            .position(|(n, a, _, _)| n == name && a.as_slice() == args)
    }

    /// Every test starts from the first recorded answer.
    pub fn reset(&mut self) {
        for a in &mut self.answers {
            a.3 = 0;
        }
    }

    /// True if the trace has answers for this call, used up or not.
    pub fn knows(&self, name: &str, args: &[Value]) -> bool {
        self.find(name, &Self::key(name, args)).is_some()
    }

    pub fn answer(&mut self, name: &str, args: &[Value]) -> Option<Value> {
        let i = self.find(name, &Self::key(name, args))?;
        let (_, _, results, used) = &mut self.answers[i];
        // The calls that a loop makes until they end (`http.next`, `tcp.read`, `tcp.accept`)
        // are not answered again when their answers run out (0.9.21): the loop ends.
        if *used >= results.len() && crate::stdtcp::fakes_end(name).is_some() {
            return None;
        }
        let v = results[(*used).min(results.len() - 1)].clone();
        *used += 1;
        Some(v)
    }
}
