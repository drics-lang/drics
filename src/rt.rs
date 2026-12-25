//! `drics_rt`: the part of the native run-time that is the interpreter's own Rust code (RFC
//! 0010, Section 5.2, open question 4). `build.rs` compiles this file and `text.rs`, and
//! nothing else, into the static library `libdrics_rt.a`, which `drics build` links into
//! every binary; the C side is `interp/native_rt.h`.
//!
//! Each function takes a Drics `Str` as its bytes and length (always UTF-8, since every Drics
//! string is), and answers with plain data: numbers, byte ranges of the input, or a new
//! buffer of bytes ([`RtBuf`]) that the C side copies into a Drics value and gives back with
//! [`drc_rt_buf_free`]. So this side never allocates a Drics value, and the C side counts
//! every one of them for the leak check.
//!
//! The crate itself compiles this module too, so it is linted and tested with the rest.

use crate::bigint::BigInt;
use crate::text;

/// Bytes made here, handed to the C side, and given back with [`drc_rt_buf_free`].
#[repr(C)]
pub struct RtBuf {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl RtBuf {
    fn of(v: Vec<u8>) -> RtBuf {
        let mut v = std::mem::ManuallyDrop::new(v);
        RtBuf {
            ptr: v.as_mut_ptr(),
            len: v.len(),
            cap: v.capacity(),
        }
    }

    fn text(s: String) -> RtBuf {
        RtBuf::of(s.into_bytes())
    }
}

/// The text of a Drics `Str` from its bytes.
///
/// # Safety
/// `p` must point to `n` bytes of UTF-8 that stay alive while the result is used.
unsafe fn str_of<'a>(p: *const u8, n: usize) -> &'a str {
    if n == 0 {
        return "";
    }
    // SAFETY: the caller passes the bytes of a Drics Str, which are UTF-8.
    unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p, n)) }
}

/// Gives back a buffer that a function of this file made.
///
/// # Safety
/// `b` must come from this file and be given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_buf_free(b: RtBuf) {
    if !b.ptr.is_null() {
        // SAFETY: `b` was made by `RtBuf::of` from a Vec of this length and capacity.
        drop(unsafe { Vec::from_raw_parts(b.ptr, b.len, b.cap) });
    }
}

/// A Float as Drics prints it (`text::float_repr`).
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_float_repr(x: f64) -> RtBuf {
    RtBuf::text(text::float_repr(x))
}

/// A Str, quoted and escaped, as it appears inside other values (`text::str_repr`).
///
/// # Safety
/// As for [`str_of`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_repr(p: *const u8, n: usize) -> RtBuf {
    RtBuf::text(text::str_repr(unsafe { str_of(p, n) }))
}

/// The pieces of a Str (`text::pieces`, `kind` as [`text::Pieces::from_code`]), as pairs
/// of byte offsets: `2 * count` numbers in a buffer of `usize`.
///
/// # Safety
/// As for [`str_of`], for both strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_pieces(
    kind: u32,
    p: *const u8,
    n: usize,
    sep: *const u8,
    sn: usize,
) -> RtBuf {
    let s = unsafe { str_of(p, n) };
    let sep = unsafe { str_of(sep, sn) };
    let ps = text::pieces(text::Pieces::from_code(kind), s, sep);
    let mut out: Vec<usize> = Vec::with_capacity(ps.len() * 2);
    for (a, b) in ps {
        out.push(a);
        out.push(b);
    }
    let mut v = std::mem::ManuallyDrop::new(out);
    RtBuf {
        ptr: v.as_mut_ptr().cast(),
        len: v.len(),
        cap: v.capacity(),
    }
}

/// Gives back a buffer of pieces from [`drc_rt_str_pieces`].
///
/// # Safety
/// `b` must come from [`drc_rt_str_pieces`] and be given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_pieces_free(b: RtBuf) {
    if !b.ptr.is_null() {
        // SAFETY: made from a Vec<usize> of this length and capacity.
        drop(unsafe { Vec::from_raw_parts(b.ptr.cast::<usize>(), b.len, b.cap) });
    }
}

/// A Str made from another by `.upper()` (0), `.lower()` (1) or `.reverse()` (2).
///
/// # Safety
/// As for [`str_of`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_map(kind: u32, p: *const u8, n: usize) -> RtBuf {
    let s = unsafe { str_of(p, n) };
    RtBuf::text(match kind {
        0 => text::upper(s),
        1 => text::lower(s),
        _ => text::reverse(s),
    })
}

/// `.replace(from, to)`.
///
/// # Safety
/// As for [`str_of`], for the three strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_replace(
    p: *const u8,
    n: usize,
    a: *const u8,
    an: usize,
    b: *const u8,
    bn: usize,
) -> RtBuf {
    let (s, a, b) = unsafe { (str_of(p, n), str_of(a, an), str_of(b, bn)) };
    RtBuf::text(text::replace(s, a, b))
}

/// `.trim()`: the byte range of what is left, in `out[0]..out[1]`.
///
/// # Safety
/// As for [`str_of`]; `out` must point to two `usize`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_trim(p: *const u8, n: usize, out: *mut usize) {
    let (a, b) = text::trim(unsafe { str_of(p, n) });
    unsafe {
        *out = a;
        *out.add(1) = b;
    }
}

/// The character `i` of a Str as a byte range in `out`, or false when there is none.
///
/// # Safety
/// As for [`str_of`]; `out` must point to two `usize`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_char_at(
    p: *const u8,
    n: usize,
    i: i64,
    out: *mut usize,
) -> bool {
    match text::char_at(unsafe { str_of(p, n) }, i) {
        Some((a, b)) => {
            unsafe {
                *out = a;
                *out.add(1) = b;
            }
            true
        }
        None => false,
    }
}

/// The byte range of the characters `from..to` (in bounds) in `out`.
///
/// # Safety
/// As for [`str_of`]; `out` must point to two `usize`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_char_range(
    p: *const u8,
    n: usize,
    from: i64,
    to: i64,
    out: *mut usize,
) {
    let (a, b) = text::char_range(unsafe { str_of(p, n) }, from as usize, to as usize);
    unsafe {
        *out = a;
        *out.add(1) = b;
    }
}

/// `.code()`: the code point, or -1 when the Str is not one character.
///
/// # Safety
/// As for [`str_of`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_code(p: *const u8, n: usize) -> i64 {
    text::one_char_code(unsafe { str_of(p, n) }).unwrap_or(-1)
}

/// `.is_digit()` (0), `.is_alpha()` (1) and `.is_space()` (2).
///
/// # Safety
/// As for [`str_of`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_is(kind: u32, p: *const u8, n: usize) -> bool {
    let s = unsafe { str_of(p, n) };
    match kind {
        0 => text::is_digit(s),
        1 => text::is_alpha(s),
        _ => text::is_space(s),
    }
}

/// `.parse_int()`: true and the Int in `out`, or false.
///
/// # Safety
/// As for [`str_of`]; `out` must point to an `i64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_parse_int(p: *const u8, n: usize, out: *mut i64) -> bool {
    match text::parse_int(unsafe { str_of(p, n) }) {
        Some(v) => {
            unsafe { *out = v };
            true
        }
        None => false,
    }
}

/// A random seed for `hashmap.HashMap`'s hash in native code, new for each run, from the
/// same source as the interpreters' (`RandomState`), so a server cannot be flooded with keys
/// that collide.
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_hash_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(0x2d35_8dcc_aa6c_78a5);
    h.finish()
}

/// `.contains(sub)` on a Str: Rust's substring search, as on the VM (0.9.26).
///
/// # Safety
/// As for [`str_of`], for both strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_contains(
    p: *const u8,
    n: usize,
    q: *const u8,
    qn: usize,
) -> bool {
    let (s, sub) = unsafe { (str_of(p, n), str_of(q, qn)) };
    s.contains(sub)
}

/// `.index_of(sub)` on a Str: the index in characters, or -1.
///
/// # Safety
/// As for [`str_of`], for both strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_index_of(
    p: *const u8,
    n: usize,
    q: *const u8,
    qn: usize,
) -> i64 {
    let (s, sub) = unsafe { (str_of(p, n), str_of(q, qn)) };
    text::index_of(s, sub).unwrap_or(-1)
}

/// `from_code(n)`: the character, or an empty buffer with a null pointer when `n` is not a
/// code point.
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_from_code(n: i64) -> RtBuf {
    match text::from_code(n) {
        Some(s) => RtBuf::text(s),
        None => RtBuf {
            ptr: std::ptr::null_mut(),
            len: 0,
            cap: 0,
        },
    }
}

/// The message of a run-time error, written once in `text.rs` for both engines. `kind`
/// names it, and `a`, `b`, `c`, `x` and the string `p`/`n` are its values, by kind:
///
/// 0 list index (a, b), 1 string index (a, b), 2 slice (a, b, c), 3 slice_from (a, b),
/// 4 insert (a, b), 5 `.code()` (the string), 6 not an integer (the string),
/// 7 from_code (a), 8 Float to Int (x), 9 repeat (a, b); and (0.9.10) 10 Int `.pow()` with a
/// negative exponent (a), 11 Int `.pow()` overflow (a, b), 12 `.clamp()` (a, b), 13 `exit`
/// (a), 14 `.fixed()` (a), 15 a pad fill (a: 0 for `pad_start`, 1 for `pad_end`; the
/// string), 16 not a number (the string), 17 a count too small (a the least, b; the
/// string is the method's name).
///
/// # Safety
/// As for [`str_of`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_msg(
    kind: u32,
    a: i64,
    b: i64,
    c: i64,
    x: f64,
    p: *const u8,
    n: usize,
) -> RtBuf {
    let s = unsafe { str_of(p, n) };
    RtBuf::text(match kind {
        0 => text::list_index_out_of_bounds(a, b as usize),
        1 => text::str_index_out_of_bounds(a, b as usize),
        2 => text::slice_out_of_bounds(a, b, c),
        3 => text::slice_from_out_of_bounds(a, b),
        4 => text::insert_out_of_bounds(a, b as usize),
        5 => text::code_needs_one_char(s),
        6 => text::not_an_integer(s),
        7 => text::not_a_code_point(a),
        8 => text::float_does_not_fit(x),
        9 => text::repeat_out_of_range(a, b),
        10 => text::int_pow_negative(a),
        11 => text::int_pow_overflow(a, b),
        12 => text::clamp_order(a, b),
        13 => text::exit_out_of_range(a),
        14 => text::fixed_out_of_range(a),
        15 => text::pad_needs_one_char(if a == 0 { "pad_start" } else { "pad_end" }, s),
        16 => text::not_a_float(s),
        // The message itself: std.json's R701 (RFC 0011, 4.3).
        18 => s.to_string(),
        _ => text::count_too_small(s, a, b),
    })
}

// ---------- 0.9.10: the methods and prelude functions of RFC 0011, 9.1 and 9.3 ----------

/// `n.pow(e)` on Ints into `out`, or false when it overflows (`text::int_pow`).
///
/// # Safety
/// `out` must point to an `i64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_int_pow(n: i64, e: i64, out: *mut i64) -> bool {
    match text::int_pow(n, e) {
        Some(v) => {
            unsafe { *out = v };
            true
        }
        None => false,
    }
}

/// `x.exp()`, `x.ln()`, `x.sin()`, `x.cos()` (`op` 0 to 3) and `x.pow(y)` (4), by the same
/// Rust calls as the interpreter. Not C's `exp(x)` and so on: the C compiler folds a call
/// whose argument it knows with a correctly rounded value, and the C library (which the
/// interpreter uses at run time) is not always correctly rounded, so `cos(123456.0)` once
/// differed in its last bit at -O2 (native fuzz seed 1000050644, December 24, 2026).
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_float_math(op: i64, x: f64, y: f64) -> f64 {
    match op {
        0 => x.exp(),
        1 => x.ln(),
        2 => x.sin(),
        3 => x.cos(),
        _ => x.powf(y),
    }
}

/// `x.fixed(digits)` (`text::fixed`); `digits` is already checked.
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_float_fixed(x: f64, digits: i64) -> RtBuf {
    RtBuf::text(text::fixed(x, digits as usize))
}

/// `.trim_start()` (`start`) or `.trim_end()` as a byte range in `out` (`text::trim_side`).
///
/// # Safety
/// As for [`str_of`]; `out` must point to two `usize`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_trim_side(
    p: *const u8,
    n: usize,
    start: bool,
    out: *mut usize,
) {
    let (a, b) = text::trim_side(unsafe { str_of(p, n) }, start);
    unsafe {
        *out = a;
        *out.add(1) = b;
    }
}

/// `.pad_start(len, ch)` (`start`) or `.pad_end(len, ch)` (`text::pad`); `ch` is already
/// checked to be one character.
///
/// # Safety
/// As for [`str_of`], for both strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_pad(
    p: *const u8,
    n: usize,
    len: i64,
    cp: *const u8,
    cn: usize,
    start: bool,
) -> RtBuf {
    let (s, ch) = unsafe { (str_of(p, n), str_of(cp, cn)) };
    RtBuf::text(text::pad(s, len, ch, start))
}

/// `.parse_float()` into `out`, or false when the text spells no number (`text::parse_float`).
///
/// # Safety
/// As for [`str_of`]; `out` must point to an `f64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_str_parse_float(p: *const u8, n: usize, out: *mut f64) -> bool {
    match text::parse_float(unsafe { str_of(p, n) }) {
        Some(x) => {
            unsafe { *out = x };
            true
        }
        None => false,
    }
}

/// `args()`: the arguments of the program after its own name, each with U+FFFD for what is
/// not UTF-8, as `arg`, NUL, `arg`, NUL, and so on (none can hold a NUL). Rust's own
/// `std::env::args_os` finds them, so the C `main` needs no parameters.
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_args() -> RtBuf {
    let mut out = String::new();
    for a in std::env::args_os().skip(1) {
        out.push_str(&a.to_string_lossy());
        out.push('\0');
    }
    RtBuf::text(out)
}

/// `read_line()`: one line of standard input without its line end (`\n`, or `\r\n`),
/// with `*got` false at the end of the input, as the interpreter reads it.
///
/// # Safety
/// `got` must point to a `bool`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_read_line(got: *mut bool) -> RtBuf {
    use std::io::BufRead as _;
    let mut buf = vec![];
    match std::io::stdin().lock().read_until(b'\n', &mut buf) {
        Ok(0) | Err(_) => {
            unsafe { *got = false };
            RtBuf::of(vec![])
        }
        Ok(_) => {
            if buf.ends_with(b"\n") {
                buf.pop();
                if buf.ends_with(b"\r") {
                    buf.pop();
                }
            }
            unsafe { *got = true };
            RtBuf::text(String::from_utf8_lossy(&buf).into_owned())
        }
    }
}

/// `read_stdin()`: all of standard input, with `*ok` false and the error's text when it
/// cannot be read or is not UTF-8.
///
/// # Safety
/// `ok` must point to a `bool`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_read_stdin(ok: *mut bool) -> RtBuf {
    use std::io::Read as _;
    let mut buf = vec![];
    let (good, text) = match std::io::stdin().lock().read_to_end(&mut buf) {
        Ok(_) => match String::from_utf8(buf) {
            Ok(t) => (true, t),
            Err(e) => (false, text::stdin_not_utf8(e.utf8_error().valid_up_to())),
        },
        Err(e) => (false, format!("standard input: {e}")),
    };
    unsafe { *ok = good };
    RtBuf::text(text)
}

/// `cwd()`: the current directory, or "" when it cannot be found.
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_cwd() -> RtBuf {
    RtBuf::text(
        std::env::current_dir()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
}

/// `env_vars()`: every variable whose name and value are valid Unicode, as `name`, NUL,
/// `value`, NUL, and so on (neither can hold a NUL).
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_env_vars() -> RtBuf {
    let mut out = String::new();
    for (k, v) in std::env::vars_os() {
        if let (Some(k), Some(v)) = (k.to_str(), v.to_str()) {
            out.push_str(k);
            out.push('\0');
            out.push_str(v);
            out.push('\0');
        }
    }
    RtBuf::text(out)
}

/// `.to_int()` on a Float: whether it fits (`text::float_fits_int`).
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_float_fits_int(x: f64) -> bool {
    text::float_fits_int(x)
}

// ---------- BigInt (0.9.7): the interpreter's own `bigint.rs` ----------

/// A `BigInt` made here, as an owned pointer that the C side keeps in its counted `G` and
/// gives back with [`drc_rt_big_free`].
type Big = *mut BigInt;

fn big(n: BigInt) -> Big {
    Box::into_raw(Box::new(n))
}

/// # Safety
/// `p` must come from this file and not be given back yet.
unsafe fn big_ref<'a>(p: Big) -> &'a BigInt {
    // SAFETY: the caller passes a live pointer made by `big`.
    unsafe { &*p }
}

/// Gives back a `BigInt` that a function of this file made.
///
/// # Safety
/// `p` must come from this file and be given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_big_free(p: Big) {
    if !p.is_null() {
        // SAFETY: `p` was made by `Box::into_raw` in `big`.
        drop(unsafe { Box::from_raw(p) });
    }
}

/// `big(n)`.
#[unsafe(no_mangle)]
pub extern "C" fn drc_rt_big_of(n: i64) -> Big {
    big(BigInt::from_i64(n))
}

/// `a + b` (0), `a - b` (1), `a * b` (2), `a / b` (3) or `a % b` (4); null when dividing
/// by zero.
///
/// # Safety
/// `a` and `b` must be live `BigInt`s of this file.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_big_op(op: u32, a: Big, b: Big) -> Big {
    let (a, b) = unsafe { (big_ref(a), big_ref(b)) };
    match op {
        0 => big(a.add(b)),
        1 => big(a.sub(b)),
        2 => big(a.mul(b)),
        _ => match a.div_rem(b) {
            Some((q, r)) => big(if op == 3 { q } else { r }),
            None => std::ptr::null_mut(),
        },
    }
}

/// `-a`.
///
/// # Safety
/// `a` must be a live `BigInt` of this file.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_big_neg(a: Big) -> Big {
    big(unsafe { big_ref(a) }.neg())
}

/// -1, 0 or 1, as `a` is less than, equal to or greater than `b`.
///
/// # Safety
/// `a` and `b` must be live `BigInt`s of this file.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_big_cmp(a: Big, b: Big) -> i32 {
    match unsafe { big_ref(a) }.cmp(unsafe { big_ref(b) }) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// `a.to_int()`: whether it fits, and then its value in `out`.
///
/// # Safety
/// `a` must be a live `BigInt` of this file, and `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_big_to_int(a: Big, out: *mut i64) -> bool {
    match unsafe { big_ref(a) }.to_i64() {
        Some(n) => {
            unsafe { *out = n };
            true
        }
        None => false,
    }
}

/// The digits of `a`.
///
/// # Safety
/// `a` must be a live `BigInt` of this file.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_big_str(a: Big) -> RtBuf {
    RtBuf::text(unsafe { big_ref(a) }.to_string())
}

/// `s.parse_big()`: null when `s` is not an integer.
///
/// # Safety
/// As for [`str_of`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drc_rt_big_parse(p: *const u8, n: usize) -> Big {
    match BigInt::parse(unsafe { str_of(p, n) }) {
        Some(b) => big(b),
        None => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(b: RtBuf) -> String {
        let s = unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(b.ptr, b.len)) }
            .into_owned();
        unsafe { drc_rt_buf_free(b) };
        s
    }

    #[test]
    fn the_run_time_answers_as_the_interpreter() {
        assert_eq!(take(drc_rt_float_repr(2.5)), "2.5");
        assert_eq!(take(drc_rt_float_repr(-0.0)), "-0.0");
        let s = "a\"é\n";
        assert_eq!(
            take(unsafe { drc_rt_str_repr(s.as_ptr(), s.len()) }),
            "\"a\\\"é\\n\""
        );
        let t = "x,y";
        let b = unsafe { drc_rt_str_pieces(0, t.as_ptr(), t.len(), ",".as_ptr(), 1) };
        let v = unsafe { std::slice::from_raw_parts(b.ptr.cast::<usize>(), b.len) }.to_vec();
        unsafe { drc_rt_pieces_free(b) };
        assert_eq!(v, [0, 1, 2, 3]);
        assert_eq!(unsafe { drc_rt_str_code("é".as_ptr(), 2) }, 233);
        assert_eq!(unsafe { drc_rt_str_code("ab".as_ptr(), 2) }, -1);
        assert_eq!(
            take(unsafe { drc_rt_msg(0, 5, 2, 0, 0.0, std::ptr::null(), 0) }),
            "index 5 is out of bounds for a list of length 2"
        );
        assert!(drc_rt_from_code(-1).ptr.is_null());
        let mut n = 0;
        assert!(unsafe { drc_rt_str_parse_int(" 42 ".as_ptr(), 4, &mut n) } && n == 42);
        let (a, b) = (drc_rt_big_of(i64::MAX), drc_rt_big_of(2));
        let m = unsafe { drc_rt_big_op(2, a, b) };
        assert_eq!(take(unsafe { drc_rt_big_str(m) }), "18446744073709551614");
        assert!(!unsafe { drc_rt_big_to_int(m, &mut n) });
        assert_eq!(unsafe { drc_rt_big_cmp(a, m) }, -1);
        let z = drc_rt_big_of(0);
        assert!(unsafe { drc_rt_big_op(3, a, z) }.is_null());
        for p in [a, b, m, z] {
            unsafe { drc_rt_big_free(p) };
        }
    }
}
