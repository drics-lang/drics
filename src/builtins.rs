//! The built-in functions, methods and effects, shared by the checker and the interpreter.

/// Effects a function can declare with `uses`.
pub const EFFECTS: &[(&str, &str)] = &[
    (
        "Io",
        "the terminal: printing, reading standard input, ending the run",
    ),
    ("File", "reading and writing files"),
    ("Clock", "reading the current time"),
    (
        "Env",
        "reading environment variables, the arguments and the current directory",
    ),
    (
        "Net",
        "network access: the HTTP client of std.http (narrowed with Net:HOST and Net:HOST:PORT)",
    ),
    (
        "Proc",
        "starting programs: std.proc (narrowed with Proc:PROGRAM; no shell, an explicit environment)",
    ),
    (
        "Random",
        "random numbers: std.random, and the salt of crypto.password_hash (seeded with --seed and in drics test; tokens and salts only in drics test)",
    ),
];

pub struct BuiltinFn {
    pub name: &'static str,
    pub arity: usize,
    pub effect: Option<&'static str>,
    pub signature: &'static str,
}

pub const FUNCTIONS: &[BuiltinFn] = &[
    BuiltinFn {
        name: "print",
        arity: 1,
        effect: Some("Io"),
        signature: "print(value)",
    },
    BuiltinFn {
        name: "eprint",
        arity: 1,
        effect: Some("Io"),
        signature: "eprint(value) (prints to standard error)",
    },
    BuiltinFn {
        name: "read_file",
        arity: 1,
        effect: Some("File"),
        signature: "read_file(path: Str) -> Result<Str, Str>",
    },
    BuiltinFn {
        name: "write_file",
        arity: 2,
        effect: Some("File"),
        signature: "write_file(path: Str, text: Str) -> Result<Unit, Str>",
    },
    BuiltinFn {
        name: "now_ms",
        arity: 0,
        effect: Some("Clock"),
        signature: "now_ms() -> Int",
    },
    BuiltinFn {
        name: "env_var",
        arity: 1,
        effect: Some("Env"),
        signature: "env_var(name: Str) -> Option<Str>",
    },
    // The prelude additions of RFC 0011, Section 9.1 (0.9.10).
    BuiltinFn {
        name: "args",
        arity: 0,
        effect: Some("Env"),
        signature: "args() -> List<Str> (the arguments after the program file)",
    },
    BuiltinFn {
        name: "env_vars",
        arity: 0,
        effect: Some("Env"),
        signature: "env_vars() -> Map<Str, Str> (every environment variable, or the granted ones)",
    },
    BuiltinFn {
        name: "cwd",
        arity: 0,
        effect: Some("Env"),
        signature: "cwd() -> Str (the current directory)",
    },
    BuiltinFn {
        name: "read_line",
        arity: 0,
        effect: Some("Io"),
        signature: "read_line() -> Option<Str> (a line of standard input, without its line end; None at the end)",
    },
    BuiltinFn {
        name: "read_stdin",
        arity: 0,
        effect: Some("Io"),
        signature: "read_stdin() -> Result<Str, Str> (all of standard input)",
    },
    BuiltinFn {
        name: "exit",
        arity: 1,
        effect: Some("Io"),
        signature: "exit(code: Int) (ends the run with that status, 0 to 255, after the output is flushed)",
    },
    BuiltinFn {
        name: "range",
        arity: 2,
        effect: None,
        signature: "range(start: Int, end: Int) -> List<Int>",
    },
    BuiltinFn {
        name: "min",
        arity: 2,
        effect: None,
        signature: "min(a, b)",
    },
    BuiltinFn {
        name: "max",
        arity: 2,
        effect: None,
        signature: "max(a, b)",
    },
    BuiltinFn {
        name: "Ok",
        arity: 1,
        effect: None,
        signature: "Ok(value) -> Result",
    },
    BuiltinFn {
        name: "Err",
        arity: 1,
        effect: None,
        signature: "Err(error) -> Result",
    },
    BuiltinFn {
        name: "Some",
        arity: 1,
        effect: None,
        signature: "Some(value) -> Option",
    },
    BuiltinFn {
        name: "Map",
        arity: 0,
        effect: None,
        signature: "Map() -> Map<K, V> (an empty map)",
    },
    BuiltinFn {
        name: "Heap",
        arity: 0,
        effect: None,
        signature: "Heap() -> Heap<T> (an empty heap; `pop` gives the smallest item)",
    },
    BuiltinFn {
        name: "big",
        arity: 1,
        effect: None,
        signature: "big(n: Int) -> BigInt",
    },
    BuiltinFn {
        name: "Set",
        arity: 0,
        effect: None,
        signature: "Set() -> Set<T> (an empty set, ordered like the keys of a Map)",
    },
    BuiltinFn {
        name: "Bytes.from_list",
        arity: 1,
        effect: None,
        signature: "Bytes.from_list(xs: List<Int>) -> Bytes (each Int from 0 to 255)",
    },
    BuiltinFn {
        name: "from_code",
        arity: 1,
        effect: None,
        signature: "from_code(code: Int) -> Str (the character with that Unicode code point)",
    },
    // The intrinsics of the standard library (RFC 0011, 2.3): only its modules can call them.
    BuiltinFn {
        name: "__r701",
        arity: 1,
        effect: None,
        signature: "__r701(message: Str) (std.json only: stops the program with R701 and the message)",
    },
    // The Rust fast path of `std.json` (0.9.13): pure, and checked against the Drics
    // reference in `std/json.drc` (`parse_reference`, `write_text_reference`).
    BuiltinFn {
        name: "__json_parse",
        arity: 1,
        effect: None,
        signature: "__json_parse(text: Str) -> Result<Value, Str> (std.json only: what `parse_reference` gives)",
    },
    BuiltinFn {
        name: "__json_write",
        arity: 2,
        effect: None,
        signature: "__json_write(v: Value, step: Int) -> Option<Str> (std.json only: what `write_text_reference` gives; None for a NaN or an infinity)",
    },
    // The pure intrinsics of `std.regex` (RFC 0011, 5; 0.9.13), on the vendored `regex`
    // crate (`stdregex.rs`): linear time in the text, deterministic, no effect.
    BuiltinFn {
        name: "__regex_new",
        arity: 1,
        effect: None,
        signature: "__regex_new(pattern: Str) -> Result<Regex, Str> (std.regex only: `regex.new`)",
    },
    BuiltinFn {
        name: "__regex_is_match",
        arity: 2,
        effect: None,
        signature: "__regex_is_match(re: Regex, text: Str) -> Bool (std.regex only: `regex.is_match`)",
    },
    BuiltinFn {
        name: "__regex_find",
        arity: 2,
        effect: None,
        signature: "__regex_find(re: Regex, text: Str) -> Option<(Str, Int, Int, List<Option<Str>>, List<(Str, Str)>)> (std.regex only: `regex.find`)",
    },
    BuiltinFn {
        name: "__regex_find_all",
        arity: 2,
        effect: None,
        signature: "__regex_find_all(re: Regex, text: Str) -> List<(Str, Int, Int, List<Option<Str>>, List<(Str, Str)>)> (std.regex only: `regex.find_all`)",
    },
    BuiltinFn {
        name: "__regex_replace_all",
        arity: 3,
        effect: None,
        signature: "__regex_replace_all(re: Regex, text: Str, with: Str) -> Str (std.regex only: `regex.replace_all`)",
    },
    BuiltinFn {
        name: "__regex_split",
        arity: 2,
        effect: None,
        signature: "__regex_split(re: Regex, text: Str) -> List<Str> (std.regex only: `regex.split`)",
    },
    BuiltinFn {
        name: "__regex_escape",
        arity: 1,
        effect: None,
        signature: "__regex_escape(text: Str) -> Str (std.regex only: `regex.escape`)",
    },
    // The effectful intrinsics of `std.fs` (RFC 0011, Appendix A; 0.9.12). Each is one
    // journal event, named as `public_name` gives it (`fs.list`), and each path argument is
    // checked against the `File` grants for its access (`sandbox::file_access`).
    BuiltinFn {
        name: "__fs_read_bytes",
        arity: 1,
        effect: Some("File"),
        signature: "__fs_read_bytes(path: Str) -> Result<Bytes, Str> (std.fs only: `fs.read_bytes`)",
    },
    BuiltinFn {
        name: "__fs_write_bytes",
        arity: 2,
        effect: Some("File"),
        signature: "__fs_write_bytes(path: Str, data: Bytes) -> Result<Unit, Str> (std.fs only: `fs.write_bytes`)",
    },
    BuiltinFn {
        name: "__fs_append",
        arity: 2,
        effect: Some("File"),
        signature: "__fs_append(path: Str, text: Str) -> Result<Unit, Str> (std.fs only: `fs.append`)",
    },
    BuiltinFn {
        name: "__fs_list",
        arity: 1,
        effect: Some("File"),
        signature: "__fs_list(dir: Str) -> Result<List<Str>, Str> (std.fs only: `fs.list`)",
    },
    BuiltinFn {
        name: "__fs_walk",
        arity: 1,
        effect: Some("File"),
        signature: "__fs_walk(dir: Str) -> Result<List<Result<Str, Str>>, Str> (std.fs only: `fs.walk`)",
    },
    BuiltinFn {
        name: "__fs_stat",
        arity: 1,
        effect: Some("File"),
        signature: "__fs_stat(path: Str) -> Result<Option<(Bool, Bool, Bool, Int, Int)>, Str> (std.fs only: `fs.stat`)",
    },
    BuiltinFn {
        name: "__fs_exists",
        arity: 1,
        effect: Some("File"),
        signature: "__fs_exists(path: Str) -> Bool (std.fs only: `fs.exists`)",
    },
    BuiltinFn {
        name: "__fs_make_dir",
        arity: 1,
        effect: Some("File"),
        signature: "__fs_make_dir(path: Str) -> Result<Unit, Str> (std.fs only: `fs.make_dir`)",
    },
    BuiltinFn {
        name: "__fs_remove",
        arity: 1,
        effect: Some("File"),
        signature: "__fs_remove(path: Str) -> Result<Unit, Str> (std.fs only: `fs.remove`)",
    },
    BuiltinFn {
        name: "__fs_remove_tree",
        arity: 1,
        effect: Some("File"),
        signature: "__fs_remove_tree(path: Str) -> Result<Unit, Str> (std.fs only: `fs.remove_tree`)",
    },
    BuiltinFn {
        name: "__fs_rename",
        arity: 2,
        effect: Some("File"),
        signature: "__fs_rename(from: Str, to: Str) -> Result<Unit, Str> (std.fs only: `fs.rename`)",
    },
    BuiltinFn {
        name: "__fs_copy",
        arity: 2,
        effect: Some("File"),
        signature: "__fs_copy(from: Str, to: Str) -> Result<Unit, Str> (std.fs only: `fs.copy`)",
    },
    BuiltinFn {
        name: "__fs_temp_dir",
        arity: 0,
        effect: Some("File"),
        signature: "__fs_temp_dir() -> Result<Str, Str> (std.fs only: `fs.temp_dir`)",
    },
    // The intrinsics of `std.time` (RFC 0011, 6 and Appendix A; 0.9.14), `stdtime.rs`. Only
    // reading the clock is `Clock`, and learning the machine's zone `Env`: each of those is one
    // journal event (`time.now`, ...). The rest are pure, on the embedded tz database.
    BuiltinFn {
        name: "__time_now",
        arity: 0,
        effect: Some("Clock"),
        signature: "__time_now() -> Int (std.time only: `time.now`, nanoseconds since 1970)",
    },
    BuiltinFn {
        name: "__time_monotonic",
        arity: 0,
        effect: Some("Clock"),
        signature: "__time_monotonic() -> Int (std.time only: `time.monotonic`, nanoseconds from an arbitrary start)",
    },
    BuiltinFn {
        name: "__time_sleep",
        arity: 1,
        effect: Some("Clock"),
        signature: "__time_sleep(ns: Int) (std.time only: `time.sleep`)",
    },
    BuiltinFn {
        name: "__time_local_zone",
        arity: 0,
        effect: Some("Env"),
        signature: "__time_local_zone() -> Str (std.time only: `time.local_zone`)",
    },
    BuiltinFn {
        name: "__time_days",
        arity: 3,
        effect: None,
        signature: "__time_days(year: Int, month: Int, day: Int) -> Int (std.time only: the day number since 1970-01-01; R006 for a date that is not one)",
    },
    BuiltinFn {
        name: "__time_civil",
        arity: 1,
        effect: None,
        signature: "__time_civil(days: Int) -> (Int, Int, Int) (std.time only: the date of a day number; R006 outside the years -9999 to 9999)",
    },
    BuiltinFn {
        name: "__time_check",
        arity: 7,
        effect: None,
        signature: "__time_check(year: Int, month: Int, day: Int, hour: Int, minute: Int, second: Int, ns: Int) -> Result<Unit, Str> (std.time only)",
    },
    BuiltinFn {
        name: "__time_split",
        arity: 2,
        effect: None,
        signature: "__time_split(ns: Int, zone: Str) -> Result<(Int, Int, Int, Int, Int, Int, Int), Str> (std.time only: `time.in_zone`)",
    },
    BuiltinFn {
        name: "__time_join",
        arity: 8,
        effect: None,
        signature: "__time_join(year: Int, month: Int, day: Int, hour: Int, minute: Int, second: Int, ns: Int, zone: Str) -> Result<Int, Str> (std.time only: `time.from_zone`)",
    },
    BuiltinFn {
        name: "__time_format_rfc3339",
        arity: 1,
        effect: None,
        signature: "__time_format_rfc3339(ns: Int) -> Str (std.time only: `time.format_rfc3339`)",
    },
    BuiltinFn {
        name: "__time_parse_rfc3339",
        arity: 1,
        effect: None,
        signature: "__time_parse_rfc3339(text: Str) -> Result<Int, Str> (std.time only: `time.parse_rfc3339`)",
    },
    // The intrinsics of `std.random` (RFC 0011, 9.5 and Appendix A; 0.9.14), `stdrandom.rs`.
    // Each draw is `Random` and one journal event (`random.int`, ...); the `Rng` ones are pure.
    BuiltinFn {
        name: "__random_int",
        arity: 2,
        effect: Some("Random"),
        signature: "__random_int(lo: Int, hi: Int) -> Int (std.random only: `random.int`)",
    },
    BuiltinFn {
        name: "__random_float",
        arity: 0,
        effect: Some("Random"),
        signature: "__random_float() -> Float (std.random only: `random.float`)",
    },
    BuiltinFn {
        name: "__random_bytes",
        arity: 1,
        effect: Some("Random"),
        signature: "__random_bytes(n: Int) -> Bytes (std.random only: `random.bytes`)",
    },
    BuiltinFn {
        name: "__random_shuffle",
        arity: 1,
        effect: Some("Random"),
        signature: "__random_shuffle(n: Int) -> List<Int> (std.random only: `random.shuffle`, a permutation of 0 to n - 1)",
    },
    BuiltinFn {
        name: "__random_pick",
        arity: 1,
        effect: Some("Random"),
        signature: "__random_pick(n: Int) -> Int (std.random only: `random.pick`, an index from 0 to n - 1)",
    },
    BuiltinFn {
        name: "__random_uuid",
        arity: 0,
        effect: Some("Random"),
        signature: "__random_uuid() -> Str (std.random only: `random.uuid`)",
    },
    BuiltinFn {
        name: "__random_token",
        arity: 1,
        effect: Some("Random"),
        signature: "__random_token(n_bytes: Int) -> Str (std.random only: `random.token`)",
    },
    BuiltinFn {
        name: "__random_seeded",
        arity: 1,
        effect: None,
        signature: "__random_seeded(seed: Int) -> Rng (std.random only: `random.seeded`)",
    },
    BuiltinFn {
        name: "__random_next_int",
        arity: 3,
        effect: None,
        signature: "__random_next_int(g: Rng, lo: Int, hi: Int) -> (Int, Rng) (std.random only: `random.next_int`)",
    },
    BuiltinFn {
        name: "__random_next_float",
        arity: 1,
        effect: None,
        signature: "__random_next_float(g: Rng) -> (Float, Rng) (std.random only: `random.next_float`)",
    },
    // The intrinsics of `std.hash` and `std.crypto` (RFC 0011, 9.5 and Appendix A; 0.9.16),
    // `stdcrypto.rs`, on the vendored `ring` and `argon2` crates. All pure but the password
    // hash, which draws its salt (`Random`, one journal event, its argument and result redacted).
    BuiltinFn {
        name: "__hash_sha256",
        arity: 1,
        effect: None,
        signature: "__hash_sha256(data: Bytes) -> Bytes (std.hash only: `hash.sha256`)",
    },
    BuiltinFn {
        name: "__hash_sha512",
        arity: 1,
        effect: None,
        signature: "__hash_sha512(data: Bytes) -> Bytes (std.hash only: `hash.sha512`)",
    },
    BuiltinFn {
        name: "__hash_legacy_sha1",
        arity: 1,
        effect: None,
        signature: "__hash_legacy_sha1(data: Bytes) -> Bytes (std.hash only: `hash.legacy_sha1`)",
    },
    BuiltinFn {
        name: "__crypto_hmac_sha256",
        arity: 2,
        effect: None,
        signature: "__crypto_hmac_sha256(key: Bytes, message: Bytes) -> Bytes (std.crypto only: `crypto.hmac_sha256`)",
    },
    BuiltinFn {
        name: "__crypto_equal",
        arity: 2,
        effect: None,
        signature: "__crypto_equal(a: Bytes, b: Bytes) -> Bool (std.crypto only: `crypto.equal`, constant time)",
    },
    BuiltinFn {
        name: "__crypto_password_hash",
        arity: 1,
        effect: Some("Random"),
        signature: "__crypto_password_hash(password: Str) -> Str (std.crypto only: `crypto.password_hash`)",
    },
    BuiltinFn {
        name: "__crypto_password_verify",
        arity: 2,
        effect: None,
        signature: "__crypto_password_verify(password: Str, hash: Str) -> Bool (std.crypto only: `crypto.password_verify`)",
    },
    // The intrinsics of `std.url` and `std.http` (RFC 0011, 7.1, 7.2 and Appendix A; 0.9.19),
    // `stdurl.rs` and `stdhttp.rs`. The parser is pure; each send is one `Net` journal event.
    BuiltinFn {
        name: "__url_parse",
        arity: 1,
        effect: None,
        signature: "__url_parse(s: Str) -> Result<(Str, Str, Option<Int>, Str, Option<Str>, Option<Str>), Str> (std.url only: `url.parse`)",
    },
    BuiltinFn {
        name: "__http_send",
        arity: 5,
        effect: Some("Net"),
        signature: "__http_send(method: Str, url: Str, headers: List<(Str, Str)>, body: Bytes, timeout_ms: Int) -> Result<(Int, List<(Str, Str)>, Bytes), Str> (std.http only: `http.send`)",
    },
    BuiltinFn {
        name: "__http_send_all",
        arity: 1,
        effect: Some("Net"),
        signature: "__http_send_all(reqs: List<(Str, Str, List<(Str, Str)>, Bytes, Int)>) -> List<Result<(Int, List<(Str, Str)>, Bytes), Str>> (std.http only: `http.send_all`)",
    },
    // The server of `std.http` (RFC 0011, 7.3 and Appendix A; 0.9.21), `stdserve.rs`: listening,
    // each request in and each response out is one `Net` journal event, so a recorded server
    // replays with no socket.
    BuiltinFn {
        name: "__http_listen",
        arity: 11,
        effect: Some("Net"),
        signature: "__http_listen(addr: Str, max_line: Int, max_head: Int, max_headers: Int, max_body: Int, read_timeout_ms: Int, write_timeout_ms: Int, idle_timeout_ms: Int, max_conns: Int, max_keep_alive: Int, max_requests: Int) -> Result<Server, Str> (std.http only: `http.serve`)",
    },
    BuiltinFn {
        name: "__http_next",
        arity: 1,
        effect: Some("Net"),
        signature: "__http_next(s: Server) -> Result<Option<(Int, Str, Str, List<(Str, Str)>, Bytes)>, Str> (std.http only: `http.serve`)",
    },
    BuiltinFn {
        name: "__http_reply",
        arity: 5,
        effect: Some("Net"),
        signature: "__http_reply(s: Server, id: Int, status: Int, headers: List<(Str, Str)>, body: Bytes) -> Result<Unit, Str> (std.http only: `http.serve`)",
    },
    // The intrinsics of `std.tcp` (RFC 0011, 7.4 and Appendix A; 0.9.21), `stdtcp.rs`: each one
    // `Net` journal event; handles are numbered in order of creation.
    BuiltinFn {
        name: "__tcp_connect",
        arity: 4,
        effect: Some("Net"),
        signature: "__tcp_connect(host: Str, port: Int, tls: Bool, timeout_ms: Int) -> Result<Conn, Str> (std.tcp only: `tcp.connect`, `tcp.connect_tls`)",
    },
    BuiltinFn {
        name: "__tcp_read",
        arity: 3,
        effect: Some("Net"),
        signature: "__tcp_read(c: Conn, max: Int, timeout_ms: Int) -> Result<Bytes, Str> (std.tcp only: `tcp.read`)",
    },
    BuiltinFn {
        name: "__tcp_write",
        arity: 3,
        effect: Some("Net"),
        signature: "__tcp_write(c: Conn, data: Bytes, timeout_ms: Int) -> Result<Unit, Str> (std.tcp only: `tcp.write`)",
    },
    BuiltinFn {
        name: "__tcp_close",
        arity: 1,
        effect: Some("Net"),
        signature: "__tcp_close(c: Conn) -> Unit (std.tcp only: `tcp.close`)",
    },
    BuiltinFn {
        name: "__tcp_listen",
        arity: 1,
        effect: Some("Net"),
        signature: "__tcp_listen(addr: Str) -> Result<Listener, Str> (std.tcp only: `tcp.listen`)",
    },
    BuiltinFn {
        name: "__tcp_accept",
        arity: 2,
        effect: Some("Net"),
        signature: "__tcp_accept(l: Listener, timeout_ms: Int) -> Result<Conn, Str> (std.tcp only: `tcp.accept`)",
    },
    BuiltinFn {
        name: "__tcp_local_addr",
        arity: 1,
        effect: Some("Net"),
        signature: "__tcp_local_addr(l: Listener) -> Str (std.tcp only: `tcp.local_addr`)",
    },
    // The intrinsic of `std.proc` (RFC 0011, 8 and Appendix A; 0.9.20), `stdproc.rs`: one
    // `Proc` journal event for each program run.
    BuiltinFn {
        name: "__proc_run",
        arity: 9,
        effect: Some("Proc"),
        signature: "__proc_run(program: Str, args: List<Str>, env: List<(Str, Str)>, inherit_path: Bool, dir: Option<Str>, stdin: Bytes, timeout_ms: Int, max_output: Int, secret: List<Str>) -> Result<(Int, Option<Int>, Str, Str, Bool, Bool), Str> (std.proc only: `proc.run`)",
    },
];

/// True for an intrinsic of the standard library, which only its modules can call.
pub fn is_intrinsic(name: &str) -> bool {
    name.starts_with("__")
}

/// Whether a call of `name` always means the built-in intrinsic, whatever the program
/// defines: an intrinsic of FUNCTIONS (not a derived one, which is a function of its std
/// module). A program cannot define such a name (E034), and the checkers and both engines
/// bind the call to the built-in even so, so that no function can take over std's calls
/// (proofs/FINDINGS.md, F-16, N1).
pub fn binds_to_intrinsic(name: &str) -> bool {
    is_intrinsic(name) && function(name).is_some()
}

/// The name a built-in has in traces and messages: `fs.list` for the intrinsic
/// `__fs_list` (RFC 0011, Appendix A), and its own name for any other.
pub fn public_name(name: &str) -> String {
    for module in [
        "fs", "time", "random", "hash", "crypto", "url", "http", "proc", "tcp",
    ] {
        if let Some(f) = name.strip_prefix(&format!("__{module}_")) {
            return format!("{module}.{f}");
        }
    }
    name.to_string()
}

/// The built-in that a trace's call name stands for: `__fs_list` for `fs.list`.
pub fn from_public_name(call: &str) -> String {
    for module in [
        "fs", "time", "random", "hash", "crypto", "url", "http", "proc", "tcp",
    ] {
        if let Some(f) = call.strip_prefix(&format!("{module}.")) {
            return format!("__{module}_{f}");
        }
    }
    call.to_string()
}

/// An intrinsic that the toolchain writes in Drics for each type it is used at, instead of
/// a function in Rust (RFC 0011, 4.1: "the native backend generates one decoder per type").
/// Each is private to its standard module, pure, and generic over one `T: Data`. This list
/// is the trusted one: `derive.rs` writes exactly these, and `modules::intrinsic_mismatches`
/// requires the `.drc` declarations to agree with it.
pub struct Derived {
    pub name: &'static str,
    /// The standard module that declares it (`json` for `std.json`).
    pub module: &'static str,
    pub arity: usize,
    pub signature: &'static str,
}

pub const DERIVED: &[Derived] = &[
    Derived {
        name: "__to_value",
        module: "json",
        arity: 1,
        signature: "__to_value<T: Data>(x: T) -> Value",
    },
    Derived {
        name: "__from_value",
        module: "json",
        arity: 1,
        signature: "__from_value<T: Data>(v: Value) -> Result<T, Str> (the error is `json.Fail`'s text form)",
    },
    Derived {
        name: "__from_row",
        module: "csv",
        arity: 1,
        signature: "__from_row<T: Data>(row: Map<Str, Str>) -> Result<T, Str>",
    },
    Derived {
        name: "__to_row",
        module: "csv",
        arity: 1,
        signature: "__to_row<T: Data>(x: T) -> List<Str>",
    },
    Derived {
        name: "__header",
        module: "csv",
        arity: 1,
        signature: "__header<T: Data>(rows: List<T>) -> List<Str>",
    },
    Derived {
        name: "__fields",
        module: "cli",
        arity: 1,
        signature: "__fields<T: Data>(witness: List<T>) -> List<(Str, Str)> (each field's key and type, as written; for a type that is not a record, one pair (\"\", its type))",
    },
];

/// The opaque types of the standard library (RFC 0011, 1 and 10): a record type with no
/// fields that Drics code can hold and pass, but not build, compare, order or encode. Only
/// intrinsics make its values. Each comes with the function that makes one, for E705.
pub const OPAQUE: &[(&str, &str)] = &[
    ("std.regex.Regex", "regex.new"),
    ("std.random.Rng", "random.seeded"),
    ("std.tcp.Conn", "tcp.connect"),
    ("std.tcp.Listener", "tcp.listen"),
    ("std.http.Server", "http.serve"),
];

/// The function that makes values of the opaque type `name`, if it is one.
pub fn opaque(name: &str) -> Option<&'static str> {
    OPAQUE.iter().find(|(t, _)| *t == name).map(|(_, f)| *f)
}

/// The derived intrinsic named `name`, if there is one.
pub fn derived(name: &str) -> Option<&'static Derived> {
    DERIVED.iter().find(|d| d.name == name)
}

/// The built-in functions that construct a built-in type or variant. Unlike the other
/// built-in functions, a user function cannot shadow them.
pub fn is_constructor(name: &str) -> bool {
    matches!(
        name,
        "Ok" | "Err" | "Some" | "Map" | "Heap" | "Set" | "Bytes.from_list"
    )
}

pub fn function(name: &str) -> Option<&'static BuiltinFn> {
    FUNCTIONS.iter().find(|f| f.name == name)
}

/// Every built-in method, with its number of arguments. All methods are pure.
pub const METHODS: &[(&str, usize)] = &[
    ("to_str", 0),
    // `hashmap.HashMap` only (RFC 0013 stage 2): the same entries in a sorted `Map`.
    ("to_map", 0),
    ("to_float", 0),
    ("to_int", 0),
    ("abs", 0),
    ("len", 0),
    ("is_empty", 0),
    ("upper", 0),
    ("lower", 0),
    ("trim", 0),
    ("contains", 1),
    ("starts_with", 1),
    ("split", 1),
    ("parse_int", 0),
    ("push", 1),
    ("get", 1),
    ("first", 0),
    ("last", 0),
    ("reverse", 0),
    ("sum", 0),
    ("join", 1),
    ("is_ok", 0),
    ("is_err", 0),
    ("is_some", 0),
    ("is_none", 0),
    ("unwrap_or", 1),
    ("map_err", 1),
    ("and_then", 1),
    ("ok_or", 1),
    ("ok", 0),
    ("get_or", 2),
    ("or_err", 1),
    ("parse_big", 0),
    ("split_once", 1),
    ("slice_from", 1),
    ("min", 0),
    ("max", 0),
    ("peek", 0),
    // Str
    ("chars", 0),
    ("slice", 2),
    ("ends_with", 1),
    ("replace", 2),
    ("index_of", 1),
    ("repeat", 1),
    ("is_digit", 0),
    ("is_alpha", 0),
    ("is_space", 0),
    ("code", 0),
    ("words", 0),
    ("lines", 0),
    // List and Map
    ("sort", 0),
    ("pop", 0),
    ("remove", 1),
    ("insert", 2),
    ("keys", 0),
    ("values", 0),
    // Taking a function: their effects are the effects of the function passed in.
    ("map", 1),
    ("filter", 1),
    ("fold", 2),
    ("any", 1),
    ("all", 1),
    ("find", 1),
    ("count", 1),
    ("sort_by", 1),
    ("or_else", 1),
    // RFC 0011, Section 9.3 (0.9.10). Str
    ("parse_float", 0),
    ("trim_start", 0),
    ("trim_end", 0),
    ("strip_prefix", 1),
    ("strip_suffix", 1),
    ("pad_start", 2),
    ("pad_end", 2),
    ("bytes", 0),
    // Float and Int
    ("floor", 0),
    ("ceil", 0),
    ("round", 0),
    ("sqrt", 0),
    ("pow", 1),
    ("ln", 0),
    ("exp", 0),
    ("sin", 0),
    ("cos", 0),
    ("fixed", 1),
    ("clamp", 2),
    // List
    ("zip", 1),
    ("enumerate", 0),
    ("take", 1),
    ("drop", 1),
    ("chunks", 1),
    ("windows", 1),
    ("unique", 0),
    ("concat", 0),
    ("flat_map", 1),
    ("filter_map", 1),
    ("group_by", 1),
    ("sum_by", 1),
    // Map
    ("entries", 0),
    // Set (`insert`, `remove`, `contains`, `len` and `is_empty` are above)
    ("union", 1),
    ("intersection", 1),
    ("difference", 1),
    ("to_list", 0),
    // Bytes
    ("utf8", 0),
];

/// Methods that also take another number of arguments on some type: `.insert(x)` on a
/// Set, besides `.insert(key, value)` on a Map and `.insert(index, item)` on a List.
const OTHER_ARITIES: &[(&str, usize)] = &[("insert", 1)];

/// True if the method `name` takes `n` arguments on some type.
pub fn method_takes(name: &str, n: usize) -> bool {
    method_arity(name) == Some(n) || OTHER_ARITIES.contains(&(name, n))
}

/// The numbers of arguments the method `name` takes, for E002: "2" or "1 or 2".
pub fn method_arities(name: &str) -> String {
    let mut ns: Vec<usize> = METHODS
        .iter()
        .chain(OTHER_ARITIES)
        .filter(|(m, _)| *m == name)
        .map(|(_, a)| *a)
        .collect();
    ns.sort();
    ns.dedup();
    ns.iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(" or ")
}

/// Methods that call a function argument, and which argument that is.
pub const FN_METHODS: &[(&str, usize)] = &[
    ("map", 0),
    ("filter", 0),
    ("fold", 1),
    ("any", 0),
    ("all", 0),
    ("find", 0),
    ("count", 0),
    ("sort_by", 0),
    ("map_err", 0),
    ("and_then", 0),
    ("or_else", 0),
    ("flat_map", 0),
    ("filter_map", 0),
    ("group_by", 0),
    ("sum_by", 0),
];

/// Methods that change their receiver, which must then be a `let mut` variable.
pub const MUTATING_METHODS: &[&str] = &["push", "pop", "remove", "insert"];

pub fn method_arity(name: &str) -> Option<usize> {
    METHODS.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
}

/// Built-in type names and how many type arguments each takes.
pub const TYPES: &[(&str, usize)] = &[
    ("Int", 0),
    ("Float", 0),
    ("Bool", 0),
    ("Str", 0),
    ("Unit", 0),
    ("List", 1),
    ("Option", 1),
    ("Result", 2),
    ("Map", 2),
    ("BigInt", 0),
    ("Heap", 1),
    ("Set", 1),
    ("Bytes", 0),
];

/// True for an effect variable such as `e`: a lowercase name in `uses`.
pub fn is_effect_var(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_lowercase())
}
