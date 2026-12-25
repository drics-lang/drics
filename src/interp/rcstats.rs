//! `drics run --profile`'s allocation and reference-count statistics (0.9.25, PRODUCTION.md
//! Section 8, "Profiling: ... reference-count statistics"; docs/gates/G3.md row 12h).
//!
//! An object is the shared part of a value: the text of a `Str`, the items of a `List`, `Map`,
//! `Set` or `Heap`, the fields of a record, the values of an enum variant (and of `Some`, `Ok`
//! and `Err`), a closure's captured values, the items of a tuple, a `BigInt`, `Bytes`, and an
//! opaque handle. `Int`, `Float`, `Bool`, `Unit`, `None`, an empty `Str` and an empty tuple
//! hold none. The counters, by kind of object:
//!
//! - **allocs**: objects made. The VM shares most objects (a copy of the value is a retain),
//!   but it copies a `Str` of at most 64 bytes, a tuple, and the payload of `Some`, `Ok` and
//!   `Err`: each copy of those is an allocation. The one-character ASCII strings that
//!   `chars()` and `s[i]` give are shared and never freed (0.9.26): one is counted as made when
//!   the program first holds it and freed when the program drops its last copy.
//! - **retains**: copies of a value that share its object (its count goes up by one).
//! - **releases**: references dropped (its count goes down by one), the last one included.
//! - **frees**: objects whose last reference was dropped.
//! - **cow**: copy-on-write copies: a change to a shared `List`, `Map`, `Set`, `Heap`, record
//!   or `Str` that copied it first, because another value still held it.
//!
//! and **peak live**: the most objects alive at once. An object is counted when it is first
//! seen: when the VM writes it to a register, or when it is copied or dropped.
//!
//! The counters are kept at the two places every reference of the interpreter goes through,
//! `Value::clone` and `Value::drop`, plus `cow` where a shared object is copied before a change.
//! Off, each costs one test of a flag. On, a table of the live objects is kept, by address,
//! and the run is slower; only `drics run --profile` turns it on.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use super::{FuncKind, Value};

/// The kinds of objects, in the order the summary lists them.
pub const KINDS: [&str; 7] = ["Str", "List", "Map", "record", "enum", "closure", "other"];

const STR: usize = 0;
const LIST: usize = 1;
const MAP: usize = 2;
const RECORD: usize = 3;
const ENUM: usize = 4;
const CLOSURE: usize = 5;
const OTHER: usize = 6;

/// The counters of one kind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub allocs: u64,
    pub retains: u64,
    pub releases: u64,
    pub frees: u64,
    pub cow: u64,
}

/// The statistics of a run.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stats {
    pub kinds: [Counts; 7],
    pub live: u64,
    pub peak: u64,
}

#[derive(Default)]
struct State {
    stats: Stats,
    /// The live objects that have been seen, by address.
    seen: HashSet<usize>,
}

static ON: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// True while the statistics are kept.
#[inline(always)]
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts keeping the statistics, from zero.
pub fn start() {
    *state() = Some(State::default());
    ON.store(true, Ordering::Relaxed);
}

/// Stops keeping them, and gives what was counted.
pub fn stop() -> Stats {
    ON.store(false, Ordering::Relaxed);
    state().take().map(|s| s.stats).unwrap_or_default()
}

/// What object `v` holds: its kind, its address, and its count of references when it is
/// shared (None for an object every copy of the value copies).
fn object(v: &Value) -> Option<(usize, usize, Option<usize>)> {
    fn arc<T: ?Sized>(a: &Arc<T>) -> (usize, Option<usize>) {
        (
            Arc::as_ptr(a).cast::<u8>() as usize,
            Some(Arc::strong_count(a)),
        )
    }
    let (k, (p, n)) = match v {
        Value::Unit | Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::None => {
            return None;
        }
        Value::Str(t) => (STR, t.object()?),
        Value::List(a) => (LIST, arc(a)),
        Value::Map(a) => (MAP, arc(a)),
        Value::HMap(a) => (MAP, arc(a)),
        Value::Struct(_, a) => (RECORD, arc(a)),
        Value::Variant(_, a) => (ENUM, arc(a)),
        Value::Func(f) => {
            let k = match &*f.0 {
                FuncKind::Closure { .. } => CLOSURE,
                FuncKind::Named(_) => OTHER,
            };
            (k, arc(&f.0))
        }
        Value::Tuple(items) if items.capacity() == 0 => return None,
        Value::Tuple(items) => (OTHER, (items.as_ptr() as usize, None)),
        Value::Ok(b) | Value::Err(b) | Value::Some(b) => {
            (ENUM, (std::ptr::from_ref::<Value>(b) as usize, None))
        }
        Value::Big(a) => (OTHER, arc(a)),
        Value::Heap(a) => (OTHER, arc(a)),
        Value::Set(a) => (OTHER, arc(a)),
        Value::Bytes(a) => (OTHER, arc(a)),
        Value::Regex(a) => (OTHER, arc(a)),
        Value::Rng(a) => (OTHER, arc(a)),
        Value::Handle(a) => (OTHER, arc(a)),
    };
    Some((k, p, n))
}

/// The values `v`'s object holds.
fn children(v: &Value, f: &mut dyn FnMut(&Value)) {
    match v {
        Value::List(a) => a.iter().for_each(f),
        Value::Map(m) => {
            for (k, x) in m.0.iter() {
                f(&k.0);
                f(x);
            }
        }
        Value::HMap(m) => {
            for (k, x) in m.iter() {
                f(k);
                f(x);
            }
        }
        Value::Struct(_, a) | Value::Variant(_, a) => a.iter().for_each(f),
        Value::Tuple(items) => items.iter().for_each(f),
        Value::Ok(b) | Value::Err(b) | Value::Some(b) => f(b),
        Value::Func(fv) => {
            if let FuncKind::Closure { captured, .. } = &*fv.0 {
                captured.iter().for_each(|(_, x)| f(x));
            }
        }
        Value::Heap(h) => h.0.iter().for_each(f),
        Value::Set(s) => s.0.iter().for_each(|k| f(&k.0)),
        _ => {}
    }
}

impl State {
    /// Counts `v`'s object, and the objects inside it, the first time they are seen.
    fn see(&mut self, v: &Value) {
        let Some((k, p, _)) = object(v) else {
            return;
        };
        if !self.seen.insert(p) {
            return;
        }
        self.stats.kinds[k].allocs += 1;
        self.stats.live += 1;
        self.stats.peak = self.stats.peak.max(self.stats.live);
        children(v, &mut |c| self.see(c));
    }
}

/// The VM wrote `v` to a register: its object is alive from now, if it was not seen yet.
#[cold]
pub fn written(v: &Value) {
    let mut g = state();
    if let Some(s) = g.as_mut() {
        s.see(v);
    }
}

/// `copy` was made from `v` by `Value::clone`.
#[cold]
pub fn cloned(v: &Value, copy: &Value) {
    let mut g = state();
    let Some(s) = g.as_mut() else {
        return;
    };
    s.see(v);
    match object(v) {
        Some((k, _, Some(_))) => s.stats.kinds[k].retains += 1,
        // An object every copy copies: the copy is an object of its own.
        Some((_, _, None)) => s.see(copy),
        None => {}
    }
}

/// `v` is being dropped.
#[cold]
pub fn dropped(v: &Value) {
    let mut g = state();
    let Some(s) = g.as_mut() else {
        return;
    };
    let Some((k, p, n)) = object(v) else {
        return;
    };
    s.see(v);
    let c = &mut s.stats.kinds[k];
    c.releases += 1;
    if n.is_none_or(|n| n == 1) {
        c.frees += 1;
        s.stats.live = s.stats.live.saturating_sub(1);
        s.seen.remove(&p);
    }
}

/// `Arc::make_mut` on the object of a value of kind `kind` (an index of `KINDS`), counting a
/// copy-on-write copy when it was shared: the copy is a new object, and the original lost a
/// reference.
pub fn make_mut<T: Clone>(a: &mut Arc<T>, kind: usize) -> &mut T {
    if on() && Arc::strong_count(a) > 1 {
        shared_copy(kind);
        let r = Arc::make_mut(a);
        copied(kind, std::ptr::from_ref::<T>(r).cast::<u8>() as usize);
        return r;
    }
    Arc::make_mut(a)
}

/// `make_mut` for the fields of a record.
pub fn make_mut_slice<T: Clone>(a: &mut Arc<[T]>, kind: usize) -> &mut [T] {
    if on() && Arc::strong_count(a) > 1 {
        shared_copy(kind);
        let r = Arc::make_mut(a);
        copied(kind, r.as_ptr().cast::<u8>() as usize);
        return r;
    }
    Arc::make_mut(a)
}

/// The kinds, for `make_mut`'s callers.
pub const K_STR: usize = STR;
pub const K_LIST: usize = LIST;
pub const K_MAP: usize = MAP;
pub const K_RECORD: usize = RECORD;
pub const K_OTHER: usize = OTHER;

/// A shared object of `kind` is about to be copied: one of its references goes.
#[cold]
pub fn shared_copy(kind: usize) {
    let mut g = state();
    if let Some(s) = g.as_mut() {
        let c = &mut s.stats.kinds[kind];
        c.cow += 1;
        c.releases += 1;
    }
}

/// The copy of `shared_copy` is the new object at `addr`.
#[cold]
pub fn copied(kind: usize, addr: usize) {
    let mut g = state();
    if let Some(s) = g.as_mut()
        && s.seen.insert(addr)
    {
        s.stats.kinds[kind].allocs += 1;
        s.stats.live += 1;
        s.stats.peak = s.stats.peak.max(s.stats.live);
    }
}

/// The object of a value moved from `from` to `to` without being copied (a `Str` that grew
/// in place, which may move its bytes).
#[cold]
pub fn moved(from: usize, to: usize) {
    if from == to {
        return;
    }
    let mut g = state();
    if let Some(s) = g.as_mut()
        && s.seen.remove(&from)
    {
        s.seen.insert(to);
    }
}

impl Stats {
    /// The totals over every kind.
    pub fn total(&self) -> Counts {
        let mut t = Counts::default();
        for c in &self.kinds {
            t.allocs += c.allocs;
            t.retains += c.retains;
            t.releases += c.releases;
            t.frees += c.frees;
            t.cow += c.cow;
        }
        t
    }

    /// The text summary, for stderr.
    pub fn summary(&self, engine: &str) -> String {
        let mut s = format!(
            "memory: objects and reference counts on the {engine} (allocs, retains = +1, \
             releases = -1, frees = last release, cow = copied before a change)\n"
        );
        let _ = writeln!(
            s,
            "{:>8} {:>10} {:>10} {:>10} {:>10} {:>8}",
            "kind", "allocs", "retains", "releases", "frees", "cow"
        );
        let row = |s: &mut String, name: &str, c: &Counts| {
            let _ = writeln!(
                s,
                "{name:>8} {:>10} {:>10} {:>10} {:>10} {:>8}",
                c.allocs, c.retains, c.releases, c.frees, c.cow
            );
        };
        for (name, c) in KINDS.iter().zip(&self.kinds) {
            if *c != Counts::default() {
                row(&mut s, name, c);
            }
        }
        row(&mut s, "total", &self.total());
        let _ = writeln!(
            s,
            "memory: peak {} live object(s); {} still live at the end",
            self.peak, self.live
        );
        s
    }

    /// The JSON form, for `--json`: `{"memory": {"kinds": {...}, "total": {...}, ...}}`.
    pub fn json(&self, engine: &str) -> String {
        let one = |c: &Counts| {
            format!(
                "{{\"allocs\":{},\"retains\":{},\"releases\":{},\"frees\":{},\"cow\":{}}}",
                c.allocs, c.retains, c.releases, c.frees, c.cow
            )
        };
        let kinds: Vec<String> = KINDS
            .iter()
            .zip(&self.kinds)
            .map(|(n, c)| format!("\"{n}\":{}", one(c)))
            .collect();
        format!(
            "{{\"memory\":{{\"engine\":\"{engine}\",\"kinds\":{{{}}},\"total\":{},\"peak_live\":{},\"live_at_end\":{}}}}}",
            kinds.join(","),
            one(&self.total()),
            self.peak,
            self.live
        )
    }
}
