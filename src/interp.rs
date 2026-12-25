//! A tree-walking interpreter. It checks contracts, types at function boundaries,
//! effects, integer overflow, division by zero and bounds while it runs.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use crate::ast::*;
use crate::builtins::is_effect_var;
use crate::diag::Diag;

mod lower;
mod native;
mod native_c;
mod native_ty;
pub mod rcstats;
mod text_value;
mod vm;

pub use native::{SUBSET as NATIVE_SUBSET, emit_c, emit_c_with};

pub use text_value::Text;
pub use vm::Engine;

const MAX_DEPTH: usize = 10_000;
/// How many steps (calls of the program's functions and loop iterations) the contracts
/// checked for one call may take in all before they are stopped (decision 4A, F-06).
const CONTRACT_STEPS: u64 = 1_000_000;
const MAX_RANGE: i64 = 10_000_000;
/// Reserved address space, not memory used up front. A debug build needs about 100 KB
/// a call; 1 GiB stopped being enough for MAX_DEPTH calls when `Expr` gained its `end`.
const STACK_BYTES: usize = 1 << 31;
const BUILTIN_TYPES: &[&str] = &[
    "Int", "Float", "Bool", "Str", "Unit", "List", "Map", "Option", "Result", "Tuple", "Fn",
    "BigInt", "Heap", "Set", "Bytes",
];

/// A fast, non-cryptographic hash (the FxHash function of rustc) for the interpreter's
/// own tables of names, which are not exposed to untrusted keys from the network.
#[derive(Default, Clone, Copy)]
struct FxHasher(u64);

impl Hasher for FxHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.write_u64(u64::from_le_bytes(c.try_into().unwrap_or([0; 8])));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut b = [0u8; 8];
            b[..rest.len()].copy_from_slice(rest);
            self.write_u64(u64::from_le_bytes(b));
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;

/// The effects a running call may use, shared rather than copied at each call.
type Effects = Arc<[String]>;

/// The effects each active call may use, the running call's last. A call that may use the
/// very set its caller may (the same `Arc`, as in a recursive call) adds to a count instead
/// of another entry, so that calls of a function with fixed effects copy nothing.
#[derive(Default)]
struct FxStack(Vec<(Effects, u32)>);

impl FxStack {
    fn of(sets: Vec<Effects>) -> Self {
        FxStack(sets.into_iter().map(|e| (e, 1)).collect())
    }

    fn last(&self) -> Option<&Effects> {
        self.0.last().map(|(e, _)| e)
    }

    fn push(&mut self, e: &Effects) {
        match self.0.last_mut() {
            Some((top, n)) if Arc::ptr_eq(top, e) => *n += 1,
            _ => self.0.push((e.clone(), 1)),
        }
    }

    fn pop(&mut self) {
        if let Some((_, n)) = self.0.last_mut() {
            if *n > 1 {
                *n -= 1;
            } else {
                self.0.pop();
            }
        }
    }

    fn clear(&mut self) {
        self.0.clear();
    }
}

/// Cloning and dropping a value are counted when `drics run --profile` keeps its memory
/// statistics (`rcstats.rs`, 0.9.25): `Clone` and `Drop` are written out for that.
#[derive(Debug, PartialEq)]
pub enum Value {
    Unit,
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(Text),
    /// Shared until changed: reading a list never copies it (copy-on-write).
    List(Arc<Vec<Value>>),
    /// Entries sorted by key, so that equal maps compare equal and print the same.
    Map(Arc<MapItems>),
    /// A `hashmap.HashMap`: entries in insertion order, found by hashing (RFC 0013 stage 2).
    HMap(Arc<HashItems>),
    /// A record: its type's name and field names, shared by every value of the type,
    /// and the field values in the order the fields are declared.
    Struct(Arc<RecordShape>, Arc<[Value]>),
    /// `(a, b)`: two or more values.
    Tuple(Vec<Value>),
    /// An enum variant: its enum's and its own name, shared, and its values.
    Variant(Arc<VariantTag>, Arc<[Value]>),
    Func(Func),
    /// An arbitrary-precision integer, shared until changed, which keeps `Value` small.
    Big(Arc<crate::bigint::BigInt>),
    /// A min-heap of `Ord` values (`Heap()`), shared until changed like a list.
    Heap(Arc<HeapItems>),
    /// A set of map-key values (`Set()`), in key order, shared until changed (RFC 0011).
    Set(Arc<SetItems>),
    /// An immutable byte string (RFC 0011).
    Bytes(Arc<[u8]>),
    /// A compiled `regex.Regex` (RFC 0011, 5; 0.9.13), an opaque value of `std.regex`.
    Regex(Arc<crate::stdregex::Handle>),
    /// A `random.Rng` (RFC 0011, 9.5; 0.9.14), an opaque value of `std.random`: a ChaCha20
    /// stream at some point, which each draw gives back moved on.
    Rng(Arc<crate::stdrandom::Stream>),
    /// A `tcp.Conn`, `tcp.Listener` or `http.Server` (RFC 0011, 7.3 and 7.4; 0.9.21): an
    /// opaque name for a resource of the run, closed when the last copy is dropped.
    Handle(Arc<crate::stdtcp::Handle>),
    Ok(Box<Value>),
    Err(Box<Value>),
    Some(Box<Value>),
    None,
}

impl Clone for Value {
    #[inline]
    fn clone(&self) -> Value {
        let c = match self {
            Value::Unit => Value::Unit,
            Value::Int(n) => Value::Int(*n),
            Value::Float(x) => Value::Float(*x),
            Value::Bool(b) => Value::Bool(*b),
            Value::Str(t) => Value::Str(t.clone()),
            Value::List(a) => Value::List(a.clone()),
            Value::Map(a) => Value::Map(a.clone()),
            Value::HMap(a) => Value::HMap(a.clone()),
            Value::Struct(s, a) => Value::Struct(s.clone(), a.clone()),
            Value::Tuple(items) => Value::Tuple(items.clone()),
            Value::Variant(t, a) => Value::Variant(t.clone(), a.clone()),
            Value::Func(f) => Value::Func(f.clone()),
            Value::Big(a) => Value::Big(a.clone()),
            Value::Heap(a) => Value::Heap(a.clone()),
            Value::Set(a) => Value::Set(a.clone()),
            Value::Bytes(a) => Value::Bytes(a.clone()),
            Value::Regex(a) => Value::Regex(a.clone()),
            Value::Rng(a) => Value::Rng(a.clone()),
            Value::Handle(a) => Value::Handle(a.clone()),
            Value::Ok(b) => Value::Ok(b.clone()),
            Value::Err(b) => Value::Err(b.clone()),
            Value::Some(b) => Value::Some(b.clone()),
            Value::None => Value::None,
        };
        if rcstats::on() {
            rcstats::cloned(self, &c);
        }
        c
    }
}

impl Drop for Value {
    #[inline]
    fn drop(&mut self) {
        if rcstats::on() {
            rcstats::dropped(self);
        }
    }
}

/// Unit, the value a register holds when it holds nothing (the VM moves values out of
/// registers with `std::mem::take`).
impl Default for Value {
    fn default() -> Self {
        Value::Unit
    }
}

/// The type name and the field names of a record value.
#[derive(Debug)]
pub struct RecordShape {
    pub name: String,
    pub fields: Vec<String>,
}

impl PartialEq for RecordShape {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other) || (self.name == other.name && self.fields == other.fields)
    }
}

impl RecordShape {
    /// Where the field `name` is, if the record has it.
    pub fn index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f == name)
    }
}

/// The enum name and the variant name of a variant value.
#[derive(Debug)]
pub struct VariantTag {
    pub enum_name: String,
    pub name: String,
}

impl PartialEq for VariantTag {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other) || (self.enum_name == other.enum_name && self.name == other.name)
    }
}

/// A map key: an Int, a Str, a Bool or a BigInt, ordered by [`compare`]. The keys of
/// one map all have one type (`map_key_check`), so the order is total.
#[derive(Clone, PartialEq)]
pub struct MapKey(pub Value);

impl Eq for MapKey {}

impl PartialOrd for MapKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for MapKey {
    fn cmp(&self, other: &Self) -> Ordering {
        compare(&self.0, &other.0).unwrap_or(Ordering::Equal)
    }
}

/// The entries of a map, sorted by key, in a B-tree, so that adding, finding and
/// removing a key take logarithmic time (they took linear time in a sorted array
/// before 0.9.2). Equal maps compare equal and print the same.
#[derive(Clone, Default, PartialEq)]
pub struct MapItems(std::collections::BTreeMap<MapKey, Value>);

impl std::fmt::Debug for MapItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl MapItems {
    /// A map of `entries`; of equal keys, the last one is kept.
    pub fn from_entries(entries: Vec<(Value, Value)>) -> Self {
        MapItems(entries.into_iter().map(|(k, v)| (MapKey(k), v)).collect())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The entries in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&Value, &Value)> {
        self.0.iter().map(|(k, v)| (&k.0, v))
    }

    /// The entries in key order, copied.
    pub fn to_vec(&self) -> Vec<(Value, Value)> {
        self.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    pub fn first_key(&self) -> Option<&Value> {
        self.0.first_key_value().map(|(k, _)| &k.0)
    }

    pub fn get(&self, key: &Value) -> Option<&Value> {
        self.0.get(&MapKey(key.clone()))
    }

    pub fn insert(&mut self, key: Value, value: Value) {
        self.0.insert(MapKey(key), value);
    }

    pub fn remove(&mut self, key: &Value) -> Option<Value> {
        self.0.remove(&MapKey(key.clone()))
    }
}

/// Hashes a map key consistently with its equality: the keys of one map have one type.
impl std::hash::Hash for MapKey {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        match &self.0 {
            Value::Int(n) => n.hash(h),
            Value::Str(t) => t.hash(h),
            Value::Bool(b) => b.hash(h),
            Value::Big(n) => n.to_string().hash(h),
            other => std::mem::discriminant(other).hash(h),
        }
    }
}

/// The entries of a `hashmap.HashMap` (RFC 0013 stage 2): a dense array of entries in the order
/// their keys were first inserted, and a hash table from each key to its place there (the
/// layout of CPython's compact dict). Removing a key leaves a hole, which a later removal
/// closes up when holes outnumber the entries. The hash seed is the standard library's, random
/// for each process; it is never visible, since every walk follows the dense array. Two maps
/// are equal when they hold the same entries, in any order.
#[derive(Clone, Default)]
pub struct HashItems {
    entries: Vec<Option<(Value, Value)>>,
    index: std::collections::HashMap<MapKey, usize>,
    /// A key of the map while it has one, for the check that all keys have one type
    /// (`key_check`), in constant time.
    sample: Option<Value>,
}

impl std::fmt::Debug for HashItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl PartialEq for HashItems {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .iter()
                .all(|(k, v)| other.get(k).is_some_and(|w| w == v))
    }
}

impl HashItems {
    /// A map of `entries`, in their order; of equal keys, the first place and the last value
    /// are kept.
    pub fn from_entries(entries: Vec<(Value, Value)>) -> Self {
        let mut m = HashItems::default();
        for (k, v) in entries {
            m.insert(k, v);
        }
        m
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// The entries in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&Value, &Value)> {
        self.entries.iter().flatten().map(|(k, v)| (k, v))
    }

    /// A key of the map, if it has one: all its keys have the type of this one.
    pub fn first_key(&self) -> Option<&Value> {
        self.sample.as_ref()
    }

    pub fn get(&self, key: &Value) -> Option<&Value> {
        let i = *self.index.get(&MapKey(key.clone()))?;
        self.entries[i].as_ref().map(|(_, v)| v)
    }

    /// The value of `key`, to change; with `create`, a new key gets `Unit` at the end.
    pub fn slot(&mut self, key: Value, create: bool) -> Option<&mut Value> {
        let i = match self.index.get(&MapKey(key.clone())) {
            Some(&i) => i,
            None if create => {
                let i = self.entries.len();
                self.index.insert(MapKey(key.clone()), i);
                if self.sample.is_none() {
                    self.sample = Some(key.clone());
                }
                self.entries.push(Some((key, Value::Unit)));
                i
            }
            None => return None,
        };
        self.entries[i].as_mut().map(|(_, v)| v)
    }

    /// Sets `key` to `value`: a new key goes at the end, a key already there keeps its place.
    pub fn insert(&mut self, key: Value, value: Value) {
        if let Some(slot) = self.slot(key, true) {
            *slot = value;
        }
    }

    pub fn remove(&mut self, key: &Value) -> Option<Value> {
        let i = self.index.remove(&MapKey(key.clone()))?;
        let (_, v) = self.entries[i].take()?;
        let live = self.index.len();
        if live == 0 {
            self.entries.clear();
            self.sample = None;
        } else if self.entries.len() > 2 * live + 8 {
            self.entries.retain(Option::is_some);
            for (j, e) in self.entries.iter().enumerate() {
                if let Some((k, _)) = e {
                    self.index.insert(MapKey(k.clone()), j);
                }
            }
        }
        Some(v)
    }
}

/// The items of a set, in key order (the order of [`compare`]), in a B-tree.
#[derive(Clone, Default, PartialEq)]
pub struct SetItems(pub std::collections::BTreeSet<MapKey>);

impl std::fmt::Debug for SetItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl SetItems {
    pub fn iter(&self) -> impl Iterator<Item = &Value> {
        self.0.iter().map(|k| &k.0)
    }

    /// The items in order, copied.
    pub fn to_vec(&self) -> Vec<Value> {
        self.iter().cloned().collect()
    }

    pub fn first(&self) -> Option<&Value> {
        self.0.first().map(|k| &k.0)
    }

    /// Adds `x`; whether it was not there.
    pub fn add(&mut self, x: Value) -> bool {
        self.0.insert(MapKey(x))
    }
}

impl FromIterator<Value> for SetItems {
    fn from_iter<I: IntoIterator<Item = Value>>(it: I) -> Self {
        SetItems(it.into_iter().map(MapKey).collect())
    }
}

/// The items of a heap, kept as a binary min-heap under [`compare`]. Two heaps are
/// equal when they hold the same items, whatever order the array keeps them in.
#[derive(Debug, Clone, Default)]
pub struct HeapItems(pub Vec<Value>);

impl HeapItems {
    /// The items, smallest first.
    pub fn sorted(&self) -> Vec<Value> {
        let mut v = self.0.clone();
        v.sort_by(|a, b| compare(a, b).unwrap_or(Ordering::Equal));
        v
    }

    fn less(&self, i: usize, j: usize) -> bool {
        compare(&self.0[i], &self.0[j]) == Some(Ordering::Less)
    }

    pub fn push(&mut self, v: Value) {
        self.0.push(v);
        let mut i = self.0.len() - 1;
        while i > 0 {
            let p = (i - 1) / 2;
            if !self.less(i, p) {
                break;
            }
            self.0.swap(i, p);
            i = p;
        }
    }

    pub fn pop(&mut self) -> Option<Value> {
        if self.0.is_empty() {
            return None;
        }
        let top = self.0.swap_remove(0);
        let n = self.0.len();
        let mut i = 0;
        loop {
            let (l, r) = (2 * i + 1, 2 * i + 2);
            let mut m = i;
            if l < n && self.less(l, m) {
                m = l;
            }
            if r < n && self.less(r, m) {
                m = r;
            }
            if m == i {
                break;
            }
            self.0.swap(i, m);
            i = m;
        }
        Some(top)
    }
}

impl PartialEq for HeapItems {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.sorted() == other.sorted()
    }
}

/// A function value: a named function, or a function literal with the values it captured.
#[derive(Debug, Clone)]
pub struct Func(Arc<FuncKind>);

#[derive(Debug)]
enum FuncKind {
    Named(String),
    Closure {
        lambda: Arc<Lambda>,
        captured: Vec<(String, Value)>,
        effects: Effects,
        /// The literal's body lowered for the VM, when the VM made the value: then the
        /// captured values are in the order the code expects them (`vm.rs`).
        code: Option<Arc<lower::Chunk>>,
    },
}

impl PartialEq for Func {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Value {
    /// A record of type `name` with these fields, in order.
    pub fn record(name: &str, fields: Vec<(String, Value)>) -> Value {
        let (names, vals): (Vec<String>, Vec<Value>) = fields.into_iter().unzip();
        Value::Struct(
            Arc::new(RecordShape {
                name: name.to_string(),
                fields: names,
            }),
            vals.into(),
        )
    }

    /// The variant `name` of the enum `enum_name`, holding `vals`.
    pub fn variant(enum_name: &str, name: &str, vals: Vec<Value>) -> Value {
        Value::Variant(
            Arc::new(VariantTag {
                enum_name: enum_name.to_string(),
                name: name.to_string(),
            }),
            vals.into(),
        )
    }

    pub fn type_name(&self) -> String {
        match self {
            Value::Unit => "Unit".into(),
            Value::Int(_) => "Int".into(),
            Value::Float(_) => "Float".into(),
            Value::Bool(_) => "Bool".into(),
            Value::Str(_) => "Str".into(),
            Value::List(_) => "List".into(),
            Value::Tuple(_) => "Tuple".into(),
            Value::Map(_) => "Map".into(),
            Value::HMap(_) => "hashmap.HashMap".into(),
            Value::Struct(shape, _) => shape.name.clone(),
            Value::Variant(tag, _) => tag.enum_name.clone(),
            Value::Func(_) => "Fn".into(),
            Value::Big(_) => "BigInt".into(),
            Value::Heap(_) => "Heap".into(),
            Value::Set(_) => "Set".into(),
            Value::Bytes(_) => "Bytes".into(),
            Value::Regex(_) => "regex.Regex".into(),
            Value::Rng(_) => "random.Rng".into(),
            Value::Handle(h) => h.kind.into(),
            Value::Ok(_) | Value::Err(_) => "Result".into(),
            Value::Some(_) | Value::None => "Option".into(),
        }
    }

    /// How the value prints: strings without quotes.
    pub fn show(&self) -> String {
        match self {
            Value::Str(s) => s.to_string(),
            other => other.repr(),
        }
    }

    /// How the value appears inside other values and in error messages.
    pub fn repr(&self) -> String {
        let list = |items: &[Value]| {
            items
                .iter()
                .map(|v| v.repr())
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self {
            Value::Unit => "()".into(),
            Value::Int(n) => n.to_string(),
            Value::Float(x) => crate::text::float_repr(*x),
            Value::Bool(b) => b.to_string(),
            Value::Str(s) => crate::text::str_repr(s),
            Value::List(items) => format!("[{}]", list(items)),
            Value::Tuple(items) => format!("({})", list(items)),
            Value::Map(entries) => {
                let parts: Vec<String> = entries
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k.repr(), v.repr()))
                    .collect();
                format!("{{{}}}", parts.join(", "))
            }
            Value::HMap(entries) => {
                let parts: Vec<String> = entries
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k.repr(), v.repr()))
                    .collect();
                format!("{{{}}}", parts.join(", "))
            }
            // A record or variant of another module prints without its module
            // (RFC 0009, step 4): `Missing("kiwi")`, not `catalog.Missing("kiwi")`.
            Value::Struct(shape, vals) if vals.is_empty() => {
                format!("{} {{}}", short(&shape.name))
            }
            Value::Struct(shape, vals) => {
                let parts: Vec<String> = shape
                    .fields
                    .iter()
                    .zip(vals.iter())
                    .map(|(k, v)| format!("{k}: {}", v.repr()))
                    .collect();
                format!("{} {{ {} }}", short(&shape.name), parts.join(", "))
            }
            Value::Variant(tag, vals) if vals.is_empty() => short(&tag.name).to_string(),
            Value::Variant(tag, vals) => format!("{}({})", short(&tag.name), list(vals)),
            Value::Func(f) => match &*f.0 {
                FuncKind::Named(n) => format!("<fn {n}>"),
                FuncKind::Closure { .. } => "<fn>".into(),
            },
            Value::Big(n) => n.to_string(),
            Value::Heap(h) => format!("Heap([{}])", list(&h.sorted())),
            Value::Set(items) => format!("Set([{}])", list(&items.to_vec())),
            Value::Bytes(b) => crate::text::bytes_repr(b),
            Value::Regex(r) => format!("<regex {}>", crate::text::str_repr(r.0.as_str())),
            Value::Rng(_) => "<random.Rng>".into(),
            Value::Handle(h) => format!("<{} {}>", h.kind, h.id),
            Value::Ok(v) => format!("Ok({})", v.repr()),
            Value::Err(v) => format!("Err({})", v.repr()),
            Value::Some(v) => format!("Some({})", v.repr()),
            Value::None => "None".into(),
        }
    }
}

/// A name without the module path that the module loader puts before the names of
/// imported modules (`catalog.Missing` is `Missing`).
pub fn short(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Orders map keys and `Ord` values: Ints, Floats, Strs, Bools and BigInts, and lists,
/// tuples and records of them, element by element or field by field.
pub fn compare(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Float(x), Value::Float(y)) => Some(x.total_cmp(y)),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
        (Value::Big(x), Value::Big(y)) => Some(x.cmp(y)),
        (Value::Bytes(x), Value::Bytes(y)) => Some(x.cmp(y)),
        // Lists compare element by element; a list that is a prefix of another is smaller.
        (Value::List(x), Value::List(y)) => {
            for (a, b) in x.iter().zip(y.iter()) {
                match compare(a, b)? {
                    Ordering::Equal => continue,
                    o => return Some(o),
                }
            }
            Some(x.len().cmp(&y.len()))
        }
        // Tuples compare element by element, so `sort` on `(priority, due)` sorts by both.
        (Value::Tuple(x), Value::Tuple(y)) if x.len() == y.len() => {
            for (a, b) in x.iter().zip(y) {
                match compare(a, b)? {
                    Ordering::Equal => continue,
                    o => return Some(o),
                }
            }
            Some(Ordering::Equal)
        }
        // Records compare field by field, in the order the fields are declared (RFC 0001).
        (Value::Struct(n, x), Value::Struct(m, y)) if n.name == m.name && x.len() == y.len() => {
            for (a, b) in x.iter().zip(y.iter()) {
                match compare(a, b)? {
                    Ordering::Equal => continue,
                    o => return Some(o),
                }
            }
            Some(Ordering::Equal)
        }
        _ => None,
    }
}

pub enum Flow {
    /// Early return, from `return` or `?`.
    Ret(Value),
    Break,
    Continue,
    /// Boxed, so that every evaluation's `Result` stays small.
    Fail(Box<Diag>),
    /// `exit(code)`: the run ends with this status (RFC 0011, 9.1).
    Exit(i32),
}

type R<T> = Result<T, Flow>;

/// The pieces of `s` that `.split()`, `.chars()`, `.words()` and `.lines()` make.
fn text_pieces(s: &str, kind: crate::text::Pieces, sep: &str) -> Arc<Vec<Value>> {
    Arc::new(
        crate::text::pieces(kind, s, sep)
            .into_iter()
            .map(|(a, b)| Value::Str(Text::piece(&s[a..b])))
            .collect(),
    )
}

/// R000: `drics run` (and `drics build`) on a program with no `main`.
fn no_main() -> Diag {
    Diag::error("R000", "this program has no `fn main()`", 0)
        .with_fix("add `fn main() uses Io { ... }`, or run its tests with `drics test`")
}

fn fail<T>(code: &'static str, msg: impl Into<String>, at: Span) -> R<T> {
    Err(Flow::Fail(Box::new(Diag::error(code, msg, at))))
}

/// R001 or R002 for a contract that could not be evaluated (decision 4A, F-06): an error
/// stopped it (`inner`), or it ran out of steps (`None`). `kind` is `requires` or `ensures`,
/// and `result` is what the function returned, for `ensures`.
fn contract_failed(
    f: &FnDecl,
    kind: &str,
    text: &str,
    at: Span,
    inner: &Option<Box<Diag>>,
    result: Option<&Value>,
    args: &[Value],
) -> Diag {
    let code = if kind == "requires" { "R001" } else { "R002" };
    let mut d = match inner {
        Some(inner) => Diag::error(
            code,
            format!(
                "contract failed: `{}` {kind} `{text}`, but the contract itself stopped with an error",
                f.name
            ),
            at,
        )
        .with_note(format!(
            "inside the contract: error[{}]: {}",
            inner.code, inner.msg
        )),
        None => Diag::error(
            code,
            format!(
                "contract failed: `{}` {kind} `{text}`, but the contract itself did not finish within {CONTRACT_STEPS} steps",
                f.name
            ),
            at,
        )
        .with_note(
            "a step is a call of a function of the program or a loop iteration, counted over everything the contract runs",
        ),
    };
    if let Some(v) = result {
        d = d.with_note(format!("the function returned {}", v.repr()));
    }
    if !args.is_empty() {
        d = d.with_note(format!("called with {}", describe_args(f, args)));
    }
    d.with_fix(match inner {
        Some(_) => {
            "a contract must give `true` or `false` for every argument: guard the part that can fail, as in `d != 0 and n / d > 1`"
        }
        None => "make sure the contract, and every function it calls, finishes quickly",
    })
}

fn fail_fix<T>(code: &'static str, msg: impl Into<String>, at: Span, fix: &str) -> R<T> {
    Err(Flow::Fail(Box::new(
        Diag::error(code, msg, at).with_fix(fix),
    )))
}

struct Var<'e> {
    val: Value,
    mutable: bool,
    /// The declared type of an annotated `let mut`, borrowed from the program.
    ty: Option<&'e TypeRef>,
}

impl<'e> Var<'e> {
    fn new(val: Value, mutable: bool, ty: Option<&'e TypeRef>) -> Self {
        Var { val, mutable, ty }
    }
}

/// The variables of one running call: a flat list, newest last, with the start of each
/// block's scope marked. A name is found by searching from the newest variable back, so
/// an inner `let` hides an outer one, and leaving a block forgets its variables at once.
/// The names are borrowed from the program (or from the function value being called),
/// so making a variable copies no name and needs no hashing.
struct Env<'e> {
    vars: Vec<(&'e str, Var<'e>)>,
}

impl<'e> Env<'e> {
    fn new() -> Self {
        Env { vars: Vec::new() }
    }

    /// Starts a scope; give what it returns to `pop_scope` to end it.
    fn push_scope(&mut self) -> usize {
        self.vars.len()
    }

    fn pop_scope(&mut self, start: usize) {
        self.vars.truncate(start);
    }

    fn define(&mut self, name: &'e str, var: Var<'e>) {
        self.vars.push((name, var));
    }

    fn get(&self, name: &str) -> Option<&Var<'e>> {
        self.vars
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v)
    }

    /// Where the variable `name` is, counting from the outermost.
    fn position(&self, name: &str) -> Option<usize> {
        self.vars.iter().rposition(|(n, _)| *n == name)
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut Var<'e>> {
        self.vars
            .iter_mut()
            .rev()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v)
    }
}

/// One step from a variable to the place an assignment or a mutating method changes.
enum Seg<'s> {
    Field(&'s str),
    Index(Value, Span),
}

pub struct Interp<'p> {
    fns: FxMap<&'p str, &'p FnDecl>,
    /// The effects of each function whose `uses` has no effect variable, computed once.
    /// Keyed by the declaration's address, which is cheaper to hash than its name.
    fixed_effects: FxMap<usize, Effects>,
    /// Emptied variable lists of finished calls, kept to be reused by the next ones.
    env_pool: Vec<Vec<(&'p str, Var<'p>)>>,
    types: FxMap<&'p str, &'p TypeDecl>,
    variants: FxMap<&'p str, (&'p str, &'p Variant)>,
    /// The names of the program's enums.
    enum_names: FxMap<&'p str, ()>,
    /// The shape of each record type, shared by its values.
    shapes: FxMap<&'p str, Arc<RecordShape>>,
    /// The tag of each variant, shared by its values.
    tags: FxMap<&'p str, Arc<VariantTag>>,
    /// The empty effect set, shared.
    no_effects: Effects,
    /// Print to stdout as the program runs. When false, output is only collected.
    pub echo: bool,
    pub output: Vec<String>,
    depth: usize,
    /// The effects each active call may use; the last entry is the running one.
    frames: FxStack,
    /// In a sandboxed run (`--allow`), what the built-ins may do (RFC 0007).
    pub grants: Option<crate::sandbox::Grants>,
    /// Record, replay or fake the effectful built-ins (`journal.rs`).
    pub journal: crate::journal::Mode,
    /// The user functions being called, with where, for the call path in R016 and R017.
    stack: Vec<(&'p str, Span)>,
    /// The name of the running root (`main` or `test "name"`), for call paths.
    root: String,
    /// Where each source line starts, to give lines in call paths. Empty when unknown.
    line_starts: Vec<usize>,
    /// The files of a program of several modules, for the same.
    source: Option<Box<crate::diag::SourceFile>>,
    /// In a program of several modules, the entry module's path, for the journal.
    pub entry_module: Option<String>,
    /// `--props`: how many loop iterations and calls are left before R501.
    pub fuel: Option<u64>,
    /// While a contract is checked: how many steps are left (`CONTRACT_STEPS`), and whether
    /// they ran out, which stops the innermost contract being checked.
    contract_fuel: Option<u64>,
    contract_out_of_steps: bool,
    /// Where the last `?` that returned an Err or a None is, for R014.
    try_at: Span,
    /// `last_use`'s answers, by the address of the statement.
    last_uses: FxMap<usize, Dead>,
    /// Set just before `exec_block` runs a function's or a `match` arm's body: where the
    /// variables that end with that block start.
    block_locals: Option<usize>,
    /// The value a function returned when its own `ensures` broke (R002), for `--props`.
    pub broken_result: Option<Value>,
    /// In `xs[i()] += 1`, the index values, computed once, by the span of each index
    /// expression (erratum E43: the index was evaluated twice).
    pinned: Vec<((Span, Span), Value)>,
    /// Which engine runs function bodies: the bytecode VM (`vm.rs`), or this tree-walker.
    /// Set from `DRICS_ENGINE` (`tree` or `vm`) when the interpreter is made.
    pub engine: Engine,
    /// The VM's per-function code, made on first call, and its pools.
    vm: vm::VmState<'p>,
    /// The `.sum()` calls on a `List<Float>` (`Program::float_sums`), whose value is `0.0`
    /// when the list is empty.
    float_sums: HashSet<(Span, Span)>,
    /// What `args()` gives: the words after the program file (RFC 0011, 9.1).
    pub args: Vec<String>,
    /// The status `main` gave to `exit`, when it called it.
    pub exit_code: Option<i32>,
    /// Where the last `exit` was called, for R702.
    exit_at: Span,
    /// False in `drics test`, which is hermetic: `read_line()` and `read_stdin()` then
    /// see an empty standard input, and never wait for one.
    pub real_stdin: bool,
    /// Where `Random` draws come from (RFC 0011, 3.5): the operating system, or `--seed N`
    /// (and `drics test`'s default seed 1).
    pub random: crate::stdrandom::Source,
    /// True when the seed came from `--seed`: `random.token` and `crypto.password_hash` then
    /// say at each call where their secret came from (RFC 0011, 11).
    pub warn_seeded: bool,
    /// True only in `drics test`, which is hermetic (RFC 0011, 3.5): secrets (`random.token`,
    /// the salt of `crypto.password_hash`) then come from the test's seed too. Everywhere
    /// else they come from the OS, even under `--seed` (0.9.16).
    pub seed_secrets: bool,
    /// `--clock RFC3339` (RFC 0011, 3.5): a fake clock that starts at that instant and that
    /// only `time.sleep` moves on, without waiting.
    pub clock: Option<FakeClock>,
    /// The number of the last handle made (`tcp.Conn`, `tcp.Listener`, `http.Server`), so
    /// that handles are numbered in order of creation (RFC 0011, 7.4; 0.9.21).
    pub handles: i64,
    /// True in `drics test` without `--allow` or `--fakes`, which denies `Net` (RFC 0011, 3.5
    /// and 11: a test that passes because it reached a live service is a flaky test).
    pub deny_net: bool,
    /// True in `drics test` without `--allow` or `--fakes`, which denies `Proc` too (0.9.20).
    pub deny_proc: bool,
    /// `drics test --coverage` (0.9.22): what ran, counted by the tree-walker
    /// (`coverage.rs`). None when coverage is off, which costs one test per statement.
    pub coverage: Option<Box<crate::coverage::Hits>>,
    /// `drics run --profile` (0.9.23): the calls of the program's functions, timed
    /// (`profile.rs`). None when off, which costs one test per call.
    pub profile: Option<Box<crate::profile::Profile>>,
    /// When set, the lines the interpreter writes to stderr itself (the seeded-secret and
    /// `http.serve` notes) are kept here instead, so that `drics test`, which runs tests in
    /// parallel, can print them in the tests' order (0.9.22).
    pub stderr_lines: Option<Vec<String>>,
}

/// The fake clock of `--clock`: where it started, and how far `time.sleep` has moved it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FakeClock {
    pub start_ns: i64,
    pub elapsed_ns: i64,
}

/// When the process started, for `time.monotonic()`.
fn process_start() -> std::time::Instant {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *START.get_or_init(std::time::Instant::now)
}

/// The outcome of one `--props` call.
pub enum Probe {
    /// The arguments do not satisfy `requires`.
    Discard,
    Pass(Value),
    /// The run-time error, and the value returned when an own `ensures` broke.
    Fail(Box<Diag>, Option<Value>),
}

pub enum TestResult {
    Pass,
    Fail(Diag),
}

impl<'p> Interp<'p> {
    pub fn new(prog: &'p Program, echo: bool) -> Self {
        let mut variants = FxMap::default();
        for en in &prog.enums {
            for v in &en.variants {
                variants.insert(v.name.as_str(), (en.name.as_str(), v));
            }
        }
        // Functions with one set of effects share it, so that a call between them
        // pushes nothing new on the effect stack (`FxStack`).
        let no_effects = Effects::from(Vec::new());
        let mut sets: HashMap<Vec<String>, Effects> = HashMap::new();
        sets.insert(vec![], no_effects.clone());
        let mut fixed_effects = FxMap::default();
        for f in &prog.fns {
            if !f.uses.iter().any(|(u, _)| is_effect_var(u)) {
                let mut effects: Vec<String> = f.uses.iter().map(|(u, _)| u.clone()).collect();
                effects.sort();
                effects.dedup();
                let set = sets
                    .entry(effects)
                    .or_insert_with_key(|e| Effects::from(e.clone()))
                    .clone();
                fixed_effects.insert(std::ptr::from_ref(f) as usize, set);
            }
        }
        let vm = vm::VmState::new(prog, &fixed_effects);
        Interp {
            fns: prog.fns.iter().map(|f| (f.name.as_str(), f)).collect(),
            fixed_effects,
            env_pool: vec![],
            types: prog.types.iter().map(|t| (t.name.as_str(), t)).collect(),
            variants,
            // An enum without variants (E026) has no values, and was never looked up.
            enum_names: prog
                .enums
                .iter()
                .filter(|e| !e.variants.is_empty())
                .map(|e| (e.name.as_str(), ()))
                .collect(),
            no_effects,
            shapes: prog
                .types
                .iter()
                .map(|t| {
                    let shape = RecordShape {
                        name: t.name.clone(),
                        fields: t.fields.iter().map(|(f, _)| f.clone()).collect(),
                    };
                    (t.name.as_str(), Arc::new(shape))
                })
                .collect(),
            tags: prog
                .enums
                .iter()
                .flat_map(|en| {
                    en.variants.iter().map(|v| {
                        let tag = VariantTag {
                            enum_name: en.name.clone(),
                            name: v.name.clone(),
                        };
                        (v.name.as_str(), Arc::new(tag))
                    })
                })
                .collect(),
            echo,
            output: vec![],
            depth: 0,
            frames: FxStack::default(),
            grants: None,
            journal: crate::journal::Mode::Live,
            stack: vec![],
            root: "main".into(),
            line_starts: vec![],
            source: None,
            entry_module: None,
            fuel: None,
            contract_fuel: None,
            contract_out_of_steps: false,
            try_at: 0,
            last_uses: FxMap::default(),
            block_locals: None,
            broken_result: None,
            pinned: vec![],
            engine: Engine::from_env(),
            vm,
            float_sums: prog.float_sums.get().cloned().unwrap_or_default(),
            args: vec![],
            exit_code: None,
            exit_at: 0,
            real_stdin: true,
            random: crate::stdrandom::Source::default(),
            warn_seeded: false,
            seed_secrets: false,
            clock: None,
            handles: 0,
            deny_net: false,
            deny_proc: false,
            coverage: None,
            profile: None,
            stderr_lines: None,
        }
    }

    /// Runs `main`. Returns what it returned, or the runtime error.
    pub fn run_main(&mut self) -> Result<Value, Diag> {
        let Some(main) = self.fns.get("main").copied() else {
            return Err(no_main());
        };
        self.frames.clear();
        self.stack.clear();
        self.root = "main".into();
        self.exit_code = None;
        match self.with_big_stack(|it| it.call_user(main, vec![], main.at)) {
            Ok(v) | Err(Flow::Ret(v)) => Ok(v),
            Err(Flow::Fail(d)) => Err(*d),
            Err(Flow::Exit(code)) => {
                self.exit_code = Some(code);
                Ok(Value::Unit)
            }
            Err(Flow::Break | Flow::Continue) => Ok(Value::Unit),
        }
    }

    pub fn run_test(&mut self, t: &TestDecl) -> TestResult {
        self.frames = FxStack::of(vec![t.uses.iter().map(|(u, _)| u.clone()).collect()]);
        self.stack.clear();
        self.root = t.label();
        if let crate::journal::Mode::Fakes(f) = &mut self.journal {
            f.reset();
        }
        // Each test draws from the seed's first number, whatever ran before it.
        self.random.restart();
        self.try_at = t.at;
        let r = self.with_big_stack(|it| {
            let mut env = Env::new();
            it.exec_block(&t.body, &mut env)
        });
        match r {
            Err(Flow::Fail(mut d)) => {
                self.keep_stack(&mut d, None);
                TestResult::Fail(*d)
            }
            Err(Flow::Exit(0)) => TestResult::Pass,
            Err(Flow::Exit(code)) => TestResult::Fail(
                Diag::error(
                    "R702",
                    format!("`exit({code})` ended the test with a failure status"),
                    self.exit_at,
                )
                .with_note(
                    "in a test, `exit(0)` ends the test, which passes; any other status fails it",
                ),
            ),
            // `return` is not allowed in tests, so this came from `?`.
            Err(Flow::Ret(v)) => TestResult::Fail(
                Diag::error(
                    "R014",
                    format!("`?` stopped the test at {}", v.repr()),
                    self.try_at,
                )
                .with_note("in a test, `?` on Err or None fails the test"),
            ),
            _ => TestResult::Pass,
        }
    }

    /// Runs `f` on a thread with a stack large enough for deep recursion.
    pub fn on_big_stack<T: Send>(&mut self, f: impl FnOnce(&mut Self) -> T + Send) -> T {
        self.with_big_stack(f)
    }

    /// `--props`: calls the pure function `f` with `args`, with no effects allowed and
    /// at most `fuel` calls and loop iterations. Call it inside `on_big_stack`.
    pub fn probe(&mut self, f: &'p FnDecl, args: Vec<Value>, fuel: u64) -> Probe {
        self.probe_in(f, args, fuel, vec![self.no_effects.clone()])
    }

    /// `--prove`: calls `f`, which may have effects, as `probe` does, without touching
    /// the world. It runs as a replay of an empty trace (`journal.rs`): what it prints is
    /// only kept, and its first other effectful call stops it with R016, before the
    /// call is made. Call it inside `on_big_stack`.
    pub fn probe_isolated(&mut self, f: &'p FnDecl, args: Vec<Value>, fuel: u64) -> Probe {
        let empty = crate::journal::Trace::default();
        self.journal = crate::journal::Mode::Replay(crate::journal::Replayer::new(empty, true));
        self.probe_in(f, args, fuel, vec![])
    }

    fn probe_in(
        &mut self,
        f: &'p FnDecl,
        args: Vec<Value>,
        fuel: u64,
        frames: Vec<Effects>,
    ) -> Probe {
        self.frames = FxStack::of(frames);
        self.stack.clear();
        self.root = "--props".into();
        self.depth = 0;
        self.fuel = Some(fuel);
        self.broken_result = None;
        let mut env = Env::new();
        for (p, v) in f.params.iter().zip(args.iter()) {
            // A parameter is never mutable, so its declared type is never needed
            // again: arguments were checked against it on the way in.
            env.define(&p.name, Var::new(v.clone(), false, None));
        }
        for c in &f.requires {
            match self.eval_contract(&c.expr, &mut env) {
                Ok(Ok(true)) => {}
                // A precondition that is false, or that cannot even be evaluated for
                // these values, rules them out.
                _ => return Probe::Discard,
            }
        }
        let out = self.call_user(f, args, f.at);
        self.fuel = None;
        match out {
            Ok(v) | Err(Flow::Ret(v)) => Probe::Pass(v),
            Err(Flow::Break | Flow::Continue | Flow::Exit(_)) => Probe::Pass(Value::Unit),
            Err(Flow::Fail(d)) => {
                let own = d.code == "R002" && f.ensures.iter().any(|c| c.expr.at == d.at);
                let result = if own { self.broken_result.take() } else { None };
                Probe::Fail(d, result)
            }
        }
    }

    /// The interpreter recurses on the native stack, so programs run on a thread
    /// with a stack large enough for MAX_DEPTH nested calls.
    fn with_big_stack<T: Send>(&mut self, f: impl FnOnce(&mut Self) -> T + Send) -> T {
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(STACK_BYTES)
                .spawn_scoped(scope, || f(self))
                .expect("failed to start the interpreter thread")
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }

    // ---------- effects ----------

    /// Checks that the running code may use `effect`.
    /// `what` names the caller in the message; it is only built when the check fails.
    fn allow(&self, effect: &str, what: impl Fn() -> String, at: Span) -> R<()> {
        match self.frames.last() {
            Some(allowed) if !allowed.iter().any(|a| a == effect) => fail_fix(
                "R012",
                format!(
                    "{} uses effect `{effect}`, which the running code did not declare",
                    what()
                ),
                at,
                "a function value passed in may only use the effects its caller declares",
            ),
            _ => Ok(()),
        }
    }

    /// In a sandboxed run, checks the grant for a built-in call, the second layer
    /// behind the static check (RFC 0007, section 4).
    fn granted(&self, name: &str, effect: &str, args: &[Value], at: Span) -> R<()> {
        // Listening (RFC 0011, 3.3 and 7.3; 0.9.21): loopback, or an address a `Net.listen:`
        // grant names (R711), with or without `--allow`, in a replay and with `--fakes` too.
        if matches!(name, "__http_listen" | "__tcp_listen")
            && let Some(Value::Str(addr)) = args.first()
        {
            let call = if name == "__tcp_listen" {
                "tcp.listen"
            } else {
                "http.serve"
            };
            match crate::stdtcp::check_listen(call, addr.as_str(), self.grants.as_ref()) {
                Ok(_) | Err(crate::stdhttp::Failure::Err(_)) => {}
                Err(f) => return Err(self.stop_of(f, at)),
            }
        }
        let Some(g) = &self.grants else {
            return Ok(());
        };
        let shown_name = crate::builtins::public_name(name);
        let deny = |why: String, fix: String| {
            fail_fix(
                "R015",
                format!("`{shown_name}` was denied: {why}"),
                at,
                &fix,
            )
        };
        if !g.has(effect) {
            return deny(
                format!("this run does not grant `{effect}`"),
                format!("re-run with `--allow {}` added", effect),
            );
        }
        if effect == "Proc" {
            // The program, the working directory and `PATH` (RFC 0011, 3.3 and 8; 0.9.20), in
            // a replay and with `--fakes` too.
            let Some(c) = crate::stdproc::command_of(args) else {
                return fail(
                    "R006",
                    format!("`{shown_name}` got arguments of other types than its signature's"),
                    at,
                );
            };
            return match crate::stdproc::check(&c, Some(g)) {
                Ok(()) => Ok(()),
                Err(f) => Err(self.stop_of(f, at)),
            };
        }
        if name == "__tcp_connect" {
            // The host and port (RFC 0011, 7.4; 0.9.21); the addresses are checked as the
            // connection is made (`stdtcp::connect`).
            if let Some((host, port)) = crate::stdtcp::connect_target(args)
                && !g.allows_net(&host, port)
            {
                return deny(
                    format!(
                        "`{host}:{port}` is not one of the granted hosts `{}`",
                        g.net_grants_shown()
                    ),
                    format!("grant it with `--allow Net:{host}:{port}`"),
                );
            }
            return Ok(());
        }
        if effect == "Net" {
            // The host and port of each URL (RFC 0011, 3.3); the client checks every redirect
            // again, and the addresses (`stdhttp::Client::check_hop`).
            for u in crate::stdhttp::urls_of(name, args) {
                if let Ok(p) = crate::stdurl::parse(&u) {
                    let port = p.effective_port();
                    if !g.allows_net(&p.host, port) {
                        return deny(
                            format!(
                                "`{}:{port}` is not one of the granted hosts `{}`",
                                p.host,
                                g.net_grants_shown()
                            ),
                            format!("grant it with `--allow Net:{}:{port}`", p.host),
                        );
                    }
                }
            }
            return Ok(());
        }
        if effect == "File" {
            // Each path argument, for the access the function makes (RFC 0011, 3.3).
            let mut paths: Vec<(String, crate::sandbox::Access)> =
                crate::sandbox::file_access(name)
                    .iter()
                    .filter_map(|(k, acc)| match args.get(*k) {
                        Some(Value::Str(p)) => Some((p.as_str().to_string(), *acc)),
                        _ => None,
                    })
                    .collect();
            // `fs.temp_dir` creates a directory in the system's temporary directory.
            if name == "__fs_temp_dir" {
                paths.push((
                    self.temp_base().to_string_lossy().into_owned(),
                    crate::sandbox::Access::Write,
                ));
            }
            for (p, acc) in paths {
                if !g.allows_file_op(name, &p, acc) {
                    let (shown, real) = crate::sandbox::describe_op_path(g, name, &p, acc);
                    let mode = if g.has_narrow_file() {
                        format!(" ({})", acc.verb())
                    } else {
                        String::new()
                    };
                    return deny(
                        format!(
                            "{shown} is outside the granted paths `{}`{mode}",
                            g.file_grants_shown()
                        ),
                        format!(
                            "change the path, or grant it with `--allow {}`",
                            g.file_fix(&real, acc)
                        ),
                    );
                }
            }
            return Ok(());
        }
        match (effect, args.first()) {
            // `cwd()` names no key, so only the whole of `Env` grants it. `args()` and
            // `env_vars()` are allowed by any `Env` grant (RFC 0011, 3.3).
            // `time.local_zone()` reads `TZ`, then the system setting.
            ("Env", None) if name == "__time_local_zone" && !g.allows_env("TZ") => deny(
                format!(
                    "this run grants only the keys `{}` of `Env`, and the zone is read from `TZ`",
                    g.scoped("Env").join(", ")
                ),
                "grant it with `--allow Env:TZ`".into(),
            ),
            // Under `Env:TZ` it reads only `TZ`: the system's zone files are not `TZ`, so
            // reading them needs the whole of `Env` (proofs/FINDINGS.md, F-16, M2).
            ("Env", None)
                if name == "__time_local_zone"
                    && !g.scoped("Env").is_empty()
                    && crate::stdtime::zone_from_tz().is_none() =>
            {
                deny(
                    format!(
                        "`TZ` is not set, and this run grants only the keys `{}` of `Env`; the system's zone files need all of `Env`",
                        g.scoped("Env").join(", ")
                    ),
                    "set `TZ`, or grant all of `Env` with `--allow Env`".into(),
                )
            }
            ("Env", None) if name == "cwd" && !g.scoped("Env").is_empty() => deny(
                format!(
                    "this run grants only the keys `{}` of `Env`, and the current directory is not one",
                    g.scoped("Env").join(", ")
                ),
                "grant all of it with `--allow Env`".into(),
            ),
            ("Env", Some(Value::Str(k))) if !g.allows_env(k) => deny(
                format!(
                    "`{k}` is not one of the granted keys `{}`",
                    g.scoped("Env").join(", ")
                ),
                format!("grant it with `--allow Env:{k}`"),
            ),
            _ => Ok(()),
        }
    }

    /// Enters a call that may use `effects`, which must all be allowed where it is called.
    fn enter(&mut self, effects: &Effects, what: impl Fn() -> String, at: Span) -> R<()> {
        for e in effects.iter() {
            self.allow(e, &what, at)?;
        }
        if self.depth >= MAX_DEPTH {
            return fail_fix(
                "R009",
                format!("calls nested more than {MAX_DEPTH} deep, in {}", what()),
                at,
                "check that the recursion has a base case that is reached",
            );
        }
        self.frames.push(effects);
        self.depth += 1;
        Ok(())
    }

    /// `enter` for a call that may use what the running code may, as a function literal
    /// without `uses` does: every effect is allowed, so only the depth is checked.
    fn enter_same(&mut self, what: impl Fn() -> String, at: Span) -> R<()> {
        if self.depth >= MAX_DEPTH {
            return fail_fix(
                "R009",
                format!("calls nested more than {MAX_DEPTH} deep, in {}", what()),
                at,
                "check that the recursion has a base case that is reached",
            );
        }
        match self.frames.0.last_mut() {
            Some((_, n)) => *n += 1,
            // With no effect stack, `running_effects` gives no effects.
            None => {
                let none = self.no_effects.clone();
                self.frames.push(&none);
            }
        }
        self.depth += 1;
        Ok(())
    }

    fn leave(&mut self) {
        self.frames.pop();
        self.depth -= 1;
    }

    /// The effects a function value may use when called.
    fn func_effects(&self, f: &Func) -> Effects {
        match &*f.0 {
            FuncKind::Named(n) => self.fns.get(n.as_str()).map_or_else(
                || self.no_effects.clone(),
                |d| {
                    d.uses
                        .iter()
                        .map(|(u, _)| u.clone())
                        .filter(|u| !is_effect_var(u))
                        .collect()
                },
            ),
            // Without `uses`, a literal's effects were inferred by the checker; at run
            // time it may use what its caller may.
            FuncKind::Closure { lambda, .. } if lambda.uses.is_empty() => self.running_effects(),
            FuncKind::Closure { effects, .. } => effects.clone(),
        }
    }

    /// The effects the running code may use.
    fn running_effects(&self) -> Effects {
        self.frames
            .last()
            .cloned()
            .unwrap_or_else(|| self.no_effects.clone())
    }

    // ---------- calls ----------

    fn call_user(&mut self, f: &'p FnDecl, args: Vec<Value>, call_at: Span) -> R<Value> {
        if self.engine == Engine::Vm
            && let Some(idx) = self.vm.index(f)
        {
            let mut args = args;
            return self.call_indexed(idx, &mut args, call_at);
        }
        self.call_user_tree(f, args, call_at)
    }

    /// Calls a function of the program on the tree-walker.
    fn call_user_tree(&mut self, f: &'p FnDecl, args: Vec<Value>, call_at: Span) -> R<Value> {
        if let Some(c) = self.coverage.as_deref_mut() {
            c.call(f.at);
        }
        self.check_args(f, &args, call_at)?;
        let effects = self.call_effects(f, &args);

        let mut env = Env {
            vars: self.env_pool.pop().unwrap_or_default(),
        };
        // The arguments are kept only when a contract may need to show them.
        let keep = !f.requires.is_empty() || !f.ensures.is_empty();
        let args = if keep {
            for (p, v) in f.params.iter().zip(args.iter()) {
                // A parameter is never mutable, so its declared type is never needed
                // again: arguments were checked against it on the way in.
                env.define(&p.name, Var::new(v.clone(), false, None));
            }
            args
        } else {
            for (p, v) in f.params.iter().zip(args) {
                env.define(&p.name, Var::new(v, false, None));
            }
            vec![]
        };
        self.check_requires(f, &mut env, &args, call_at)?;

        self.enter(&effects, || format!("`{}`", f.name), call_at)?;
        self.spend()?;
        self.stack.push((f.name.as_str(), call_at));
        // Pinned indexes belong to the caller's statement, not to this call.
        let pinned = std::mem::take(&mut self.pinned);
        self.block_locals = Some(0);
        if let Some(p) = self.profile.as_deref_mut() {
            p.enter(&f.name);
        }
        let mut result = self.exec_block(&f.body, &mut env);
        if let Some(p) = self.profile.as_deref_mut() {
            p.leave();
        }
        self.keep_stack_of(&mut result, None);
        self.pinned = pinned;
        self.stack.pop();
        self.leave();
        if self.env_pool.len() < 64 {
            let mut vars = std::mem::take(&mut env.vars);
            vars.clear();
            self.env_pool.push(vars);
        }
        let value = match result {
            Ok(v) | Err(Flow::Ret(v)) => v,
            Err(Flow::Break | Flow::Continue) => Value::Unit,
            Err(fail) => return Err(fail),
        };
        let mut r = self.finish_call(f, &args, value);
        self.keep_stack_of(&mut r, Some((f.name.as_str(), call_at)));
        r
    }

    /// R006 on the way into `f`: each argument against its parameter's type.
    fn check_args(&self, f: &FnDecl, args: &[Value], call_at: Span) -> R<()> {
        for (p, v) in f.params.iter().zip(args) {
            if !self.matches_type(v, &p.ty) {
                return Err(bad_arg(f, p, v, call_at));
            }
        }
        Ok(())
    }

    /// The effects of a call of `f` with `args`: the named ones, plus for each effect
    /// variable the effects of the function values passed for it.
    fn call_effects(&self, f: &FnDecl, args: &[Value]) -> Effects {
        if let Some(fx) = self.fixed_effects.get(&(std::ptr::from_ref(f) as usize)) {
            return fx.clone();
        }
        self.variable_effects(f, args)
    }

    /// `call_effects` for a function whose `uses` has an effect variable.
    fn variable_effects(&self, f: &FnDecl, args: &[Value]) -> Effects {
        let mut effects: Vec<String> = vec![];
        for (u, _) in &f.uses {
            if !is_effect_var(u) {
                effects.push(u.clone());
                continue;
            }
            for (p, v) in f.params.iter().zip(args) {
                // Function values may also arrive inside a list, a map or a record.
                if fn_type_vars_contain(&p.ty, u) {
                    let mut funcs = vec![];
                    collect_funcs(v, &mut funcs);
                    for func in funcs {
                        effects.extend(self.func_effects(&func).iter().cloned());
                    }
                }
            }
        }
        effects.sort();
        effects.dedup();
        Effects::from(effects)
    }

    /// `requires`, in `env`, which holds the parameters. `args` are the arguments, kept
    /// when there are contracts.
    fn check_requires(
        &mut self,
        f: &'p FnDecl,
        env: &mut Env<'p>,
        args: &[Value],
        call_at: Span,
    ) -> R<()> {
        for c in &f.requires {
            let holds = match self.eval_contract(&c.expr, env)? {
                Ok(b) => b,
                Err(inner) => {
                    let d = contract_failed(f, "requires", &c.text, call_at, &inner, None, args);
                    return Err(Flow::Fail(Box::new(d)));
                }
            };
            if !holds {
                let mut d = Diag::error(
                    "R001",
                    format!("contract broken: `{}` requires `{}`", f.name, c.text),
                    call_at,
                )
                .with_note("the caller broke this precondition");
                if !args.is_empty() {
                    d = d.with_note(format!("called with {}", describe_args(f, args)));
                }
                return Err(Flow::Fail(Box::new(d)));
            }
        }
        Ok(())
    }

    /// What a call of `f` gives back, once its body gave `value`: the return type
    /// checked (R006), then `ensures` (R002).
    fn finish_call(&mut self, f: &'p FnDecl, args: &[Value], mut value: Value) -> R<Value> {
        match &f.ret {
            None => value = Value::Unit,
            Some(t) => {
                if !self.matches_type(&value, t) {
                    return Err(bad_return(f, t, &value));
                }
            }
        }

        if !f.ensures.is_empty() {
            let mut env = Env::new();
            for (p, v) in f.params.iter().zip(args.iter()) {
                env.define(&p.name, Var::new(v.clone(), false, None));
            }
            env.define("result", Var::new(value.clone(), false, None));
            for c in &f.ensures {
                let holds = match self.eval_contract(&c.expr, &mut env)? {
                    Ok(b) => b,
                    Err(inner) => {
                        let d = contract_failed(
                            f,
                            "ensures",
                            &c.text,
                            c.expr.at,
                            &inner,
                            Some(&value),
                            args,
                        );
                        return Err(Flow::Fail(Box::new(d)));
                    }
                };
                if !holds {
                    self.broken_result = Some(value.clone());
                    let mut d = Diag::error(
                        "R002",
                        format!("contract broken: `{}` ensures `{}`", f.name, c.text),
                        c.expr.at,
                    )
                    .with_note(format!(
                        "the function itself is wrong: it returned {}",
                        value.repr()
                    ));
                    if !args.is_empty() {
                        d = d.with_note(format!("called with {}", describe_args(f, args)));
                    }
                    return Err(Flow::Fail(Box::new(d)));
                }
            }
        }
        Ok(value)
    }

    /// Calls a function value.
    fn call_value(&mut self, f: &Func, args: Vec<Value>, at: Span) -> R<Value> {
        let (lambda, captured, effects, code) = match &*f.0 {
            FuncKind::Named(name) => {
                let decl = self.fns[name.as_str()];
                if decl.params.len() != args.len() {
                    return fail(
                        "R006",
                        format!(
                            "`{name}` takes {} argument(s), but {} were given",
                            decl.params.len(),
                            args.len()
                        ),
                        at,
                    );
                }
                return self.call_user(decl, args, at);
            }
            FuncKind::Closure {
                lambda,
                captured,
                effects,
                code,
            } => {
                let effects = if lambda.uses.is_empty() {
                    self.running_effects()
                } else {
                    effects.clone()
                };
                (lambda.clone(), captured, effects, code)
            }
        };
        if lambda.params.len() != args.len() {
            return fail(
                "R006",
                format!(
                    "this function takes {} argument(s), but {} were given",
                    lambda.params.len(),
                    args.len()
                ),
                at,
            );
        }
        if let Some(code) = code
            && self.engine == Engine::Vm
        {
            let codes = self.codes();
            let mut args = args;
            return self.call_closure_vm(
                &codes,
                (&lambda, captured, code),
                Some(&effects),
                &mut args,
                at,
            );
        }
        // The captured values first, so that a parameter of the same name hides one.
        let mut env = Env::new();
        for (k, v) in captured {
            env.define(k, Var::new(v.clone(), false, None));
        }
        for (p, v) in lambda.params.iter().zip(args) {
            if let Some(t) = &p.ty
                && !self.matches_type(&v, t)
            {
                return Err(bad_param(p, t, &v, at));
            }
            env.define(&p.name, Var::new(v, false, None));
        }
        self.enter(&effects, || "this function value".to_string(), at)?;
        let pinned = std::mem::take(&mut self.pinned);
        self.block_locals = Some(0);
        let result = self.exec_block(&lambda.body, &mut env);
        self.pinned = pinned;
        self.leave();
        let value = match result {
            Ok(v) | Err(Flow::Ret(v)) => v,
            Err(Flow::Break | Flow::Continue) => Value::Unit,
            Err(fail) => return Err(fail),
        };
        if let Some(t) = &lambda.ret
            && !self.matches_type(&value, t)
        {
            return Err(bad_lambda_return(&lambda, t, &value));
        }
        Ok(value)
    }

    fn make_closure(&self, l: &Arc<Lambda>, env: &Env<'_>) -> Value {
        let mut names = HashSet::new();
        names_in_block(&l.body, &mut names);
        let mut captured = vec![];
        for n in names {
            if let Some(v) = env.get(&n) {
                captured.push((n, v.val.clone()));
            }
        }
        Value::Func(Func(Arc::new(FuncKind::Closure {
            lambda: l.clone(),
            captured,
            effects: self.closure_effects(l),
            code: None,
        })))
    }

    /// The effects a function literal declares, made when the literal is evaluated: an
    /// effect variable in it stands for what the enclosing call may use.
    fn closure_effects(&self, l: &Lambda) -> Effects {
        if l.uses.is_empty() {
            self.no_effects.clone()
        } else {
            let mut effects = vec![];
            for (u, _) in &l.uses {
                if is_effect_var(u) {
                    effects.extend(self.running_effects().iter().cloned());
                } else {
                    effects.push(u.clone());
                }
            }
            effects.sort();
            effects.dedup();
            Effects::from(effects)
        }
    }

    /// Evaluates a contract: `Ok(Ok(holds))`, or `Ok(Err(why))` when evaluating it stopped
    /// with an error, or ran out of steps (`None`), which is then reported as the
    /// contract's own failure (decision 4A, F-06). A `--props` budget that runs out
    /// (R501) is passed on.
    fn eval_contract<'e>(
        &mut self,
        e: &'e Expr,
        env: &mut Env<'e>,
    ) -> R<Result<bool, Option<Box<Diag>>>> {
        // Contracts are pure: they run with no effects allowed.
        let none = self.no_effects.clone();
        self.frames.push(&none);
        let outermost = self.contract_fuel.is_none();
        if outermost {
            self.contract_fuel = Some(CONTRACT_STEPS);
        }
        let depth = self.depth;
        let stack = self.stack.len();
        let v = self.eval(e, env);
        if outermost {
            self.contract_fuel = None;
        }
        self.frames.pop();
        let v = match v {
            Err(Flow::Fail(d)) if d.code != "R501" => {
                // A failure deep inside leaves the call stack as it was when it stopped.
                self.depth = depth;
                self.stack.truncate(stack);
                if std::mem::take(&mut self.contract_out_of_steps) {
                    return Ok(Err(None));
                }
                return Ok(Err(Some(d)));
            }
            v => v?,
        };
        match v {
            Value::Bool(b) => Ok(Ok(b)),
            other => fail(
                "R006",
                format!(
                    "a contract must be a Bool, but this one is {}",
                    other.type_name()
                ),
                e.at,
            ),
        }
    }

    /// A record or enum declared in the program (not a built-in type or a type parameter).
    fn is_declared_type(&self, name: &str) -> bool {
        self.types.contains_key(name) || self.enum_names.contains_key(name)
    }

    fn matches_type(&self, v: &Value, t: &TypeRef) -> bool {
        // A record or variant of the type named: what the last arms below decide, before the
        // names of the built-in types are tried one by one (0.9.26: it is on every call and
        // every variant built). A tag comes only from a declared type, and a declared type
        // cannot take a built-in type's name (E011).
        match v {
            Value::Variant(tag, _) if t.name == tag.enum_name => return true,
            Value::Struct(shape, _) if t.name == shape.name => return true,
            _ => {}
        }
        let arg = |i: usize| t.args.get(i);
        if t.is_fn() {
            let Value::Func(f) = v else {
                return false;
            };
            let arity = match &*f.0 {
                FuncKind::Named(n) => self.fns.get(n.as_str()).map(|d| d.params.len()),
                FuncKind::Closure { lambda, .. } => Some(lambda.params.len()),
            };
            if arity != Some(t.args.len() - 1) {
                return false;
            }
            // A literal without `uses` had its effects checked against this type
            // statically; when called, it may use only what its caller may.
            let inferred =
                matches!(&*f.0, FuncKind::Closure { lambda, .. } if lambda.uses.is_empty());
            return inferred
                || t.uses.iter().any(|u| is_effect_var(u))
                || self.func_effects(f).iter().all(|e| t.uses.contains(e));
        }
        match (t.name.as_str(), v) {
            ("Int", Value::Int(_)) | ("Float", Value::Float(_)) | ("Bool", Value::Bool(_)) => true,
            ("Str", Value::Str(_)) | ("Unit", Value::Unit) => true,
            ("BigInt", Value::Big(_)) => true,
            // Containers of plain data are checked by their first item only: this runs on
            // every call, and looking at every item made each call O(n)
            // (programs/DOGFOOD.md, finding 1). A container whose type holds a function
            // type is checked item by item: this check is what stops a function with
            // effects from reaching code typed as pure (proofs/FINDINGS.md, F-07).
            ("Heap", Value::Heap(h)) => match arg(0) {
                Some(et) => {
                    h.0.iter()
                        .take(items_to_check(t))
                        .all(|i| self.matches_type(i, et))
                }
                None => true,
            },
            ("List", Value::List(items)) => match arg(0) {
                Some(et) => items
                    .iter()
                    .take(items_to_check(t))
                    .all(|i| self.matches_type(i, et)),
                None => true,
            },
            ("Map", Value::Map(entries)) => {
                entries.iter().take(items_to_check(t)).all(|(k, val)| {
                    arg(0).is_none_or(|kt| self.matches_type(k, kt))
                        && arg(1).is_none_or(|vt| self.matches_type(val, vt))
                })
            }
            (crate::types::HASHMAP, Value::HMap(entries)) => {
                entries.iter().take(items_to_check(t)).all(|(k, val)| {
                    arg(0).is_none_or(|kt| self.matches_type(k, kt))
                        && arg(1).is_none_or(|vt| self.matches_type(val, vt))
                })
            }
            ("Bytes", Value::Bytes(_)) => true,
            ("std.regex.Regex", Value::Regex(_)) => true,
            ("std.random.Rng", Value::Rng(_)) => true,
            ("std.tcp.Conn", Value::Handle(h)) => h.kind == "tcp.Conn",
            ("std.tcp.Listener", Value::Handle(h)) => h.kind == "tcp.Listener",
            ("std.http.Server", Value::Handle(h)) => h.kind == "http.Server",
            ("Set", Value::Set(items)) => match arg(0) {
                Some(et) => items
                    .iter()
                    .take(items_to_check(t))
                    .all(|i| self.matches_type(i, et)),
                None => true,
            },
            ("Tuple", Value::Tuple(items)) => {
                items.len() == t.args.len()
                    && items
                        .iter()
                        .zip(&t.args)
                        .all(|(v, et)| self.matches_type(v, et))
            }
            ("Option", Value::None) => true,
            ("Option", Value::Some(x)) => arg(0).is_none_or(|et| self.matches_type(x, et)),
            ("Result", Value::Ok(x)) => arg(0).is_none_or(|et| self.matches_type(x, et)),
            ("Result", Value::Err(x)) => arg(1).is_none_or(|et| self.matches_type(x, et)),
            (name, Value::Struct(shape, _)) if self.is_declared_type(name) => name == shape.name,
            (name, Value::Variant(tag, _)) if self.is_declared_type(name) => name == tag.enum_name,
            // A type parameter such as `T`: the static types already checked it.
            (name, _) => !self.is_declared_type(name) && !BUILTIN_TYPES.contains(&name),
        }
    }

    // ---------- statements ----------

    fn exec_block<'e>(&mut self, b: &'e Block, env: &mut Env<'e>) -> R<Value> {
        let scope = env.push_scope();
        // Variables from here on end with the block: its own, and those of the call or
        // the `match` arm whose body it is.
        let local = self.block_locals.take().unwrap_or(scope);
        let mut last = Value::Unit;
        for (i, s) in b.iter().enumerate() {
            if let Some(c) = self.coverage.as_deref_mut() {
                c.stmt(crate::coverage::stmt_at(s));
            }
            let r = match self.last_use(b, i, local, env) {
                Some(name) => self.exec_moving(s, name, env),
                None => self.exec(s, env),
            };
            match r {
                Ok(v) => last = v,
                Err(e) => {
                    env.pop_scope(scope);
                    return Err(e);
                }
            }
        }
        env.pop_scope(scope);
        Ok(last)
    }

    /// The variable that statement `i` of `b` reads for the last time, so that it may take
    /// its value instead of copying it (DOGFOOD.md, F2; the VM's `lower::moves` finds the
    /// same and more, from the liveness of its registers). Only three shapes are looked
    /// at, `let y = x`, `y = x` and `x = match x { ... }`, and the answer is cached by
    /// the statement's address.
    fn last_use<'e>(
        &mut self,
        b: &'e Block,
        i: usize,
        local: usize,
        env: &Env<'e>,
    ) -> Option<&'e str> {
        let (name, assigns) = move_shape(&b[i])?;
        let key = std::ptr::from_ref(&b[i]) as usize;
        let dead = match self.last_uses.get(&key) {
            Some(d) => *d,
            None => {
                let d = if assigns {
                    Dead::Yes
                } else {
                    dead_after(b, i, name)
                };
                self.last_uses.insert(key, d);
                d
            }
        };
        let yes = match dead {
            Dead::Yes => true,
            Dead::IfLocal => env.position(name).is_some_and(|p| p >= local),
            Dead::No => false,
        };
        yes.then_some(name)
    }

    /// Runs statement `s`, one of `move_shape`'s, taking the value of `name`, which is
    /// not read again before it is assigned or goes out of scope. What is left in the
    /// variable keeps the kind of its value, which an assignment checks (`same_kind`).
    fn exec_moving<'e>(&mut self, s: &'e Stmt, name: &str, env: &mut Env<'e>) -> R<Value> {
        let taken = match env.get_mut(name) {
            Some(var) => vacate(&mut var.val, true),
            None => return self.exec(s, env),
        };
        match s {
            Stmt::Let {
                name,
                mutable,
                ty,
                at,
                ..
            } => {
                if let Some(t) = ty
                    && !self.matches_type(&taken, t)
                {
                    return fail(
                        "R006",
                        format!(
                            "`{name}` is declared as {t}, but its value is {} ({})",
                            taken.type_name(),
                            taken.repr()
                        ),
                        *at,
                    );
                }
                let ty = if *mutable { ty.as_ref() } else { None };
                env.define(name, Var::new(taken, *mutable, ty));
                Ok(Value::Unit)
            }
            Stmt::Assign { target, value, at } => {
                let v = match &value.kind {
                    ExprKind::Match { arms, .. } => self.match_value(taken, arms, env, value.at)?,
                    _ => taken,
                };
                self.assign_value(target, v, *at, env)?;
                Ok(Value::Unit)
            }
            _ => self.exec(s, env),
        }
    }

    /// Runs a loop body. Returns false when the loop should stop.
    fn loop_body<'e>(&mut self, body: &'e Block, env: &mut Env<'e>) -> R<bool> {
        self.spend()?;
        match self.exec_block(body, env) {
            Ok(_) | Err(Flow::Continue) => Ok(true),
            Err(Flow::Break) => Ok(false),
            Err(other) => Err(other),
        }
    }

    /// `target = value`.
    fn assign<'e>(
        &mut self,
        target: &'e Expr,
        value: &'e Expr,
        at: Span,
        env: &mut Env<'e>,
    ) -> R<()> {
        // `s += t` on a variable that holds a Str: append in place, which copies the string
        // only when another value shares it. `s` is read before `t` is evaluated, so when
        // `t` changes `s`, the general path below adds the two values as they were.
        let mut read = None;
        if self.pinned.is_empty()
            && let ExprKind::Var(name) = &target.kind
            && let ExprKind::Binary {
                op: BinOp::Add,
                left,
                right,
            } = &value.kind
            && matches!(&left.kind, ExprKind::Var(n) if n == name)
            && let Some(var) = env.get(name)
            && var.mutable
            && let Value::Str(before) = &var.val
        {
            let before = before.clone();
            let r = self.eval(right, env)?;
            if let Value::Str(t) = &r
                && let Some(var) = env.get_mut(name)
                && let Value::Str(s) = &mut var.val
                && *s == before
            {
                drop(before);
                s.push_str(t);
                return Ok(());
            }
            read = Some(binary_values(
                BinOp::Add,
                &Value::Str(before),
                &r,
                value.at,
            )?);
        }
        let v = match read {
            Some(v) => v,
            None => self.eval(value, env)?,
        };
        self.assign_value(target, v, at, env)
    }

    /// `target = v`, with `v` evaluated.
    fn assign_value<'e>(
        &mut self,
        target: &'e Expr,
        v: Value,
        at: Span,
        env: &mut Env<'e>,
    ) -> R<()> {
        // Assigning a whole variable that has a declared type checks it fully.
        if let ExprKind::Var(name) = &target.kind
            && let Some(var) = env.get(name)
            && let Some(t) = &var.ty
            && var.mutable
            && !self.matches_type(&v, t)
        {
            return fail(
                "R006",
                format!(
                    "`{name}` is declared as {t}, so it cannot hold {} ({})",
                    v.type_name(),
                    v.repr()
                ),
                at,
            );
        }
        let (slot, fresh) = self.lvalue(target, env, at, true)?;
        if !fresh && !same_kind(slot, &v) {
            return fail(
                "R006",
                format!(
                    "cannot assign {} to a place that holds {}",
                    v.type_name(),
                    slot.type_name()
                ),
                at,
            );
        }
        *slot = v;
        Ok(())
    }

    /// Runs one statement. An expression statement gives its value, so that the
    /// last one can be a block's value; others give `Unit`.
    fn exec<'e>(&mut self, s: &'e Stmt, env: &mut Env<'e>) -> R<Value> {
        match s {
            Stmt::Expr(e) => return self.eval(e, env),
            Stmt::Discard(e) => {
                self.eval(e, env)?;
            }
            Stmt::Break { .. } => return Err(Flow::Break),
            Stmt::Continue { .. } => return Err(Flow::Continue),
            Stmt::Let {
                name,
                mutable,
                ty,
                value,
                at,
                ..
            } => {
                let v = self.eval(value, env)?;
                if let Some(t) = ty
                    && !self.matches_type(&v, t)
                {
                    return fail(
                        "R006",
                        format!(
                            "`{name}` is declared as {t}, but its value is {} ({})",
                            v.type_name(),
                            v.repr()
                        ),
                        *at,
                    );
                }
                // Only a `let mut` can be assigned again, so only it keeps its type.
                let ty = if *mutable { ty.as_ref() } else { None };
                env.define(name, Var::new(v, *mutable, ty));
            }
            Stmt::LetPat { pat, value, at } => {
                let v = self.eval(value, env)?;
                let mut binds = vec![];
                if !match_pat(pat, &v, &mut binds) {
                    return fail(
                        "R007",
                        format!("the pattern does not match {}", v.repr()),
                        *at,
                    );
                }
                for (k, val) in binds {
                    env.define(k, Var::new(val, false, None));
                }
            }
            Stmt::Assign { target, value, at } => {
                // `t op= v` was read as `t = t op v`: evaluate the indexes in `t` once.
                let compound = matches!(&value.kind, ExprKind::Binary { left, .. }
                    if left.at == target.at && left.end == target.end);
                let saved = self.pinned.len();
                if compound {
                    let mut indexes = vec![];
                    let mut cur = target;
                    while let ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } =
                        &cur.kind
                    {
                        if let ExprKind::Index { index, .. } = &cur.kind {
                            indexes.push(&**index);
                        }
                        cur = recv;
                    }
                    for ix in indexes.into_iter().rev() {
                        match self.eval(ix, env) {
                            Ok(v) => self.pinned.push(((ix.at, ix.end), v)),
                            Err(e) => {
                                self.pinned.truncate(saved);
                                return Err(e);
                            }
                        }
                    }
                }
                let r = self.assign(target, value, *at, env);
                self.pinned.truncate(saved);
                r?;
            }
            Stmt::Return { value, .. } => {
                let v = match value {
                    Some(e) => self.eval(e, env)?,
                    None => Value::Unit,
                };
                return Err(Flow::Ret(v));
            }
            Stmt::While { cond, body } => loop {
                match self.eval(cond, env)? {
                    Value::Bool(true) => {
                        if !self.loop_body(body, env)? {
                            break;
                        }
                    }
                    Value::Bool(false) => break,
                    other => {
                        return fail(
                            "R006",
                            format!(
                                "a `while` condition must be a Bool, not {}",
                                other.type_name()
                            ),
                            cond.at,
                        );
                    }
                }
            },
            Stmt::For {
                var,
                iter,
                body,
                at,
                ..
            } => {
                // `for i in range(a, b)` counts without making the list, when `range`
                // is the built-in: no variable, function or variant of that name.
                if let ExprKind::Call { name, args } = &iter.kind
                    && name == "range"
                    && args.len() == 2
                {
                    let (a, b) = (self.eval(&args[0], env)?, self.eval(&args[1], env)?);
                    if env.get(name).is_none()
                        && !self.fns.contains_key("range")
                        && !self.variants.contains_key("range")
                    {
                        let (start, end) = match (a, b) {
                            (Value::Int(s), Value::Int(e)) => (s, e),
                            _ => return fail("R006", "`range` needs two Ints", iter.at),
                        };
                        if end.saturating_sub(start) > MAX_RANGE {
                            return fail(
                                "R010",
                                format!(
                                    "range({start}, {end}) is larger than the limit of {MAX_RANGE} items"
                                ),
                                iter.at,
                            );
                        }
                        for i in start..end {
                            let scope = env.push_scope();
                            env.define(var, Var::new(Value::Int(i), false, None));
                            let r = self.loop_body(body, env);
                            env.pop_scope(scope);
                            if !r? {
                                break;
                            }
                        }
                        return Ok(Value::Unit);
                    }
                    let list = self.call_named(name, vec![a, b], iter.at, env)?;
                    return self.for_items(list, var, body, *at, env);
                }
                let list = self.eval(iter, env)?;
                return self.for_items(list, var, body, *at, env);
            }
            Stmt::Expect { expr, text, at } => {
                if let ExprKind::Binary {
                    op: BinOp::Eq,
                    left,
                    right,
                } = &expr.kind
                {
                    let l = self.eval(left, env)?;
                    let r = self.eval(right, env)?;
                    if has_func(&l) || has_func(&r) {
                        return fail("R006", "functions cannot be compared", *at);
                    }
                    if l != r {
                        return Err(Flow::Fail(Box::new(
                            Diag::error("R008", format!("expect failed: {text}"), *at)
                                .with_note(format!("left:  {}", l.repr()))
                                .with_note(format!("right: {}", r.repr())),
                        )));
                    }
                } else {
                    match self.eval(expr, env)? {
                        Value::Bool(true) => {}
                        Value::Bool(false) => {
                            return fail("R008", format!("expect failed: {text}"), *at);
                        }
                        other => {
                            return fail(
                                "R006",
                                format!("`expect` needs a Bool, not {}", other.type_name()),
                                *at,
                            );
                        }
                    }
                }
            }
        }
        Ok(Value::Unit)
    }

    /// The shared tag of the variant `name` of the enum `en`.
    fn variant_tag(&self, en: &str, name: &str) -> Arc<VariantTag> {
        match self.tags.get(name) {
            Some(tag) if tag.enum_name == en => tag.clone(),
            _ => Arc::new(VariantTag {
                enum_name: en.to_string(),
                name: name.to_string(),
            }),
        }
    }

    /// Calls `name` with evaluated arguments: a function value held in a variable, a
    /// function of the program, an enum variant, or else a built-in function.
    fn call_named(&mut self, name: &str, vals: Vec<Value>, at: Span, env: &Env<'_>) -> R<Value> {
        if let Some(v) = env.get(name) {
            return match &v.val {
                Value::Func(f) => {
                    let f = f.clone();
                    self.call_value(&f, vals, at)
                }
                other => fail(
                    "R006",
                    format!("`{name}` is {}, not a function", other.type_name()),
                    at,
                ),
            };
        }
        if let Some(f) = self.fns.get(name).copied()
            && !crate::builtins::binds_to_intrinsic(name)
        {
            return self.call_user(f, vals, at);
        }
        if let Some((en, v)) = self.variants.get(name).copied() {
            for (t, val) in v.fields.iter().zip(&vals) {
                if !self.matches_type(val, t) {
                    return fail(
                        "R006",
                        format!(
                            "`{name}` holds {t}, but got {} ({})",
                            val.type_name(),
                            val.repr()
                        ),
                        at,
                    );
                }
            }
            return Ok(Value::Variant(self.variant_tag(en, name), vals.into()));
        }
        self.call_builtin(name, vals, at)
    }

    /// Runs a `for` loop's body for each item of `iter`: the items of a List, the
    /// characters of a Str, or the keys of a Map.
    fn for_items<'e>(
        &mut self,
        iter: Value,
        var: &'e str,
        body: &'e Block,
        at: Span,
        env: &mut Env<'e>,
    ) -> R<Value> {
        let each = |me: &mut Self, item: Value, env: &mut Env<'e>| -> R<bool> {
            let scope = env.push_scope();
            env.define(var, Var::new(item, false, None));
            let r = me.loop_body(body, env);
            env.pop_scope(scope);
            r
        };
        match &iter {
            // The list is not copied: each item is, as it is reached.
            Value::List(items) => {
                for item in items.iter() {
                    if !each(self, item.clone(), env)? {
                        break;
                    }
                }
            }
            Value::Str(s) => {
                for c in s.chars() {
                    if !each(self, Value::Str(Text::from(c.to_string())), env)? {
                        break;
                    }
                }
            }
            Value::Map(entries) => {
                for (k, _) in entries.iter() {
                    if !each(self, k.clone(), env)? {
                        break;
                    }
                }
            }
            Value::HMap(entries) => {
                for (k, _) in entries.iter() {
                    if !each(self, k.clone(), env)? {
                        break;
                    }
                }
            }
            Value::Set(items) => {
                for x in items.iter() {
                    if !each(self, x.clone(), env)? {
                        break;
                    }
                }
            }
            other => {
                return fail(
                    "R006",
                    format!(
                        "`for` can loop over a List, a Str, a Map or a Set, not {}",
                        other.type_name()
                    ),
                    at,
                );
            }
        }
        Ok(Value::Unit)
    }

    /// Finds the place that an assignment or a mutating method changes. Indices
    /// are evaluated left to right, as they are written.
    /// With `create`, the last index of an assignment may add a new map key; the
    /// returned flag is then true, and the slot holds a placeholder to overwrite.
    fn lvalue<'e, 'v>(
        &mut self,
        target: &'e Expr,
        env: &'v mut Env<'e>,
        at: Span,
        create: bool,
    ) -> R<(&'v mut Value, bool)> {
        let mut path: Vec<&Expr> = vec![];
        let mut cur = target;
        let root = loop {
            match &cur.kind {
                ExprKind::Var(n) => break n.as_str(),
                ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } => {
                    path.push(cur);
                    cur = recv;
                }
                _ => return fail("R006", "cannot change this expression", at),
            }
        };
        path.reverse();
        let mut segs = vec![];
        for p in path {
            match &p.kind {
                ExprKind::Field { name, .. } => segs.push(Seg::Field(name)),
                ExprKind::Index { index, .. } => {
                    segs.push(Seg::Index(self.eval(index, env)?, index.at));
                }
                _ => unreachable!(),
            }
        }
        let var = env.get_mut(root);
        let Some(var) = var else {
            return fail("R006", format!("unknown variable `{root}`"), at);
        };
        if !var.mutable {
            return fail_fix(
                "R006",
                format!("`{root}` is not mutable"),
                at,
                "declare it with `let mut`",
            );
        }
        navigate(&mut var.val, segs, at, create)
    }

    // ---------- expressions ----------

    fn eval<'e>(&mut self, e: &'e Expr, env: &mut Env<'e>) -> R<Value> {
        if !self.pinned.is_empty()
            && let Some((_, v)) = self.pinned.iter().rev().find(|(k, _)| *k == (e.at, e.end))
        {
            return Ok(v.clone());
        }
        match &e.kind {
            ExprKind::Unit => Ok(Value::Unit),
            // A checked program has no holes (E031); this is a second line of defense.
            ExprKind::Hole(name) => fail_fix(
                "R018",
                format!(
                    "the hole `{}` has no value: fill it before running",
                    hole_text(name)
                ),
                e.at,
                "fill the hole: `drics check` says what fits there",
            ),
            ExprKind::Tuple(items) => {
                let mut vals = Vec::with_capacity(items.len());
                for i in items {
                    vals.push(self.eval(i, env)?);
                }
                Ok(Value::Tuple(vals))
            }
            ExprKind::Int(n) => Ok(Value::Int(*n)),
            ExprKind::Float(x) => Ok(Value::Float(*x)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Str(pieces) => {
                let mut s = String::new();
                for p in pieces {
                    match p {
                        StrPiece::Lit(l) => s.push_str(l),
                        StrPiece::Expr(x) => s.push_str(&self.eval(x, env)?.show()),
                    }
                }
                Ok(Value::Str(Text::from(s)))
            }
            ExprKind::Var(name) => {
                if let Some(v) = env.get(name) {
                    return Ok(v.val.clone());
                }
                if name == "None" {
                    return Ok(Value::None);
                }
                if self.fns.contains_key(name.as_str()) {
                    return Ok(Value::Func(Func(Arc::new(FuncKind::Named(name.clone())))));
                }
                if let Some((en, v)) = self.variants.get(name.as_str())
                    && v.fields.is_empty()
                {
                    return Ok(Value::Variant(self.variant_tag(en, name), Arc::new([])));
                }
                fail("R006", format!("unknown variable `{name}`"), e.at)
            }
            ExprKind::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items {
                    out.push(self.eval(i, env)?);
                }
                Ok(Value::List(out.into()))
            }
            ExprKind::StructLit { name, fields } => {
                let Some(decl) = self.types.get(name.as_str()).copied() else {
                    return fail("R006", format!("unknown type `{name}`"), e.at);
                };
                // The fields as given, in order; of a field given twice, the last counts.
                let mut given: Vec<(&str, Option<Value>, Span)> = Vec::with_capacity(fields.len());
                for (fname, fe, _) in fields {
                    given.push((fname.as_str(), Some(self.eval(fe, env)?), fe.at));
                }
                let mut out = Vec::with_capacity(decl.fields.len());
                for (fname, fty) in &decl.fields {
                    let found = given
                        .iter_mut()
                        .rev()
                        .find(|(n, _, _)| *n == fname.as_str())
                        .and_then(|(_, v, at)| v.take().map(|v| (v, *at)));
                    let Some((v, at)) = found else {
                        return fail("R011", format!("missing field `{fname}` in `{name}`"), e.at);
                    };
                    if !self.matches_type(&v, fty) {
                        return fail(
                            "R006",
                            format!(
                                "field `{name}.{fname}` is {fty}, but got {} ({})",
                                v.type_name(),
                                v.repr()
                            ),
                            at,
                        );
                    }
                    out.push(v);
                }
                let shape = match self.shapes.get(name.as_str()) {
                    Some(shape) => shape.clone(),
                    None => Arc::new(RecordShape {
                        name: name.clone(),
                        fields: decl.fields.iter().map(|(f, _)| f.clone()).collect(),
                    }),
                };
                Ok(Value::Struct(shape, out.into()))
            }
            ExprKind::Call { name, args } => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a, env)?);
                }
                self.call_named(name, vals, e.at, env)
            }
            ExprKind::Apply { callee, args } => {
                let f = self.eval(callee, env)?;
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a, env)?);
                }
                match &f {
                    Value::Func(f) => self.call_value(f, vals, e.at),
                    other => fail(
                        "R006",
                        format!("{} is not a function", other.type_name()),
                        e.at,
                    ),
                }
            }
            ExprKind::Lambda(l) => Ok(self.make_closure(l, env)),
            ExprKind::Method {
                recv, name, args, ..
            } => {
                if args.is_empty() && name == "sum" && self.float_sums.contains(&(e.at, e.end)) {
                    let r = self.eval(recv, env)?;
                    return Ok(float_sum(self.method(&r, name, vec![], e.at)?));
                }
                if args.len() == 1 && name == "sum_by" && self.float_sums.contains(&(e.at, e.end)) {
                    let r = self.eval(recv, env)?;
                    let f = self.eval(&args[0], env)?;
                    return Ok(float_sum(self.method(&r, name, vec![f], e.at)?));
                }
                if crate::builtins::MUTATING_METHODS.contains(&name.as_str()) {
                    // Left to right: the indexes in the receiver, as in `xs[i()]`, come
                    // before the arguments, and are evaluated once (erratum E8).
                    let saved = self.pinned.len();
                    let mut indexes = vec![];
                    let mut cur = &**recv;
                    while let ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } =
                        &cur.kind
                    {
                        if let ExprKind::Index { index, .. } = &cur.kind {
                            indexes.push(&**index);
                        }
                        cur = recv;
                    }
                    let r = (|| {
                        for ix in indexes.into_iter().rev() {
                            let v = self.eval(ix, env)?;
                            self.pinned.push(((ix.at, ix.end), v));
                        }
                        let mut vals = Vec::with_capacity(args.len());
                        for a in args {
                            vals.push(self.eval(a, env)?);
                        }
                        let (slot, _) = self.lvalue(recv, env, e.at, false)?;
                        mutate(slot, name, vals, e.at)
                    })();
                    self.pinned.truncate(saved);
                    return r;
                }
                // A method on a variable or a field reads it in place, when the
                // arguments cannot change it: `s.len()` does not copy `s`.
                if self.pinned.is_empty() && place(recv, env).is_some() && args.iter().all(pure) {
                    let mut vals = Vec::with_capacity(args.len());
                    for a in args {
                        vals.push(self.eval(a, env)?);
                    }
                    if let Some(r) = place(recv, env) {
                        return self.method(r, name, vals, e.at);
                    }
                    let r = self.eval(recv, env)?;
                    return self.method(&r, name, vals, e.at);
                }
                let r = self.eval(recv, env)?;
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a, env)?);
                }
                self.method(&r, name, vals, e.at)
            }
            ExprKind::Field { recv, name, .. } => {
                if self.pinned.is_empty()
                    && let Some(v) = place(recv, env)
                {
                    return field_of(v, name, e.at);
                }
                let r = self.eval(recv, env)?;
                field_of(&r, name, e.at)
            }
            ExprKind::Index { recv, index } => {
                // `xs[i]` on a variable copies the item, not the whole list or string,
                // when the index cannot change the variable.
                if self.pinned.is_empty() && place(recv, env).is_some() && pure(index) {
                    let i = self.eval(index, env)?;
                    if let Some(r) = place(recv, env) {
                        return index_of(r, i, index.at, e.at);
                    }
                }
                let r = self.eval(recv, env)?;
                let i = self.eval(index, env)?;
                index_of(&r, i, index.at, e.at)
            }
            ExprKind::Unary { op, expr } => {
                let v = self.eval(expr, env)?;
                match (op, &v) {
                    (UnOp::Neg, Value::Int(n)) => match n.checked_neg() {
                        Some(r) => Ok(Value::Int(r)),
                        None => fail("R003", "integer overflow in negation", e.at),
                    },
                    (UnOp::Neg, Value::Float(x)) => Ok(Value::Float(-x)),
                    (UnOp::Neg, Value::Big(n)) => Ok(Value::Big(Arc::new(n.neg()))),
                    (UnOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                    (UnOp::Neg, v) => {
                        fail("R006", format!("cannot negate {}", v.type_name()), e.at)
                    }
                    (UnOp::Not, v) => fail(
                        "R006",
                        format!("`not` needs a Bool, not {}", v.type_name()),
                        e.at,
                    ),
                }
            }
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, env, e.at),
            ExprKind::Try(inner) => match self.eval(inner, env)? {
                mut v @ (Value::Ok(_) | Value::Some(_)) => match &mut v {
                    Value::Ok(x) | Value::Some(x) => Ok(std::mem::take(&mut **x)),
                    _ => unreachable!("matched as Ok or Some"),
                },
                err @ Value::Err(_) => {
                    self.try_at = e.at;
                    Err(Flow::Ret(err))
                }
                Value::None => {
                    self.try_at = e.at;
                    Err(Flow::Ret(Value::None))
                }
                other => fail(
                    "R006",
                    format!("`?` works on Result or Option, not {}", other.type_name()),
                    e.at,
                ),
            },
            ExprKind::If { cond, then, els } => match self.eval(cond, env)? {
                Value::Bool(true) => self.exec_block(then, env),
                Value::Bool(false) => match els {
                    Some(b) => self.exec_block(b, env),
                    None => Ok(Value::Unit),
                },
                other => fail(
                    "R006",
                    format!(
                        "an `if` condition must be a Bool, not {}",
                        other.type_name()
                    ),
                    cond.at,
                ),
            },
            ExprKind::Match { scrut, arms } => {
                let v = self.eval(scrut, env)?;
                self.match_value(v, arms, env, e.at)
            }
            ExprKind::Block(b) => self.exec_block(b, env),
        }
    }

    /// The arm of a `match` that `v` matches, run. `v` is dropped before the arm runs, so
    /// the arm's bindings are the only holders of what they bind, and changing them does
    /// not copy it (copy-on-write).
    fn match_value<'e>(
        &mut self,
        v: Value,
        arms: &'e [Arm],
        env: &mut Env<'e>,
        at: Span,
    ) -> R<Value> {
        for arm in arms {
            let mut binds = vec![];
            if match_pat(&arm.pat, &v, &mut binds) {
                drop(v);
                let scope = env.push_scope();
                for (k, val) in binds {
                    env.define(k, Var::new(val, false, None));
                }
                let r = match &arm.body.kind {
                    ExprKind::Block(b) => {
                        self.block_locals = Some(scope);
                        self.exec_block(b, env)
                    }
                    _ => {
                        if let Some(c) = self.coverage.as_deref_mut() {
                            c.stmt(arm.body.at);
                        }
                        self.eval(&arm.body, env)
                    }
                };
                env.pop_scope(scope);
                return r;
            }
        }
        fail("R007", format!("no `match` arm matched {}", v.repr()), at)
    }

    fn binary<'e>(
        &mut self,
        op: BinOp,
        left: &'e Expr,
        right: &'e Expr,
        env: &mut Env<'e>,
        at: Span,
    ) -> R<Value> {
        use Value::Bool;
        if matches!(op, BinOp::And | BinOp::Or) {
            let l = self.eval(left, env)?;
            let Bool(lb) = l else {
                return fail(
                    "R006",
                    format!("`{}` needs Bool values, not {}", op.symbol(), l.type_name()),
                    left.at,
                );
            };
            if (op == BinOp::And && !lb) || (op == BinOp::Or && lb) {
                return Ok(Bool(lb));
            }
            return match self.eval(right, env)? {
                Bool(rb) => Ok(Bool(rb)),
                other => fail(
                    "R006",
                    format!(
                        "`{}` needs Bool values, not {}",
                        op.symbol(),
                        other.type_name()
                    ),
                    right.at,
                ),
            };
        }
        // A variable or a field is read in place, not copied: on the left when the
        // right side cannot change it, and on the right too when it is one.
        if self.pinned.is_empty()
            && let Some(l) = place(left, env)
        {
            if let Some(r) = place(right, env) {
                return binary_values(op, l, r, at);
            }
            if let Some(r) = literal(right) {
                return binary_values(op, l, &r, at);
            }
        }
        let l = self.eval(left, env)?;
        let r = self.eval(right, env)?;
        binary_values(op, &l, &r, at)
    }

    /// `--props`: one step of the budget, taken at each call and loop iteration.
    fn spend(&mut self) -> R<()> {
        if let Some(c) = &mut self.contract_fuel {
            if *c == 0 {
                self.contract_out_of_steps = true;
                return fail("R001", "the contract ran out of steps", 0);
            }
            *c -= 1;
        }
        if let Some(f) = &mut self.fuel {
            if *f == 0 {
                return fail("R501", "ran out of steps", 0);
            }
            *f -= 1;
        }
        Ok(())
    }

    /// Where each line of the program's source starts, so call paths can name lines.
    pub fn set_source(&mut self, text: &str) {
        self.line_starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
    }

    /// The program's files, so call paths can name lines in a program of several
    /// modules (RFC 0009), where offsets run across files.
    pub fn set_source_file(&mut self, file: &crate::diag::SourceFile) {
        self.set_source(&file.text);
        if file.len() > 1 {
            self.source = Some(Box::new(file.clone()));
        }
    }

    /// The module whose code makes an effect call, for the journal (RFC 0009, 8.6):
    /// the module of the innermost named function running, or the entry module, in a
    /// program of several modules; None in a program of one file. A function literal
    /// counts as code of the named function that runs it.
    fn calling_module(&self) -> Option<String> {
        let entry = self.entry_module.as_ref()?;
        // A call made inside the standard library is the calling program's (RFC 0011, 3.4:
        // `http.send` is recorded with the module that called it, not `std.http`).
        let caller = self
            .stack
            .iter()
            .rev()
            .find(|(n, _)| !n.starts_with("std."));
        Some(match caller.and_then(|(n, _)| n.rsplit_once('.')) {
            Some((m, _)) => m.to_string(),
            None => entry.clone(),
        })
    }

    /// The running call path, as in `main → load (line 5) → read_file (line 9)`.
    fn call_path(&self, builtin: &str, at: Span) -> String {
        let line = |at: Span| match &self.source {
            Some(f) => f.line_col(at).0,
            None => self.line_starts.partition_point(|s| *s <= at).max(1),
        };
        let mut hops: Vec<crate::sandbox::Hop> = vec![crate::sandbox::Hop {
            name: self.root.clone(),
            at: 0,
        }];
        // `main` is the root and also the first call on the stack.
        let skip = usize::from(self.stack.first().is_some_and(|(n, _)| *n == self.root));
        for (n, a) in self.stack.iter().skip(skip) {
            hops.push(crate::sandbox::Hop {
                name: n.to_string(),
                at: *a,
            });
        }
        hops.push(crate::sandbox::Hop {
            name: builtin.to_string(),
            at,
        });
        crate::sandbox::show_path(&hops, line)
    }

    /// The call path of the program's own code, up to the standard function it called:
    /// `main → load (line 5) → http.get (line 9)`.
    fn program_path(&self) -> String {
        let line = |at: Span| match &self.source {
            Some(f) => f.line_col(at).0,
            None => self.line_starts.partition_point(|s| *s <= at).max(1),
        };
        let mut hops: Vec<crate::sandbox::Hop> = vec![crate::sandbox::Hop {
            name: self.root.clone(),
            at: 0,
        }];
        let skip = usize::from(self.stack.first().is_some_and(|(n, _)| *n == self.root));
        for (n, a) in self.stack.iter().skip(skip) {
            let std_fn = n.strip_prefix("std.");
            hops.push(crate::sandbox::Hop {
                name: std_fn.unwrap_or(n).to_string(),
                at: *a,
            });
            if std_fn.is_some() {
                break;
            }
        }
        crate::sandbox::show_path(&hops, line)
    }

    /// A line the interpreter itself writes to stderr: kept in `stderr_lines` when that is
    /// set, else printed.
    fn note_stderr(&mut self, line: String) {
        match &mut self.stderr_lines {
            Some(v) => v.push(line),
            None => eprintln!("{line}"),
        }
    }

    /// Prints a line of `print` or `eprint` output, and keeps it.
    fn emit(&mut self, name: &str, line: String) {
        if self.echo {
            if name == "eprint" {
                eprintln!("{line}");
            } else {
                println!("{line}");
            }
        }
        self.output.push(line);
    }

    /// Every call of an effectful built-in comes here, and only here: this is what
    /// makes the effect journal complete (`journal.rs`).
    fn effect_call(&mut self, name: &str, effect: &str, args: Vec<Value>, at: Span) -> R<Value> {
        use crate::journal::Mode;
        if name == "exit" {
            return self.exit_call(args, at);
        }
        let output = crate::journal::is_output(name);
        // The name in the trace: `fs.list` for the intrinsic `__fs_list` (RFC 0011, A).
        let call = crate::builtins::public_name(name);
        match &mut self.journal {
            Mode::Live => self.perform(name, args, at),
            Mode::Record(_) => {
                let kept = crate::journal::journal_args(name, &args);
                // What `proc.run`'s output must not show in clear (0.9.20).
                let secrets = crate::stdproc::secrets_of(name, &args);
                let result = self.perform(name, args, at)?;
                {
                    let module = self.calling_module();
                    // A secret is kept only as its SHA-256 (RFC 0011, 3.4; 0.9.16).
                    let recorded = if crate::journal::is_secret(&call) {
                        crate::journal::redact(&result)
                    } else if call == "proc.run" {
                        crate::stdproc::journal_result(&result, &secrets)
                    } else if call == "http.next" {
                        crate::stdserve::journal_next(&result)
                    } else {
                        crate::stdhttp::journal_result(&call, &result)
                    };
                    if let Mode::Record(events) = &mut self.journal {
                        events.push(crate::journal::Event {
                            call,
                            effect: effect.to_string(),
                            args: kept,
                            result: recorded,
                            module,
                        });
                    }
                }
                Ok(result)
            }
            Mode::Replay(r) => {
                let kept = crate::journal::journal_args(name, &args);
                let answer = if r.output_apart && output {
                    Ok(Value::Unit)
                } else {
                    r.answer(&call, &kept)
                };
                match answer {
                    Ok(v) if crate::journal::has_redacted(&v) => {
                        Err(self.r700("replay", &call, &kept, at))
                    }
                    Ok(v) => {
                        if output {
                            let line = kept[0].show();
                            self.emit(name, line);
                        }
                        Ok(v)
                    }
                    Err(msg) => Err(Flow::Fail(Box::new(
                        Diag::error("R016", msg, at)
                            .with_note(format!("called from: {}", self.call_path(name, at)))
                            .with_fix(
                                "if the program changed on purpose, record a new trace with `drics run <file.drc> --record <trace.json>`",
                            ),
                    ))),
                }
            }
            Mode::Fakes(f) => {
                if output {
                    return self.perform(name, args, at);
                }
                let kept = crate::journal::journal_args(name, &args);
                match f.answer(&call, &kept) {
                    // A loop's call whose answers ran out ends the loop (0.9.21).
                    None if crate::stdtcp::fakes_end(&call).is_some()
                        && f.knows(&call, &kept) =>
                    {
                        Ok(crate::stdtcp::fakes_end(&call).unwrap_or(Value::Unit))
                    }
                    Some(v) if crate::journal::has_redacted(&v) => {
                        Err(self.r700("fakes", &call, &kept, at))
                    }
                    Some(v) => Ok(v),
                    None => Err(Flow::Fail(Box::new(
                        Diag::error(
                            "R017",
                            format!(
                                "the fakes have no recorded answer for `{}`",
                                crate::journal::show_call(&call, &kept)
                            ),
                            at,
                        )
                        .with_note(format!("called from: {}", self.call_path(name, at)))
                        .with_note("with --fakes, effects are answered only from the trace, and nothing touches the outside world")
                        .with_fix("record a trace that makes this call, with `drics run <file.drc> --record <trace.json>`"),
                    ))),
                }
            }
        }
    }

    /// R700: a replay or the fakes need a result that the trace redacted (RFC 0011, 3.4 and
    /// 12; 0.9.16): a secret, which a trace never keeps in clear.
    fn r700(&self, by: &str, call: &str, args: &[Value], at: Span) -> Flow {
        let (what, fix) = if by == "replay" {
            (
                "the replay needs",
                "test the code that makes the secret with `drics test`, where `Random` is seeded",
            )
        } else {
            (
                "the fakes need",
                "run this test without --fakes: `drics test` seeds `Random` itself",
            )
        };
        Flow::Fail(Box::new(
            Diag::error(
                "R700",
                format!(
                    "{what} a value the trace redacted: `{}`",
                    crate::journal::show_call(call, args)
                ),
                at,
            )
            .with_note(format!("called from: {}", self.call_path(call, at)))
            .with_note(if call.starts_with("http.") {
                "a trace keeps the values of credential headers (`authorization`, `cookie`, `set-cookie`) only as their SHA-256, never in clear"
            } else if call.starts_with("proc.") {
                "a trace keeps output that holds a secret of the command (a value of `secret`, or of an `env` variable named like `*_KEY` or `*_TOKEN`) only as its SHA-256, never in clear"
            } else {
                "a trace keeps a secret (`random.token`, `crypto.password_hash`) only as its SHA-256, never in clear"
            })
            .with_fix(if call == "http.next" {
                "record the session with requests that carry no credentials, or test the handler by calling it with a request you build"
            } else if call.starts_with("http.") {
                "record the trace against a response that sets no cookie, or answer the call in a test from such a trace with `--fakes`"
            } else if call.starts_with("proc.") {
                "record the trace with a program that does not print the secret, or with a stand-in secret for the test"
            } else {
                fix
            }),
        ))
    }

    /// `exit(code)`: checks the status, records it as the run's last event or checks it
    /// against the trace, and ends the run (`Flow::Exit`) after the output is flushed.
    fn exit_call(&mut self, args: Vec<Value>, at: Span) -> R<Value> {
        use crate::journal::Mode;
        let code = match args.first() {
            Some(Value::Int(n)) if (0..=255).contains(n) => *n as i32,
            Some(Value::Int(n)) => {
                return fail_fix(
                    "R006",
                    format!("`exit` needs a status from 0 to 255, not {n}"),
                    at,
                    "use 0 for success and 1 for a failure",
                );
            }
            other => {
                return fail(
                    "R006",
                    format!(
                        "`exit` needs an Int, not {}",
                        other.map_or("nothing".to_string(), |v| v.type_name())
                    ),
                    at,
                );
            }
        };
        let module = self.calling_module();
        match &mut self.journal {
            Mode::Live | Mode::Fakes(_) => {}
            Mode::Record(events) => events.push(crate::journal::Event {
                call: "exit".into(),
                effect: "Io".into(),
                args: args.clone(),
                result: Value::Unit,
                module,
            }),
            Mode::Replay(r) => {
                if let Err(msg) = r.answer("exit", &args) {
                    return Err(Flow::Fail(Box::new(
                        Diag::error("R016", msg, at)
                            .with_note(format!("called from: {}", self.call_path("exit", at)))
                            .with_fix(
                                "if the program changed on purpose, record a new trace with `drics run <file.drc> --record <trace.json>`",
                            ),
                    )));
                }
            }
        }
        self.exit_at = at;
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
        Err(Flow::Exit(code))
    }

    /// Where `fs.temp_dir` makes its directories: `TMPDIR` only when the run may read it
    /// (`stdfs::temp_base`).
    fn temp_base(&self) -> std::path::PathBuf {
        crate::stdfs::temp_base(self.grants.as_ref().is_none_or(|g| g.allows_env("TMPDIR")))
    }

    /// `http.send` and `http.send_all` for real (RFC 0011, 7.1): `stdhttp.rs`. A refusal of the
    /// sandbox or of a safety rule stops the run with its code; anything else is a value.
    fn http(&mut self, name: &str, args: &[Value], at: Span) -> R<Value> {
        use crate::stdhttp::{Client, Failure};
        let shown = crate::builtins::public_name(name);
        let client = Client::system(self.grants.as_ref());
        let one = |r: Result<crate::stdhttp::Response, Failure>| match r {
            Ok(r) => Ok(crate::stdhttp::response_value(Ok(r))),
            Err(Failure::Err(e)) => Ok(crate::stdhttp::response_value(Err(e))),
            Err(Failure::Stop {
                code,
                msg,
                note,
                fix,
            }) => Err((code, msg, note, fix)),
        };
        let result = if name == "__http_send" {
            match crate::stdhttp::request_of(args) {
                Some(req) => one(client.send(&req)),
                None => {
                    return fail(
                        "R006",
                        format!("`{shown}` got arguments of other types than its signature's"),
                        at,
                    );
                }
            }
        } else {
            match crate::stdhttp::requests_of(args) {
                Some(reqs) => client
                    .send_all(&reqs)
                    .into_iter()
                    .map(one)
                    .collect::<Result<Vec<_>, _>>()
                    .map(|vs| Value::List(vs.into())),
                None => {
                    return fail(
                        "R006",
                        format!("`{shown}` got arguments of other types than its signature's"),
                        at,
                    );
                }
            }
        };
        match result {
            Ok(v) => Ok(v),
            Err((code, msg, note, fix)) => {
                let mut d = Diag::error(code, msg, at);
                if let Some(n) = note {
                    d = d.with_note(n);
                }
                Err(Flow::Fail(Box::new(
                    d.with_note(format!("called from: {}", self.program_path()))
                        .with_fix(fix),
                )))
            }
        }
    }

    /// A refusal of the sandbox or of a safety rule, as the diagnostic that stops the run.
    fn stop_of(&self, f: crate::stdhttp::Failure, at: Span) -> Flow {
        match f {
            crate::stdhttp::Failure::Err(msg) => Flow::Fail(Box::new(Diag::error("R006", msg, at))),
            crate::stdhttp::Failure::Stop {
                code,
                msg,
                note,
                fix,
            } => {
                let mut d = Diag::error(code, msg, at);
                if let Some(n) = note {
                    d = d.with_note(n);
                }
                Flow::Fail(Box::new(
                    d.with_note(format!("called from: {}", self.program_path()))
                        .with_fix(fix),
                ))
            }
        }
    }

    /// A new handle's number.
    fn next_handle(&mut self) -> i64 {
        self.handles += 1;
        self.handles
    }

    /// The server of `std.http` and the calls of `std.tcp` for real (RFC 0011, 7.3 and 7.4;
    /// 0.9.21): `stdserve.rs` and `stdtcp.rs`. A refusal of the sandbox or of a safety rule
    /// stops the run with its code; anything else is a value.
    fn net(&mut self, name: &str, args: &[Value], at: Span) -> R<Value> {
        use crate::stdtcp::{self as tcp, Handle, Resource};
        let shown = crate::builtins::public_name(name);
        let bad = || {
            fail(
                "R006",
                format!("`{shown}` got arguments of other types than its signature's"),
                at,
            )
        };
        let int = |i: usize| match args.get(i) {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        };
        let ok = |v: Value| Ok(Value::Ok(Box::new(v)));
        let err = |e: String| Ok(Value::Err(Box::new(Value::Str(Text::from(e)))));
        match name {
            "__http_listen" | "__tcp_listen" => {
                let Some(Value::Str(addr)) = args.first() else {
                    return bad();
                };
                let call = if name == "__tcp_listen" {
                    "tcp.listen"
                } else {
                    "http.serve"
                };
                let a = match tcp::check_listen(call, addr.as_str(), self.grants.as_ref()) {
                    Ok(a) => a,
                    Err(crate::stdhttp::Failure::Err(e)) => return err(e),
                    Err(f) => return Err(self.stop_of(f, at)),
                };
                let made = if name == "__tcp_listen" {
                    tcp::bind(a).map(|l| ("tcp.Listener", Resource::Listener(l), String::new()))
                } else {
                    let ints: Option<Vec<i64>> = (1..11).map(int).collect();
                    let Some(ints) = ints else {
                        return bad();
                    };
                    match crate::stdserve::Limits::from_ints(&ints) {
                        Err(e) => Err(e),
                        Ok(limits) => crate::stdserve::Server::start(a, limits).map(|s| {
                            let local = tcp::local_text_of(s.local);
                            ("http.Server", Resource::Server(Box::new(s)), local)
                        }),
                    }
                };
                match made {
                    Err(e) => err(e),
                    Ok((kind, res, local)) => {
                        let id = self.next_handle();
                        if kind == "http.Server" {
                            // Where to reach it, which matters when the port was 0. This is
                            // not the program's output, and not in the trace.
                            self.note_stderr(format!("http.serve: listening on http://{local}"));
                        }
                        Ok(tcp::handle_result(Handle::live(kind, id, res)))
                    }
                }
            }
            "__http_next" => {
                let Some(h) = tcp::handle_arg(args) else {
                    return bad();
                };
                let r = h.with(|r| match r {
                    Resource::Server(s) => Ok(s.next_request()),
                    _ => Err("http.serve needs a server".into()),
                });
                match r {
                    Ok(n) => Ok(crate::stdserve::next_value(n)),
                    Err(e) => err(e),
                }
            }
            "__http_reply" => {
                let (Some(h), Some(id), Some(status), Some(headers), Some(Value::Bytes(body))) = (
                    tcp::handle_arg(args),
                    int(1),
                    int(2),
                    args.get(3).and_then(crate::stdserve::pairs_of),
                    args.get(4),
                ) else {
                    return bad();
                };
                let r = h.with(|r| match r {
                    Resource::Server(s) => s.reply(id, status, &headers, body),
                    _ => Err("http.serve needs a server".into()),
                });
                match r {
                    Ok(()) => ok(Value::Unit),
                    Err(e) => {
                        // The client got a 500; the reason goes to stderr and the trace.
                        self.note_stderr(format!("warning: {e}; the client was sent 500 instead"));
                        err(e)
                    }
                }
            }
            "__tcp_connect" => {
                let (Some(Value::Str(host)), Some(port), Some(Value::Bool(tls)), Some(ms)) =
                    (args.first(), int(1), args.get(2), int(3))
                else {
                    return bad();
                };
                match tcp::connect(host.as_str(), port, *tls, ms, self.grants.as_ref()) {
                    Ok(c) => {
                        let id = self.next_handle();
                        Ok(tcp::handle_result(Handle::live(
                            "tcp.Conn",
                            id,
                            Resource::Conn(Box::new(c)),
                        )))
                    }
                    Err(crate::stdhttp::Failure::Err(e)) => err(e),
                    Err(f) => Err(self.stop_of(f, at)),
                }
            }
            "__tcp_accept" => {
                let (Some(h), Some(ms)) = (tcp::handle_arg(args), int(1)) else {
                    return bad();
                };
                match tcp::accept(h, ms) {
                    Ok(c) => {
                        let id = self.next_handle();
                        Ok(tcp::handle_result(Handle::live(
                            "tcp.Conn",
                            id,
                            Resource::Conn(Box::new(c)),
                        )))
                    }
                    Err(e) => err(e),
                }
            }
            "__tcp_read" => match (tcp::handle_arg(args), int(1), int(2)) {
                (Some(h), Some(max), Some(ms)) => Ok(tcp::read(h, max, ms)),
                _ => bad(),
            },
            "__tcp_write" => match (tcp::handle_arg(args), args.get(1), int(2)) {
                (Some(h), Some(Value::Bytes(b)), Some(ms)) => Ok(tcp::write(h, b, ms)),
                _ => bad(),
            },
            "__tcp_close" => match tcp::handle_arg(args) {
                Some(h) => {
                    h.close();
                    Ok(Value::Unit)
                }
                None => bad(),
            },
            "__tcp_local_addr" => match tcp::handle_arg(args) {
                Some(h) => Ok(tcp::local_addr(h)),
                None => bad(),
            },
            _ => bad(),
        }
    }

    /// `proc.run` for real (RFC 0011, 8; 0.9.20): `stdproc.rs`. A refusal stops the run with
    /// its code; a program that could not start is an `Err`, and any exit an `Ok`.
    fn proc_run(&mut self, args: &[Value], at: Span) -> R<Value> {
        let Some(c) = crate::stdproc::command_of(args) else {
            return fail(
                "R006",
                "`proc.run` got arguments of other types than its signature's",
                at,
            );
        };
        match crate::stdproc::run(&c, self.grants.as_ref()) {
            Ok(o) => Ok(crate::stdproc::output_value(Ok(o))),
            Err(crate::stdhttp::Failure::Err(e)) => Ok(crate::stdproc::output_value(Err(e))),
            Err(f) => Err(self.stop_of(f, at)),
        }
    }

    /// Performs an effectful built-in for real.
    fn perform(&mut self, name: &str, args: Vec<Value>, at: Span) -> R<Value> {
        use Value::{Int, Str, Unit};
        if name == "__fs_temp_dir" {
            return Ok(crate::stdfs::temp_dir(&self.temp_base()));
        }
        if name == "__http_send" || name == "__http_send_all" {
            return self.http(name, &args, at);
        }
        if name == "__proc_run" {
            return self.proc_run(&args, at);
        }
        if name.starts_with("__tcp_") || name.starts_with("__http_") {
            return self.net(name, &args, at);
        }
        if name.starts_with("__fs_") {
            return match crate::stdfs::call(name, args) {
                Ok(v) => Ok(v),
                Err(m) => fail("R006", m, at),
            };
        }
        // A secret (`random.token`, the salt of `crypto.password_hash`) is never seeded,
        // outside `drics test` (0.9.16): under `--seed` it says so at each call.
        if matches!(name, "__random_token" | "__crypto_password_hash")
            && self.warn_seeded
            && let Some(seed) = self.random.seed()
        {
            let call = crate::builtins::public_name(name);
            if self.seed_secrets {
                self.note_stderr(format!(
                    "{call}: Random is seeded (--seed {seed}): not for secrets"
                ));
            } else {
                self.note_stderr(format!(
                    "{call}: drawn from the operating system, not from --seed {seed}: a secret is never seeded"
                ));
            }
        }
        if name.starts_with("__random_") {
            return match crate::stdrandom::call(name, &args, &mut self.random, self.seed_secrets) {
                Ok(v) => Ok(v),
                Err(m) => fail("R006", m, at),
            };
        }
        if name == "__crypto_password_hash" {
            let salt = crate::stdrandom::secret_bytes(
                &mut self.random,
                crate::stdcrypto::SALT_BYTES,
                self.seed_secrets,
            );
            let hashed = match (args.first(), salt) {
                (Some(Str(p)), Ok(salt)) => crate::stdcrypto::password_hash(p.as_str(), &salt),
                (_, Err(m)) => Err(m),
                (other, _) => Err(format!(
                    "`crypto.password_hash` needs a Str, not {}",
                    other.map_or("nothing".to_string(), |v| v.type_name())
                )),
            };
            return match hashed {
                Ok(h) => Ok(Str(Text::from(h))),
                Err(m) => fail("R006", m, at),
            };
        }
        let mut a = args.into_iter();
        let mut next = || a.next().unwrap_or(Unit);
        match name {
            "eprint" | "print" => {
                let line = next().show();
                self.emit(name, line);
                Ok(Unit)
            }
            "read_file" => match &next() {
                Str(p) => Ok(match std::fs::read_to_string(p) {
                    Ok(s) => Value::Ok(Box::new(Str(Text::from(s)))),
                    Err(e) => Value::Err(Box::new(Str(Text::from(format!("{p}: {e}"))))),
                }),
                v => fail(
                    "R006",
                    format!("`read_file` needs a Str path, not {}", v.type_name()),
                    at,
                ),
            },
            "write_file" => match (&next(), &next()) {
                (Str(p), Str(t)) => Ok(match std::fs::write(p, t) {
                    Ok(()) => Value::Ok(Box::new(Unit)),
                    Err(e) => Value::Err(Box::new(Str(Text::from(format!("{p}: {e}"))))),
                }),
                _ => fail("R006", "`write_file` needs a Str path and Str text", at),
            },
            "now_ms" => Ok(Int(self.now_ns().div_euclid(1_000_000))),
            "__time_now" => Ok(Int(self.now_ns())),
            "__time_monotonic" => Ok(Int(match &self.clock {
                Some(c) => c.elapsed_ns,
                None => i64::try_from(process_start().elapsed().as_nanos()).unwrap_or(i64::MAX),
            })),
            "__time_sleep" => match next() {
                Int(ns) => {
                    let ns = ns.max(0);
                    match &mut self.clock {
                        Some(c) => c.elapsed_ns = c.elapsed_ns.saturating_add(ns),
                        None => std::thread::sleep(std::time::Duration::from_nanos(ns as u64)),
                    }
                    Ok(Unit)
                }
                v => fail(
                    "R006",
                    format!("`time.sleep` needs an Int, not {}", v.type_name()),
                    at,
                ),
            },
            "__time_local_zone" => Ok(Str(Text::from(crate::stdtime::local_zone()))),
            "env_var" => match &next() {
                Str(n) => Ok(match std::env::var(n) {
                    Ok(v) => Value::Some(Box::new(Str(Text::from(v)))),
                    Err(_) => Value::None,
                }),
                v => fail(
                    "R006",
                    format!("`env_var` needs a Str, not {}", v.type_name()),
                    at,
                ),
            },
            "args" => Ok(Value::List(
                self.args
                    .iter()
                    .map(|a| Str(Text::from(a.clone())))
                    .collect::<Vec<_>>()
                    .into(),
            )),
            // Every variable whose name and value are valid Unicode; under `Env:KEY`
            // grants, only the granted keys.
            "env_vars" => {
                let mut entries = vec![];
                for (k, v) in std::env::vars_os() {
                    let (Some(k), Some(v)) = (k.to_str(), v.to_str()) else {
                        continue;
                    };
                    if self.grants.as_ref().is_some_and(|g| !g.allows_env(k)) {
                        continue;
                    }
                    entries.push((
                        Str(Text::from(k.to_string())),
                        Str(Text::from(v.to_string())),
                    ));
                }
                Ok(Value::Map(Arc::new(MapItems::from_entries(entries))))
            }
            "cwd" => Ok(Str(Text::from(
                std::env::current_dir()
                    .map(|d| d.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ))),
            "read_line" => {
                if !self.real_stdin {
                    return Ok(Value::None);
                }
                use std::io::BufRead as _;
                let mut buf = vec![];
                match std::io::stdin().lock().read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => Ok(Value::None),
                    Ok(_) => {
                        if buf.ends_with(b"\n") {
                            buf.pop();
                            if buf.ends_with(b"\r") {
                                buf.pop();
                            }
                        }
                        let line = String::from_utf8_lossy(&buf).into_owned();
                        Ok(Value::Some(Box::new(Str(Text::from(line)))))
                    }
                }
            }
            "read_stdin" => {
                if !self.real_stdin {
                    return Ok(Value::Ok(Box::new(Str(Text::from(String::new())))));
                }
                use std::io::Read as _;
                let mut buf = vec![];
                Ok(match std::io::stdin().lock().read_to_end(&mut buf) {
                    Ok(_) => match String::from_utf8(buf) {
                        Ok(t) => Value::Ok(Box::new(Str(Text::from(t)))),
                        Err(e) => Value::Err(Box::new(Str(Text::from(format!(
                            "standard input: invalid UTF-8 at byte {}",
                            e.utf8_error().valid_up_to()
                        ))))),
                    },
                    Err(e) => Value::Err(Box::new(Str(Text::from(format!("standard input: {e}"))))),
                })
            }
            _ => fail("R006", format!("unknown function `{name}`"), at),
        }
    }

    /// Where the program called into the standard library, for an error that an intrinsic
    /// finds deep inside it: the call of the outermost `std.` function on the stack.
    fn program_call_site(&self, at: Span) -> Span {
        let mut site = at;
        for (name, call_at) in self.stack.iter().rev() {
            if !name.starts_with("std.") {
                break;
            }
            site = *call_at;
        }
        site
    }

    /// Keeps the Drics call stack in `d` (0.9.25), if it has none yet: called by the
    /// innermost call a failure leaves, before its frame is popped, so `self.stack` still
    /// holds every call. `top` is a frame that has been popped already, for `ensures`,
    /// which is checked after the call's frame is gone but fails inside the function.
    fn keep_stack(&self, d: &mut Diag, top: Option<(&'p str, Span)>) {
        if d.stack().is_some() {
            return;
        }
        let mut n = self.stack.len();
        let entry = |k: usize| -> (&str, Span) {
            match (k == self.stack.len(), top) {
                (true, Some(t)) => t,
                _ => self.stack[k],
            }
        };
        if top.is_some() {
            n += 1;
        }
        // An intrinsic's failure is reported where the program called the standard
        // function that wraps it (`program_call_site`): the frames of `std` above that
        // place are left out, as the location leaves them out.
        let mut first_std = n;
        while first_std > 0 && entry(first_std - 1).0.starts_with("std.") {
            first_std -= 1;
        }
        if first_std < n && first_std > 0 && entry(first_std).1 == d.at {
            n = first_std;
        }
        // `drics test`: the test is the outermost frame. (`main` is on the stack itself.)
        let root = n == 0 || (entry(0).0 != self.root && !self.root.starts_with("--"));
        let raw = (0..n + usize::from(root)).map(|i| {
            // Frame i from the innermost: entry n-1-i, at the failure or at the call of
            // the frame inside it.
            let at = if i == 0 { d.at } else { entry(n - i).1 };
            let name = if i < n {
                entry(n - 1 - i).0
            } else {
                self.root.as_str()
            };
            (name, at)
        });
        // The standard library's own frames are folded into the one the program called,
        // at the place of the innermost: how `std` is written (or its Rust fast paths)
        // does not change the stack a program shows.
        let mut frames: Vec<(String, usize)> = vec![];
        let mut total = 0;
        let mut open: Option<usize> = None;
        for (name, at) in raw {
            if name.starts_with("std.")
                && let Some(k) = open
            {
                if k < frames.len() {
                    frames[k].0 = name.to_string();
                }
                continue;
            }
            open = name.starts_with("std.").then_some(total);
            if frames.len() < crate::diag::STACK_SHOWN {
                frames.push((name.to_string(), at));
            }
            total += 1;
        }
        let more = total - frames.len();
        d.set_stack(crate::diag::Stack { frames, more });
    }

    /// `keep_stack` on the failure in `r`, if it is one.
    fn keep_stack_of<T>(&self, r: &mut R<T>, top: Option<(&'p str, Span)>) {
        if let Err(Flow::Fail(d)) = r {
            self.keep_stack(d, top);
        }
    }

    /// Now, in nanoseconds since 1970: the fake clock of `--clock`, or the system's.
    fn now_ns(&self) -> i64 {
        match &self.clock {
            Some(c) => c.start_ns.saturating_add(c.elapsed_ns),
            None => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
                .unwrap_or(0),
        }
    }

    fn call_builtin(&mut self, name: &str, args: Vec<Value>, at: Span) -> R<Value> {
        use Value::{Float, Int, List, Str, Unit};
        if let Some(eff) = crate::builtins::function(name).and_then(|b| b.effect) {
            // An intrinsic of the standard library is reported where the program called
            // the standard function that wraps it (`fs.list`), not inside `std/fs.drc`.
            let at = if crate::builtins::is_intrinsic(name) {
                self.program_call_site(self.stack.last().map_or(at, |(_, a)| *a))
            } else {
                at
            };
            self.allow(
                eff,
                || format!("`{}`", crate::builtins::public_name(name)),
                at,
            )?;
            if eff == "Net"
                && self.deny_net
                && !matches!(
                    self.journal,
                    crate::journal::Mode::Fakes(_) | crate::journal::Mode::Replay(_)
                )
            {
                return fail_fix(
                    "R015",
                    format!(
                        "`{}` was denied: `drics test` does not grant `Net` unless `--allow` grants it or `--fakes` answers it",
                        crate::builtins::public_name(name)
                    ),
                    at,
                    "grant the hosts with `--allow Net:HOST:PORT`, or answer the calls from a trace with `--fakes <trace.json>`",
                );
            }
            if eff == "Proc"
                && self.deny_proc
                && !matches!(
                    self.journal,
                    crate::journal::Mode::Fakes(_) | crate::journal::Mode::Replay(_)
                )
            {
                return fail_fix(
                    "R015",
                    format!(
                        "`{}` was denied: `drics test` does not grant `Proc` unless `--allow` grants it or `--fakes` answers it",
                        crate::builtins::public_name(name)
                    ),
                    at,
                    "grant the programs with `--allow Proc:PROGRAM`, or answer the calls from a trace with `--fakes <trace.json>`",
                );
            }
            self.granted(name, eff, &args, at)?;
            return self.effect_call(name, eff, args, at);
        }
        // `std.url`'s parser (RFC 0011, 7.2; 0.9.19): pure, in `stdurl.rs`.
        if name == "__url_parse" {
            return match crate::stdurl::call(name, &args) {
                Some(v) => Ok(v),
                None => fail(
                    "R006",
                    format!("`{name}` got arguments of other types than its signature's"),
                    at,
                ),
            };
        }
        // The pure halves of `std.time` and `std.random` (0.9.14): `stdtime.rs`, `stdrandom.rs`.
        if name.starts_with("__time_") || name.starts_with("__random_") {
            let r = if name.starts_with("__time_") {
                crate::stdtime::call(name, &args)
            } else {
                crate::stdrandom::call_pure(name, &args)
            };
            return match r {
                Some(Ok(v)) => Ok(v),
                Some(Err(m)) => fail("R006", m, self.program_call_site(at)),
                None => fail(
                    "R006",
                    format!("`{name}` got arguments of other types than its signature's"),
                    at,
                ),
            };
        }
        // `std.hash` and `std.crypto` (RFC 0011, 9.5; 0.9.16): pure, in `stdcrypto.rs`.
        if name.starts_with("__hash_") || name.starts_with("__crypto_") {
            return match crate::stdcrypto::call_pure(name, &args) {
                Some(v) => Ok(v),
                None => fail(
                    "R006",
                    format!("`{name}` got arguments of other types than its signature's"),
                    at,
                ),
            };
        }
        // `std.regex` (RFC 0011, 5): pure, in `stdregex.rs`.
        if name.starts_with("__regex_") {
            return match crate::stdregex::call(name, &args) {
                Some(v) => Ok(v),
                None => fail(
                    "R006",
                    format!("`{name}` got arguments of other types than its signature's"),
                    at,
                ),
            };
        }
        let mut a = args.into_iter();
        let mut next = || a.next().unwrap_or(Unit);
        match name {
            "Ok" => Ok(Value::Ok(Box::new(next()))),
            "Err" => Ok(Value::Err(Box::new(next()))),
            "Some" => Ok(Value::Some(Box::new(next()))),
            "Map" => Ok(Value::Map(Arc::new(MapItems::default()))),
            crate::types::HASHMAP => Ok(Value::HMap(Arc::new(HashItems::default()))),
            "Heap" => Ok(Value::Heap(Arc::new(HeapItems::default()))),
            "Set" => Ok(Value::Set(Arc::new(SetItems::default()))),
            "Bytes.from_list" => match &next() {
                List(xs) => {
                    let mut out = Vec::with_capacity(xs.len());
                    for x in xs.iter() {
                        match x {
                            Int(n) if (0..=255).contains(n) => out.push(*n as u8),
                            other => {
                                return fail(
                                    "R006",
                                    format!(
                                        "`Bytes.from_list` needs Ints from 0 to 255, not {}",
                                        other.repr()
                                    ),
                                    at,
                                );
                            }
                        }
                    }
                    Ok(Value::Bytes(out.into()))
                }
                v => fail(
                    "R006",
                    format!("`Bytes.from_list` needs a List<Int>, not {}", v.type_name()),
                    at,
                ),
            },
            "big" => match next() {
                Int(n) => Ok(Value::Big(Arc::new(crate::bigint::BigInt::from_i64(n)))),
                v => fail(
                    "R006",
                    format!("`big` needs an Int, not {}", v.type_name()),
                    at,
                ),
            },
            // `json.encode` of a NaN or an infinity (RFC 0011, 4.3): the message is std.json's.
            "__r701" => match &next() {
                Str(m) => fail_fix(
                    "R701",
                    m.as_str().to_string(),
                    at,
                    "check the value before encoding it",
                ),
                v => fail(
                    "R006",
                    format!("`__r701` needs a Str, not {}", v.type_name()),
                    at,
                ),
            },
            // The fast path of `std.json` (0.9.13), the Drics reference's results exactly.
            "__json_parse" => match &next() {
                Str(t) => Ok(crate::stdjson::parse(t.as_str())),
                v => fail(
                    "R006",
                    format!("`__json_parse` needs a Str, not {}", v.type_name()),
                    at,
                ),
            },
            "__json_write" => match (next(), next()) {
                (v, Int(step)) => Ok(match crate::stdjson::write(&v, step) {
                    Some(s) => Value::Some(Box::new(Str(Text::from(s)))),
                    None => Value::None,
                }),
                _ => fail("R006", "`__json_write` needs a json.Value and an Int", at),
            },
            "from_code" => match next() {
                Int(n) => match crate::text::from_code(n) {
                    Some(c) => Ok(Str(Text::from(c))),
                    None => fail("R006", crate::text::not_a_code_point(n), at),
                },
                v => fail(
                    "R006",
                    format!("`from_code` needs an Int, not {}", v.type_name()),
                    at,
                ),
            },
            "range" => match (next(), next()) {
                (Int(s), Int(e)) => {
                    if e.saturating_sub(s) > MAX_RANGE {
                        return fail(
                            "R010",
                            format!(
                                "range({s}, {e}) is larger than the limit of {MAX_RANGE} items"
                            ),
                            at,
                        );
                    }
                    Ok(List((s..e).map(Int).collect::<Vec<_>>().into()))
                }
                _ => fail("R006", "`range` needs two Ints", at),
            },
            "min" | "max" => {
                let (x, y) = (next(), next());
                // `min` and `max` take any two `Ord` values of one type (RFC 0001).
                let pick_first = match (&x, &y) {
                    (Int(p), Int(q)) => (p <= q) == (name == "min"),
                    (Float(p), Float(q)) => (p <= q) == (name == "min"),
                    _ => match compare(&x, &y) {
                        Some(o) => (o != Ordering::Greater) == (name == "min"),
                        None => {
                            return fail(
                                "R006",
                                format!("`{name}` needs two values of one `Ord` type"),
                                at,
                            );
                        }
                    },
                };
                Ok(if pick_first { x } else { y })
            }
            _ => fail("R006", format!("unknown function `{name}`"), at),
        }
    }

    /// The 0.9.10 list methods that take a function (RFC 0011, 9.3): `flat_map`,
    /// `filter_map`, `group_by` and `sum_by`. None for the other methods.
    fn list_fn_method(
        &mut self,
        items: &Arc<Vec<Value>>,
        name: &str,
        f: &Value,
        at: Span,
    ) -> R<Option<Value>> {
        if !matches!(name, "flat_map" | "filter_map" | "group_by" | "sum_by") {
            return Ok(None);
        }
        let Value::Func(f) = f else {
            return fail(
                "R006",
                format!("`.{name}()` needs a function, not {}", f.type_name()),
                at,
            );
        };
        let wrong = |what: &str, got: &Value| {
            fail(
                "R006",
                format!(
                    "the function given to `.{name}()` must return {what}, not {}",
                    got.type_name()
                ),
                at,
            )
        };
        Ok(Some(match name {
            "flat_map" => {
                let mut out = vec![];
                for v in items.iter() {
                    match &self.call_value(f, vec![v.clone()], at)? {
                        Value::List(xs) => out.extend(xs.iter().cloned()),
                        other => return wrong("a List", other),
                    }
                }
                Value::List(out.into())
            }
            "filter_map" => {
                let mut out = vec![];
                for v in items.iter() {
                    match &mut self.call_value(f, vec![v.clone()], at)? {
                        Value::Some(x) => out.push(std::mem::take(&mut **x)),
                        Value::None => {}
                        other => return wrong("an Option", other),
                    }
                }
                Value::List(out.into())
            }
            "group_by" => {
                let mut groups = MapItems::default();
                for v in items.iter() {
                    let k = self.call_value(f, vec![v.clone()], at)?;
                    map_key_check(&groups, &k, at)?;
                    match groups.0.get_mut(&MapKey(k.clone())) {
                        Option::Some(Value::List(xs)) => {
                            rcstats::make_mut(xs, rcstats::K_LIST).push(v.clone())
                        }
                        _ => groups.insert(k, Value::List(vec![v.clone()].into())),
                    }
                }
                Value::Map(Arc::new(groups))
            }
            _ => {
                // sum_by: the sum of what the function gives, Ints or Floats.
                let mut int_total: Option<i64> = None;
                let mut float_total: Option<f64> = None;
                for v in items.iter() {
                    match self.call_value(f, vec![v.clone()], at)? {
                        Value::Int(n) if float_total.is_none() => {
                            match int_total.unwrap_or(0).checked_add(n) {
                                Option::Some(t) => int_total = Some(t),
                                Option::None => {
                                    return fail("R003", "integer overflow in sum_by", at);
                                }
                            }
                        }
                        Value::Float(x) if int_total.is_none() => {
                            float_total = Some(float_total.unwrap_or(0.0) + x)
                        }
                        other => return wrong("Ints or Floats, all of one type", &other),
                    }
                }
                match float_total {
                    Option::Some(x) => Value::Float(x),
                    // An empty list sums to 0; the checker knows whether that is 0.0.
                    Option::None => Value::Int(int_total.unwrap_or(0)),
                }
            }
        }))
    }

    /// Calls `f` on one value and requires a Bool back.
    fn predicate(&mut self, f: &Func, v: Value, name: &str, at: Span) -> R<bool> {
        match self.call_value(f, vec![v], at)? {
            Value::Bool(b) => Ok(b),
            other => fail(
                "R006",
                format!(
                    "the function given to `.{name}()` must return a Bool, not {}",
                    other.type_name()
                ),
                at,
            ),
        }
    }

    fn method(&mut self, recv: &Value, name: &str, args: Vec<Value>, at: Span) -> R<Value> {
        use Value::*;
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Unit);
        let int_arg = |i: usize, what: &str| -> R<i64> {
            match arg(i) {
                Int(n) => std::result::Result::Ok(n),
                v => fail(
                    "R006",
                    format!("`.{name}()` needs an Int {what}, not {}", v.type_name()),
                    at,
                ),
            }
        };
        let str_arg = |i: usize| -> R<String> {
            match &arg(i) {
                Str(s) => std::result::Result::Ok(s.as_str().to_string()),
                v => fail(
                    "R006",
                    format!("`.{name}()` needs a Str, not {}", v.type_name()),
                    at,
                ),
            }
        };
        // `Option` and `Result` methods that take a function.
        if matches!(recv, Ok(_) | Err(_) | Some(_) | None)
            && matches!(name, "map" | "map_err" | "and_then" | "or_else")
        {
            let first = arg(0);
            let Func(f) = &first else {
                return fail(
                    "R006",
                    format!("`.{name}()` needs a function, not {}", arg(0).type_name()),
                    at,
                );
            };
            let call = |me: &mut Self, v: &Value| me.call_value(f, vec![v.clone()], at);
            return match (name, recv) {
                ("or_else", None) => match self.call_value(f, vec![], at)? {
                    r @ (Some(_) | None) => std::result::Result::Ok(r),
                    r => fail(
                        "R006",
                        format!(
                            "the function given to `.or_else()` must return Option, not {}",
                            r.type_name()
                        ),
                        at,
                    ),
                },
                ("or_else", Ok(_) | Err(_)) => {
                    fail("R006", "Result has no method `.or_else()`".to_string(), at)
                }
                ("map", Ok(v)) => std::result::Result::Ok(Ok(Box::new(call(self, v)?))),
                ("map", Some(v)) => std::result::Result::Ok(Some(Box::new(call(self, v)?))),
                ("map_err", Err(v)) => std::result::Result::Ok(Err(Box::new(call(self, v)?))),
                ("and_then", Ok(v) | Some(v)) => {
                    let r = call(self, v)?;
                    if std::mem::discriminant(&r) != std::mem::discriminant(recv)
                        && !matches!((recv, &r), (Ok(_), Err(_)) | (Some(_), None))
                    {
                        return fail(
                            "R006",
                            format!(
                                "the function given to `.and_then()` must return {}, not {}",
                                recv.type_name(),
                                r.type_name()
                            ),
                            at,
                        );
                    }
                    std::result::Result::Ok(r)
                }
                ("map_err", Some(_) | None) => {
                    fail("R006", "Option has no method `.map_err()`".to_string(), at)
                }
                _ => std::result::Result::Ok(recv.clone()),
            };
        }
        // Methods that take a function.
        if crate::builtins::FN_METHODS.iter().any(|(m, _)| *m == name) {
            let whole = recv.clone();
            let List(items) = &whole else {
                return fail(
                    "R006",
                    format!("{} has no method `.{name}()`", recv.type_name()),
                    at,
                );
            };
            // The list is read in place; each item is copied as it is passed on.
            let fi = if name == "fold" { 1 } else { 0 };
            if let Option::Some(r) = self.list_fn_method(items, name, &arg(fi), at)? {
                return std::result::Result::Ok(r);
            }
            let fa = arg(fi);
            let Func(f) = &fa else {
                return fail(
                    "R006",
                    format!("`.{name}()` needs a function, not {}", arg(fi).type_name()),
                    at,
                );
            };
            return match name {
                "map" => {
                    let mut out = Vec::with_capacity(items.len());
                    for v in items.iter() {
                        out.push(self.call_value(f, vec![v.clone()], at)?);
                    }
                    std::result::Result::Ok(List(out.into()))
                }
                "filter" => {
                    let mut out = vec![];
                    for v in items.iter() {
                        if self.predicate(f, v.clone(), name, at)? {
                            out.push(v.clone());
                        }
                    }
                    std::result::Result::Ok(List(out.into()))
                }
                "fold" => {
                    let mut acc = arg(0);
                    for v in items.iter() {
                        acc = self.call_value(f, vec![acc, v.clone()], at)?;
                    }
                    std::result::Result::Ok(acc)
                }
                "any" | "all" => {
                    let want = name == "any";
                    for v in items.iter() {
                        if self.predicate(f, v.clone(), name, at)? == want {
                            return std::result::Result::Ok(Bool(want));
                        }
                    }
                    std::result::Result::Ok(Bool(!want))
                }
                "find" => {
                    for v in items.iter() {
                        if self.predicate(f, v.clone(), name, at)? {
                            return std::result::Result::Ok(Some(Box::new(v.clone())));
                        }
                    }
                    std::result::Result::Ok(None)
                }
                "count" => {
                    let mut n = 0;
                    for v in items.iter() {
                        if self.predicate(f, v.clone(), name, at)? {
                            n += 1;
                        }
                    }
                    std::result::Result::Ok(Int(n))
                }
                _ => {
                    // sort_by: sort by the key the function gives; equal keys keep their order.
                    let mut keyed = Vec::with_capacity(items.len());
                    for v in items.iter() {
                        keyed.push((self.call_value(f, vec![v.clone()], at)?, v.clone()));
                    }
                    sort_values(&mut keyed, |p| &p.0, at)?;
                    std::result::Result::Ok(List(
                        keyed.into_iter().map(|(_, v)| v).collect::<Vec<_>>().into(),
                    ))
                }
            };
        }
        if let Option::Some(r) = new_method(recv, name, &args, at)? {
            return std::result::Result::Ok(r);
        }
        let r = match (name, recv) {
            ("to_str", v) => Str(Text::from(v.show())),
            ("to_float", Int(n)) => Float(*n as f64),
            ("to_float", Float(x)) => Float(*x),
            ("to_int", Float(x)) => {
                if !crate::text::float_fits_int(*x) {
                    return fail("R003", crate::text::float_does_not_fit(*x), at);
                }
                Int(x.trunc() as i64)
            }
            ("to_int", Int(n)) => Int(*n),
            ("to_int", Big(n)) => match n.to_i64() {
                Option::Some(v) => Some(Box::new(Int(v))),
                Option::None => None,
            },
            ("abs", Int(n)) => match n.checked_abs() {
                Option::Some(v) => Int(v),
                Option::None => return fail("R003", "integer overflow in abs", at),
            },
            ("abs", Float(x)) => Float(x.abs()),
            ("len", Str(s)) => Int(s.char_len() as i64),
            ("len", List(l)) => Int(l.len() as i64),
            ("len", Map(m)) => Int(m.len() as i64),
            ("len", HMap(m)) => Int(m.len() as i64),
            ("is_empty", HMap(m)) => Bool(m.is_empty()),
            ("contains", HMap(m)) => {
                let key = arg(0);
                key_check(m.first_key(), &key, at)?;
                Bool(m.get(&key).is_some())
            }
            ("get", HMap(m)) => {
                let key = arg(0);
                key_check(m.first_key(), &key, at)?;
                match m.get(&key) {
                    Option::Some(v) => Some(Box::new(v.clone())),
                    Option::None => None,
                }
            }
            ("get_or", HMap(m)) => {
                let key = arg(0);
                key_check(m.first_key(), &key, at)?;
                match m.get(&key) {
                    Option::Some(v) => v.clone(),
                    Option::None => arg(1),
                }
            }
            ("keys", HMap(m)) => List(m.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>().into()),
            ("values", HMap(m)) => {
                List(m.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>().into())
            }
            ("to_map", HMap(m)) => Map(Arc::new(MapItems::from_entries(
                m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            ))),
            ("len", Heap(h)) => Int(h.0.len() as i64),
            ("is_empty", Heap(h)) => Bool(h.0.is_empty()),
            ("peek", Heap(h)) => match h.0.first() {
                Option::Some(v) => Some(Box::new(v.clone())),
                Option::None => None,
            },
            ("is_empty", Str(s)) => Bool(s.is_empty()),
            ("is_empty", List(l)) => Bool(l.is_empty()),
            ("is_empty", Map(m)) => Bool(m.is_empty()),
            ("upper", Str(s)) => Str(Text::from(crate::text::upper(s))),
            ("lower", Str(s)) => Str(Text::from(crate::text::lower(s))),
            ("trim", Str(s)) => {
                let (a, b) = crate::text::trim(s);
                Str(Text::from(s[a..b].to_string()))
            }
            ("contains", Str(s)) => Bool(s.contains(&str_arg(0)?)),
            ("starts_with", Str(s)) => Bool(s.starts_with(&str_arg(0)?)),
            ("ends_with", Str(s)) => Bool(s.ends_with(&str_arg(0)?)),
            ("split", Str(s)) => match &arg(0) {
                Str(sep) if !sep.is_empty() => {
                    List(text_pieces(s, crate::text::Pieces::Split, sep))
                }
                _ => {
                    return fail_fix(
                        "R006",
                        "`split` needs a non-empty Str separator",
                        at,
                        "to get the characters, use `.chars()`",
                    );
                }
            },
            ("chars", Str(s)) => List(text_pieces(s, crate::text::Pieces::Chars, "")),
            ("words", Str(s)) => List(text_pieces(s, crate::text::Pieces::Words, "")),
            ("lines", Str(s)) => List(text_pieces(s, crate::text::Pieces::Lines, "")),
            ("replace", Str(s)) => {
                let from = str_arg(0)?;
                if from.is_empty() {
                    return fail("R006", "`.replace()` needs a non-empty Str to find", at);
                }
                Str(Text::from(crate::text::replace(s, &from, &str_arg(1)?)))
            }
            ("repeat", Str(s)) => {
                let n = int_arg(0, "count")?;
                if n < 0 || (s.len() as i64).saturating_mul(n) > MAX_RANGE {
                    return fail("R010", crate::text::repeat_out_of_range(n, MAX_RANGE), at);
                }
                Str(Text::from(s.repeat(n as usize)))
            }
            ("is_digit", Str(s)) => Bool(crate::text::is_digit(s)),
            ("is_alpha", Str(s)) => Bool(crate::text::is_alpha(s)),
            ("is_space", Str(s)) => Bool(crate::text::is_space(s)),
            ("code", Str(s)) => match crate::text::one_char_code(s) {
                Option::Some(c) => Int(c),
                Option::None => return fail("R006", crate::text::code_needs_one_char(s), at),
            },
            ("slice", Str(_) | List(_)) => {
                let (from, to) = (int_arg(0, "start")?, int_arg(1, "end")?);
                let len = match recv {
                    Str(s) => s.char_len(),
                    List(l) => l.len(),
                    _ => unreachable!(),
                } as i64;
                if from < 0 || to < from || to > len {
                    return fail_fix(
                        "R005",
                        crate::text::slice_out_of_bounds(from, to, len),
                        at,
                        "the start and end must satisfy 0 <= start <= end <= length",
                    );
                }
                let (from, to) = (from as usize, to as usize);
                match recv {
                    Str(s) => {
                        let (a, b) = s.char_range(from, to);
                        Str(Text::from(s[a..b].to_string()))
                    }
                    List(l) => List(l[from..to].to_vec().into()),
                    _ => unreachable!(),
                }
            }
            ("slice_from", Str(_) | List(_)) => {
                let from = int_arg(0, "start")?;
                let len = match recv {
                    Str(s) => s.char_len(),
                    List(l) => l.len(),
                    _ => unreachable!(),
                } as i64;
                if from < 0 || from > len {
                    return fail_fix(
                        "R005",
                        crate::text::slice_from_out_of_bounds(from, len),
                        at,
                        "the start must satisfy 0 <= start <= length",
                    );
                }
                match recv {
                    Str(s) => {
                        let (a, b) = s.char_range(from as usize, len as usize);
                        Str(Text::from(s[a..b].to_string()))
                    }
                    List(l) => List(l[from as usize..].to_vec().into()),
                    _ => unreachable!(),
                }
            }
            ("split_once", Str(s)) => {
                let sep = str_arg(0)?;
                if sep.is_empty() {
                    return fail(
                        "R006",
                        "`.split_once()` needs a non-empty Str separator",
                        at,
                    );
                }
                match s.split_once(sep.as_str()) {
                    Option::Some((a, b)) => Some(Box::new(Tuple(vec![
                        Str(Text::from(a.to_string())),
                        Str(Text::from(b.to_string())),
                    ]))),
                    Option::None => None,
                }
            }
            ("index_of", Str(s)) => {
                let sub = str_arg(0)?;
                match crate::text::index_of(s, &sub) {
                    Option::Some(i) => Some(Box::new(Int(i))),
                    Option::None => None,
                }
            }
            ("index_of", List(l)) => match l.iter().position(|v| *v == arg(0)) {
                Option::Some(i) => Some(Box::new(Int(i as i64))),
                Option::None => None,
            },
            ("parse_int", Str(s)) => match crate::text::parse_int(s) {
                Option::Some(n) => Ok(Box::new(Int(n))),
                Option::None => Err(Box::new(Str(Text::from(crate::text::not_an_integer(s))))),
            },
            ("parse_big", Str(s)) => match crate::bigint::BigInt::parse(s) {
                Option::Some(n) => Ok(Box::new(Big(Arc::new(n)))),
                Option::None => Err(Box::new(Str(Text::from(crate::text::not_an_integer(s))))),
            },
            ("contains", List(l)) => Bool(l.contains(&arg(0))),
            ("contains", Map(m)) => {
                let key = arg(0);
                map_key_check(m, &key, at)?;
                Bool(m.get(&key).is_some())
            }
            ("get", List(l)) => match int_arg(0, "index")? {
                i if i >= 0 && (i as usize) < l.len() => Some(Box::new(l[i as usize].clone())),
                _ => None,
            },
            ("get", Map(m)) => {
                let key = arg(0);
                map_key_check(m, &key, at)?;
                match m.get(&key) {
                    Option::Some(v) => Some(Box::new(v.clone())),
                    Option::None => None,
                }
            }
            ("keys", Map(m)) => List(m.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>().into()),
            ("values", Map(m)) => List(m.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>().into()),
            ("first", List(l)) => l.first().map_or(None, |v| Some(Box::new(v.clone()))),
            ("last", List(l)) => l.last().map_or(None, |v| Some(Box::new(v.clone()))),
            ("reverse", List(l)) => List(l.iter().rev().cloned().collect::<Vec<_>>().into()),
            ("reverse", Str(s)) => Str(Text::from(crate::text::reverse(s))),
            ("min" | "max", List(l)) => {
                let mut best: Option<&Value> = Option::None;
                for v in l.iter() {
                    let better = match best {
                        Option::None => true,
                        Option::Some(b) => match compare(v, b) {
                            Option::Some(o) => {
                                if name == "min" {
                                    o == Ordering::Less
                                } else {
                                    o == Ordering::Greater
                                }
                            }
                            Option::None => {
                                return fail(
                                    "R006",
                                    format!("`.{name}()` needs a list of one `Ord` type"),
                                    at,
                                );
                            }
                        },
                    };
                    if better {
                        best = Option::Some(v);
                    }
                }
                match best {
                    Option::Some(v) => Some(Box::new(v.clone())),
                    Option::None => None,
                }
            }
            ("sort", List(l)) => {
                let mut items = l.to_vec();
                sort_values(&mut items, |v| v, at)?;
                List(items.into())
            }
            ("sum", List(l)) => {
                if l.iter().all(|v| matches!(v, Int(_))) {
                    let mut total: i64 = 0;
                    for v in l.iter() {
                        if let Int(n) = v {
                            match total.checked_add(*n) {
                                Option::Some(t) => total = t,
                                Option::None => return fail("R003", "integer overflow in sum", at),
                            }
                        }
                    }
                    Int(total)
                } else if l.iter().all(|v| matches!(v, Float(_))) {
                    Float(
                        l.iter()
                            .map(|v| if let Float(x) = v { *x } else { 0.0 })
                            .sum(),
                    )
                } else {
                    return fail("R006", "`sum` needs a list of only Ints or only Floats", at);
                }
            }
            ("join", List(l)) => Str(Text::from(
                l.iter()
                    .map(|v| v.show())
                    .collect::<Vec<_>>()
                    .join(&str_arg(0)?),
            )),
            ("is_ok", v @ (Ok(_) | Err(_))) => Bool(matches!(v, Ok(_))),
            ("is_err", v @ (Ok(_) | Err(_))) => Bool(matches!(v, Err(_))),
            ("is_some", v @ (Some(_) | None)) => Bool(matches!(v, Some(_))),
            ("is_none", v @ (Some(_) | None)) => Bool(matches!(v, None)),
            ("ok", Ok(v)) => Some(v.clone()),
            ("ok", Err(_)) => None,
            ("ok_or", Some(v)) => Ok(v.clone()),
            ("ok_or", None) => Err(Box::new(arg(0))),
            ("or_err", Ok(v)) => Ok(v.clone()),
            ("or_err", Err(_)) => Err(Box::new(arg(0))),
            ("get_or", Map(m)) => {
                let key = arg(0);
                map_key_check(m, &key, at)?;
                match m.get(&key) {
                    Option::Some(v) => v.clone(),
                    Option::None => arg(1),
                }
            }
            ("unwrap_or", Ok(v) | Some(v)) => (**v).clone(),
            ("unwrap_or", Err(_) | None) => arg(0),
            _ => {
                return fail(
                    "R006",
                    format!("{} has no method `.{name}()`", recv.type_name()),
                    at,
                );
            }
        };
        std::result::Result::Ok(r)
    }
}

/// The pure methods of RFC 0011, Section 9.3 (0.9.10), on Str, Int, Float, List, Map, Set and
/// Bytes, that take no function. None for every other method, which `Interp::method` runs.
fn new_method(recv: &Value, name: &str, args: &[Value], at: Span) -> R<Option<Value>> {
    use Value::*;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Unit);
    let int_arg = |i: usize, what: &str| -> R<i64> {
        match arg(i) {
            Int(n) => std::result::Result::Ok(n),
            v => fail(
                "R006",
                format!("`.{name}()` needs an Int {what}, not {}", v.type_name()),
                at,
            ),
        }
    };
    let str_arg = |i: usize| -> R<String> {
        match &arg(i) {
            Str(s) => std::result::Result::Ok(s.as_str().to_string()),
            v => fail(
                "R006",
                format!("`.{name}()` needs a Str, not {}", v.type_name()),
                at,
            ),
        }
    };
    let count_arg = |i: usize, least: i64| -> R<usize> {
        let n = int_arg(i, "count")?;
        if n < least {
            return fail(
                "R006",
                format!("`.{name}()` needs a count of at least {least}, not {n}"),
                at,
            );
        }
        std::result::Result::Ok(n as usize)
    };
    let text = |s: String| Str(Text::from(s));
    let list = |v: Vec<Value>| List(v.into());
    std::result::Result::Ok(Option::Some(match (name, recv) {
        // Str
        ("parse_float", Str(s)) => match crate::text::parse_float(s) {
            Option::Some(x) => Ok(Box::new(Float(x))),
            Option::None => Err(Box::new(text(crate::text::not_a_float(s)))),
        },
        ("trim_start" | "trim_end", Str(s)) => {
            let (a, b) = crate::text::trim_side(s, name == "trim_start");
            text(s[a..b].to_string())
        }
        ("strip_prefix", Str(s)) => match s.strip_prefix(str_arg(0)?.as_str()) {
            Option::Some(r) => Some(Box::new(text(r.to_string()))),
            Option::None => None,
        },
        ("strip_suffix", Str(s)) => match s.strip_suffix(str_arg(0)?.as_str()) {
            Option::Some(r) => Some(Box::new(text(r.to_string()))),
            Option::None => None,
        },
        ("pad_start" | "pad_end", Str(s)) => {
            let n = int_arg(0, "length")?;
            let ch = str_arg(1)?;
            if crate::text::char_count(&ch) != 1 {
                return fail("R006", crate::text::pad_needs_one_char(name, &ch), at);
            }
            if n > MAX_RANGE {
                return fail("R010", crate::text::repeat_out_of_range(n, MAX_RANGE), at);
            }
            text(crate::text::pad(s, n, &ch, name == "pad_start"))
        }
        ("bytes", Str(s)) => Bytes(s.as_bytes().into()),
        // Int
        ("pow", Int(n)) => {
            let e = int_arg(0, "exponent")?;
            if e < 0 {
                return fail_fix(
                    "R006",
                    format!("`.pow()` on an Int needs an exponent of 0 or more, not {e}"),
                    at,
                    "for a fraction, use Floats: `x.to_float().pow(-1.0)`",
                );
            }
            match u32::try_from(e).ok().and_then(|e| n.checked_pow(e)) {
                Option::Some(v) => Int(v),
                Option::None => {
                    return fail(
                        "R003",
                        format!("integer overflow: {n}.pow({e}) does not fit in Int"),
                        at,
                    );
                }
            }
        }
        ("clamp", Int(n)) => {
            let (lo, hi) = (int_arg(0, "lower bound")?, int_arg(1, "upper bound")?);
            if lo > hi {
                return fail(
                    "R006",
                    format!("`.clamp({lo}, {hi})` needs the lower bound first"),
                    at,
                );
            }
            Int((*n).clamp(lo, hi))
        }
        // Float
        ("floor", Float(x)) => Float(x.floor()),
        ("ceil", Float(x)) => Float(x.ceil()),
        ("round", Float(x)) => Float(x.round()),
        ("sqrt", Float(x)) => Float(x.sqrt()),
        ("ln", Float(x)) => Float(x.ln()),
        ("exp", Float(x)) => Float(x.exp()),
        ("sin", Float(x)) => Float(x.sin()),
        ("cos", Float(x)) => Float(x.cos()),
        ("pow", Float(x)) => match arg(0) {
            Float(e) => Float(x.powf(e)),
            v => {
                return fail(
                    "R006",
                    format!("`.pow()` on a Float needs a Float, not {}", v.type_name()),
                    at,
                );
            }
        },
        ("fixed", Float(x)) => {
            let d = int_arg(0, "count of digits")?;
            if !(0..=crate::text::MAX_FIXED_DIGITS).contains(&d) {
                return fail("R006", crate::text::fixed_out_of_range(d), at);
            }
            text(crate::text::fixed(*x, d as usize))
        }
        // List
        ("zip", List(a)) => match &arg(0) {
            List(b) => list(
                a.iter()
                    .zip(b.iter())
                    .map(|(x, y)| Tuple(vec![x.clone(), y.clone()]))
                    .collect(),
            ),
            v => {
                return fail(
                    "R006",
                    format!("`.zip()` needs a List, not {}", v.type_name()),
                    at,
                );
            }
        },
        ("enumerate", List(a)) => list(
            a.iter()
                .enumerate()
                .map(|(i, x)| Tuple(vec![Int(i as i64), x.clone()]))
                .collect(),
        ),
        ("take", List(a)) => {
            let n = count_arg(0, 0)?.min(a.len());
            list(a[..n].to_vec())
        }
        ("drop", List(a)) => {
            let n = count_arg(0, 0)?.min(a.len());
            list(a[n..].to_vec())
        }
        ("chunks", List(a)) => {
            let n = count_arg(0, 1)?;
            list(a.chunks(n).map(|c| list(c.to_vec())).collect())
        }
        ("windows", List(a)) => {
            let n = count_arg(0, 1)?;
            list(a.windows(n).map(|c| list(c.to_vec())).collect())
        }
        ("unique", List(a)) => {
            if has_func(recv) {
                return fail("R006", "functions cannot be compared", at);
            }
            let mut out: Vec<Value> = vec![];
            let mut seen = SetItems::default();
            for x in a.iter() {
                // Map keys are found in a B-tree; other values by comparing with each.
                let fresh = if matches!(x, Int(_) | Str(_) | Bool(_) | Big(_)) {
                    seen.add(x.clone())
                } else {
                    !out.contains(x)
                };
                if fresh {
                    out.push(x.clone());
                }
            }
            list(out)
        }
        ("concat", List(a)) => {
            let mut out = vec![];
            for x in a.iter() {
                match x {
                    List(xs) => out.extend(xs.iter().cloned()),
                    other => {
                        return fail(
                            "R006",
                            format!(
                                "`.concat()` needs a list of lists, not of {}",
                                other.type_name()
                            ),
                            at,
                        );
                    }
                }
            }
            list(out)
        }
        // Map
        ("entries", Map(m)) => list(
            m.iter()
                .map(|(k, v)| Tuple(vec![k.clone(), v.clone()]))
                .collect(),
        ),
        ("entries", HMap(m)) => list(
            m.iter()
                .map(|(k, v)| Tuple(vec![k.clone(), v.clone()]))
                .collect(),
        ),
        // Set
        ("len", Set(s)) => Int(s.0.len() as i64),
        ("is_empty", Set(s)) => Bool(s.0.is_empty()),
        ("contains", Set(s)) => {
            let x = arg(0);
            set_item_check(s, &x, at)?;
            Bool(s.0.contains(&MapKey(x)))
        }
        ("to_list", Set(s)) => list(s.to_vec()),
        ("union" | "intersection" | "difference", Set(a)) => {
            let other = arg(0);
            let Set(b) = &other else {
                return fail(
                    "R006",
                    format!("`.{name}()` needs a Set, not {}", arg(0).type_name()),
                    at,
                );
            };
            if let Option::Some(x) = b.first() {
                set_item_check(a, x, at)?;
            }
            let pick = |k: &MapKey| -> Value { k.0.clone() };
            Set(Arc::new(match name {
                "union" => a.0.union(&b.0).map(pick).collect(),
                "intersection" => a.0.intersection(&b.0).map(pick).collect(),
                _ => a.0.difference(&b.0).map(pick).collect(),
            }))
        }
        // Bytes
        ("len", Bytes(b)) => Int(b.len() as i64),
        ("is_empty", Bytes(b)) => Bool(b.is_empty()),
        ("get", Bytes(b)) => match int_arg(0, "index")? {
            i if i >= 0 && (i as usize) < b.len() => Some(Box::new(Int(b[i as usize] as i64))),
            _ => None,
        },
        ("slice", Bytes(b)) => {
            let (from, to) = (int_arg(0, "start")?, int_arg(1, "end")?);
            let len = b.len() as i64;
            if from < 0 || to < from || to > len {
                return fail_fix(
                    "R005",
                    crate::text::slice_out_of_bounds(from, to, len),
                    at,
                    "the start and end must satisfy 0 <= start <= end <= length",
                );
            }
            Bytes(b[from as usize..to as usize].into())
        }
        ("utf8", Bytes(b)) => match crate::text::utf8(b) {
            std::result::Result::Ok(s) => Ok(Box::new(text(s))),
            std::result::Result::Err(e) => Err(Box::new(text(e))),
        },
        _ => return std::result::Result::Ok(Option::None),
    }))
}

/// Walks from a variable's value along `segs` to the place they name. With `create`,
/// the last index of an assignment may add a new map key; the returned flag is then
/// true, and the place holds a placeholder to overwrite.
fn navigate<'v>(
    root: &'v mut Value,
    segs: Vec<Seg<'_>>,
    at: Span,
    create: bool,
) -> R<(&'v mut Value, bool)> {
    let mut slot = root;
    let mut fresh = false;
    let count = segs.len();
    for (n, seg) in segs.into_iter().enumerate() {
        let last = n + 1 == count;
        slot = match (seg, slot) {
            (Seg::Field(f), Value::Struct(shape, vals)) => match shape.index(f) {
                Some(i) => &mut rcstats::make_mut_slice(vals, rcstats::K_RECORD)[i],
                None => {
                    return fail(
                        "R011",
                        format!("type `{}` has no field `{f}`", shape.name),
                        at,
                    );
                }
            },
            (Seg::Field(f), other) => {
                return fail(
                    "R011",
                    format!("{} has no field `{f}`", other.type_name()),
                    at,
                );
            }
            (Seg::Index(Value::Int(i), iat), Value::List(items)) => {
                let items = rcstats::make_mut(items, rcstats::K_LIST);
                let len = items.len();
                if i < 0 || i as usize >= len {
                    return fail("R005", crate::text::list_index_out_of_bounds(i, len), iat);
                }
                &mut items[i as usize]
            }
            (Seg::Index(other, iat), Value::List(_)) => {
                return fail(
                    "R006",
                    format!("a list index must be an Int, not {}", other.type_name()),
                    iat,
                );
            }
            (Seg::Index(key, iat), Value::Map(entries)) => {
                map_key_check(entries, &key, iat)?;
                let entries = rcstats::make_mut(entries, rcstats::K_MAP);
                match entries.0.entry(MapKey(key)) {
                    std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
                    // `m[k] = v` adds a new key; the placeholder is replaced at once.
                    std::collections::btree_map::Entry::Vacant(v) if create && last => {
                        fresh = true;
                        v.insert(Value::Unit)
                    }
                    std::collections::btree_map::Entry::Vacant(v) => {
                        return fail_fix(
                            "R013",
                            format!("key {} is not in the map", v.key().0.repr()),
                            iat,
                            "add the key first, as in `m[k] = ...`, or check with `.contains(k)`",
                        );
                    }
                }
            }
            (Seg::Index(key, iat), Value::HMap(entries)) => {
                key_check(entries.first_key(), &key, iat)?;
                let entries = rcstats::make_mut(entries, rcstats::K_MAP);
                let new = create && last && entries.get(&key).is_none();
                fresh |= new;
                let shown = key.repr();
                match entries.slot(key, new) {
                    Some(v) => v,
                    None => {
                        return fail_fix(
                            "R013",
                            format!("key {shown} is not in the map"),
                            iat,
                            "add the key first, as in `m[k] = ...`, or check with `.contains(k)`",
                        );
                    }
                }
            }
            (Seg::Index(_, iat), other) => {
                return fail(
                    "R006",
                    format!("cannot index into {}", other.type_name()),
                    iat,
                );
            }
        };
    }
    Ok((slot, fresh))
}

/// R006 for an argument of the wrong type, on the way into `f`.
fn bad_arg(f: &FnDecl, p: &Param, v: &Value, call_at: Span) -> Flow {
    Flow::Fail(Box::new(Diag::error(
        "R006",
        format!(
            "`{}` expects argument `{}` to be {}, but got {} ({})",
            f.name,
            p.name,
            p.ty,
            v.type_name(),
            v.repr()
        ),
        call_at,
    )))
}

/// R006 for a returned value of the wrong type.
fn bad_return(f: &FnDecl, t: &TypeRef, value: &Value) -> Flow {
    Flow::Fail(Box::new(Diag::error(
        "R006",
        format!(
            "`{}` should return {}, but returned {} ({})",
            f.name,
            t,
            value.type_name(),
            value.repr()
        ),
        f.at,
    )))
}

/// R006 for an argument of a function literal that does not have its parameter's type.
fn bad_param(p: &LambdaParam, t: &TypeRef, v: &Value, at: Span) -> Flow {
    Flow::Fail(Box::new(Diag::error(
        "R006",
        format!(
            "parameter `{}` is {t}, but got {} ({})",
            p.name,
            v.type_name(),
            v.repr()
        ),
        at,
    )))
}

/// R006 for a function literal that returned a value of the wrong type.
fn bad_lambda_return(l: &Lambda, t: &TypeRef, value: &Value) -> Flow {
    Flow::Fail(Box::new(Diag::error(
        "R006",
        format!(
            "this function should return {t}, but returned {} ({})",
            value.type_name(),
            value.repr()
        ),
        l.at,
    )))
}

/// The text of R001's and R002's note on the arguments.
fn describe_args(f: &FnDecl, args: &[Value]) -> String {
    f.params
        .iter()
        .zip(args.iter())
        .map(|(p, v)| format!("{} = {}", p.name, v.repr()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The value of `e`, borrowed from the variables, when `e` is a variable or a chain of
/// fields of one (`p`, `p.pos.x`, `pair.0`): reading it then copies nothing. None for
/// any other expression, and when a field is missing (evaluating it reports that).
fn place<'v>(e: &Expr, env: &'v Env<'_>) -> Option<&'v Value> {
    match &e.kind {
        ExprKind::Var(n) => env.get(n).map(|v| &v.val),
        ExprKind::Field { recv, name, .. } => match place(recv, env)? {
            Value::Struct(shape, vals) => shape.index(name).map(|i| &vals[i]),
            Value::Tuple(items) => name.parse::<usize>().ok().and_then(|i| items.get(i)),
            _ => None,
        },
        _ => None,
    }
}

/// The value of a literal `e` (a number, a Bool, `()` or a Str without interpolation).
fn literal(e: &Expr) -> Option<Value> {
    match &e.kind {
        ExprKind::Int(n) => Some(Value::Int(*n)),
        ExprKind::Float(x) => Some(Value::Float(*x)),
        ExprKind::Bool(b) => Some(Value::Bool(*b)),
        ExprKind::Unit => Some(Value::Unit),
        ExprKind::Str(pieces) => match pieces.as_slice() {
            [] => Some(Value::Str(Text::from(String::new()))),
            [StrPiece::Lit(l)] => Some(Value::Str(Text::from(l.clone()))),
            _ => None,
        },
        _ => None,
    }
}

/// Whether evaluating `e` certainly changes no variable of the running call, so that a
/// variable read in place before or after it reads the same value. Only assignments and
/// the mutating methods change variables (a called function gets copies), and this
/// accepts only small expressions that contain neither, from a few simple kinds: it
/// looks at no more than eight nodes, so that it stays cheap beside the evaluation.
fn pure(e: &Expr) -> bool {
    let mut budget = 8;
    pure_within(e, &mut budget)
}

fn pure_within(e: &Expr, budget: &mut u32) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    let mut pure = |x: &Expr| pure_within(x, budget);
    match &e.kind {
        ExprKind::Unit
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Var(_)
        | ExprKind::Lambda(_) => true,
        ExprKind::Str(pieces) => pieces.iter().all(|p| match p {
            StrPiece::Lit(_) => true,
            StrPiece::Expr(x) => pure(x),
        }),
        ExprKind::Field { recv, .. } | ExprKind::Unary { expr: recv, .. } => pure(recv),
        ExprKind::Index { recv, index } => pure(recv) && pure(index),
        ExprKind::Binary { left, right, .. } => pure(left) && pure(right),
        ExprKind::Tuple(items) | ExprKind::List(items) => items.iter().all(&mut pure),
        ExprKind::Call { args, .. } => args.iter().all(&mut pure),
        ExprKind::Method {
            recv, name, args, ..
        } => {
            !crate::builtins::MUTATING_METHODS.contains(&name.as_str())
                && pure(recv)
                && args.iter().all(&mut pure)
        }
        _ => false,
    }
}

/// The field or tuple element `name` of `v`.
fn field_of(v: &Value, name: &str, at: Span) -> R<Value> {
    match v {
        Value::Tuple(items) => match name.parse::<usize>().ok().and_then(|i| items.get(i)) {
            Some(v) => Ok(v.clone()),
            None => fail(
                "R011",
                format!("a tuple of {} values has no element `.{name}`", items.len()),
                at,
            ),
        },
        Value::Struct(shape, vals) => match shape.index(name) {
            Some(i) => Ok(vals[i].clone()),
            None => fail(
                "R011",
                format!("type `{}` has no field `{name}`", shape.name),
                at,
            ),
        },
        other => fail(
            "R011",
            format!("{} has no field `{name}`", other.type_name()),
            at,
        ),
    }
}

/// The item of the List, character of the Str or value of the Map `r` at `i`.
fn index_of(r: &Value, i: Value, index_at: Span, at: Span) -> R<Value> {
    match (r, i) {
        (Value::List(items), Value::Int(i)) => {
            if i < 0 || i as usize >= items.len() {
                return fail_fix(
                    "R005",
                    crate::text::list_index_out_of_bounds(i, items.len()),
                    index_at,
                    "check the length first, or use `.get(i)`, which returns an Option",
                );
            }
            Ok(items[i as usize].clone())
        }
        (Value::List(_), other) => fail(
            "R006",
            format!("a list index must be an Int, not {}", other.type_name()),
            index_at,
        ),
        (Value::Str(text), Value::Int(i)) => {
            let len = text.char_len();
            match text.char_at(i) {
                Some((a, b)) => Ok(Value::Str(Text::piece(&text[a..b]))),
                None => fail_fix(
                    "R005",
                    crate::text::str_index_out_of_bounds(i, len),
                    index_at,
                    "check `.len()` first; indexes count characters, from 0",
                ),
            }
        }
        (Value::HMap(entries), key) => {
            match key_check(entries.first_key(), &key, index_at).map(|()| entries.get(&key))? {
                Some(v) => Ok(v.clone()),
                None => fail_fix(
                    "R013",
                    format!("key {} is not in the map", key.repr()),
                    index_at,
                    "check with `.contains(key)` first, or use `.get(key)`, which returns an Option",
                ),
            }
        }
        (Value::Map(entries), key) => {
            match map_key_check(entries, &key, index_at).map(|()| entries.get(&key))? {
                Some(v) => Ok(v.clone()),
                None => fail_fix(
                    "R013",
                    format!("key {} is not in the map", key.repr()),
                    index_at,
                    "check with `.contains(key)` first, or use `.get(key)`, which returns an Option",
                ),
            }
        }
        (other, _) => fail(
            "R006",
            format!("cannot index into {}", other.type_name()),
            at,
        ),
    }
}

/// A binary operator other than `and` and `or`, on two values.
fn binary_values(op: BinOp, l: &Value, r: &Value, at: Span) -> R<Value> {
    use Value::{Bool, Float, Int, List, Str};
    let mismatch = |l: &Value, r: &Value| -> R<Value> {
        let fix = match (l, r) {
            (Int(_), Float(_)) => "convert the Int with `.to_float()`",
            (Float(_), Int(_)) => "convert the Int with `.to_float()`",
            (Str(_), _) | (_, Str(_)) => "build text with interpolation: \"total: {x}\"",
            _ => "use values of the same type on both sides",
        };
        fail_fix(
            "R006",
            format!(
                "cannot use `{}` with {} and {}",
                op.symbol(),
                l.type_name(),
                r.type_name()
            ),
            at,
            fix,
        )
    };
    match op {
        BinOp::Eq | BinOp::Ne => {
            // The common cases first: two values of one simple type.
            let simple = match (l, r) {
                (Int(a), Int(b)) => Some(a == b),
                (Float(a), Float(b)) => Some(a == b),
                (Bool(a), Bool(b)) => Some(a == b),
                (Str(a), Str(b)) => Some(a == b),
                _ => None,
            };
            if let Some(eq) = simple {
                return Ok(Bool(if op == BinOp::Eq { eq } else { !eq }));
            }
            if l.type_name() != r.type_name() {
                return mismatch(l, r);
            }
            if has_func(l) || has_func(r) {
                return fail("R006", "functions cannot be compared", at);
            }
            let eq = l == r;
            Ok(Bool(if op == BinOp::Eq { eq } else { !eq }))
        }
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            let ord = match (l, r) {
                (Int(a), Int(b)) => a.partial_cmp(b),
                (Float(a), Float(b)) => a.partial_cmp(b),
                (Str(a), Str(b)) => a.partial_cmp(b),
                // Bool is `Ord`, and so are tuples and records of `Ord` values (RFC 0001).
                (Bool(_), Bool(_))
                | (Value::Tuple(_), Value::Tuple(_))
                | (Value::Big(_), Value::Big(_))
                | (Value::Bytes(_), Value::Bytes(_))
                | (List(_), List(_))
                | (Value::Struct(..), Value::Struct(..)) => match compare(l, r) {
                    Some(o) => Some(o),
                    None => return mismatch(l, r),
                },
                _ => return mismatch(l, r),
            };
            let Some(ord) = ord else {
                return Ok(Bool(false));
            };
            use std::cmp::Ordering::*;
            Ok(Bool(match op {
                BinOp::Lt => ord == Less,
                BinOp::Le => ord != Greater,
                BinOp::Gt => ord == Greater,
                _ => ord != Less,
            }))
        }
        _ => match (l, r) {
            (Int(a), Int(b)) => {
                let (a, b) = (*a, *b);
                let res = match op {
                    BinOp::Add => a.checked_add(b),
                    BinOp::Sub => a.checked_sub(b),
                    BinOp::Mul => a.checked_mul(b),
                    BinOp::Div | BinOp::Rem => {
                        if b == 0 {
                            return fail_fix(
                                "R004",
                                "division by zero",
                                at,
                                "check the divisor first, or add `requires divisor != 0`",
                            );
                        }
                        if op == BinOp::Div {
                            a.checked_div(b)
                        } else {
                            a.checked_rem(b)
                        }
                    }
                    _ => unreachable!(),
                };
                match res {
                    Some(n) => Ok(Int(n)),
                    None => fail(
                        "R003",
                        format!(
                            "integer overflow: {a} {} {b} does not fit in Int",
                            op.symbol()
                        ),
                        at,
                    ),
                }
            }
            (Float(a), Float(b)) => {
                if matches!(op, BinOp::Div | BinOp::Rem) && *b == 0.0 {
                    return fail("R004", "division by zero", at);
                }
                Ok(Float(match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => a / b,
                    BinOp::Rem => a % b,
                    _ => unreachable!(),
                }))
            }
            (Value::Big(a), Value::Big(b)) => Ok(Value::Big(Arc::new(match op {
                BinOp::Add => a.add(b),
                BinOp::Sub => a.sub(b),
                BinOp::Mul => a.mul(b),
                _ => match a.div_rem(b) {
                    Some((q, r)) => {
                        if op == BinOp::Div {
                            q
                        } else {
                            r
                        }
                    }
                    None => {
                        return fail_fix(
                            "R004",
                            "division by zero",
                            at,
                            "check the divisor first, or add `requires divisor != big(0)`",
                        );
                    }
                },
            }))),
            (Str(a), Str(b)) if op == BinOp::Add => Ok(Str(Text::from(format!("{a}{b}")))),
            (List(a), List(b)) if op == BinOp::Add => Ok(List(
                a.iter().chain(b.iter()).cloned().collect::<Vec<_>>().into(),
            )),
            (Value::Bytes(a), Value::Bytes(b)) if op == BinOp::Add => {
                Ok(Value::Bytes(a.iter().chain(b.iter()).copied().collect()))
            }
            _ => mismatch(l, r),
        },
    }
}

/// The methods that change their receiver.
fn mutate(slot: &mut Value, name: &str, args: Vec<Value>, at: Span) -> R<Value> {
    let mut a = args.into_iter();
    let mut next = || a.next().unwrap_or(Value::Unit);
    match (name, slot) {
        ("push", Value::List(items)) => {
            rcstats::make_mut(items, rcstats::K_LIST).push(next());
            Ok(Value::Unit)
        }
        ("pop", Value::List(items)) => Ok(match rcstats::make_mut(items, rcstats::K_LIST).pop() {
            Some(v) => Value::Some(Box::new(v)),
            None => Value::None,
        }),
        ("insert", Value::List(items)) => match next() {
            Value::Int(i) if i >= 0 && i as usize <= items.len() => {
                rcstats::make_mut(items, rcstats::K_LIST).insert(i as usize, next());
                Ok(Value::Unit)
            }
            Value::Int(i) => fail(
                "R005",
                crate::text::insert_out_of_bounds(i, items.len()),
                at,
            ),
            v => fail(
                "R006",
                format!(
                    "`.insert()` on a List needs an Int index, not {}",
                    v.type_name()
                ),
                at,
            ),
        },
        ("remove", Value::List(items)) => match next() {
            Value::Int(i) if i >= 0 && (i as usize) < items.len() => {
                Ok(rcstats::make_mut(items, rcstats::K_LIST).remove(i as usize))
            }
            Value::Int(i) => fail(
                "R005",
                crate::text::list_index_out_of_bounds(i, items.len()),
                at,
            ),
            v => fail(
                "R006",
                format!(
                    "`.remove()` on a List needs an Int index, not {}",
                    v.type_name()
                ),
                at,
            ),
        },
        ("push", Value::Heap(h)) => {
            rcstats::make_mut(h, rcstats::K_OTHER).push(next());
            Ok(Value::Unit)
        }
        ("pop", Value::Heap(h)) => Ok(match rcstats::make_mut(h, rcstats::K_OTHER).pop() {
            Some(v) => Value::Some(Box::new(v)),
            None => Value::None,
        }),
        ("insert", Value::Set(items)) => {
            let item = next();
            set_item_check(items, &item, at)?;
            if !items.0.contains(&MapKey(item.clone())) {
                rcstats::make_mut(items, rcstats::K_OTHER)
                    .0
                    .insert(MapKey(item));
            }
            Ok(Value::Unit)
        }
        ("remove", Value::Set(items)) => {
            let item = next();
            set_item_check(items, &item, at)?;
            let key = MapKey(item);
            // An item that is not there changes nothing, and copies nothing.
            Ok(Value::Bool(
                items.0.contains(&key) && rcstats::make_mut(items, rcstats::K_OTHER).0.remove(&key),
            ))
        }
        ("insert", Value::HMap(entries)) => {
            let key = next();
            let value = next();
            key_check(entries.first_key(), &key, at)?;
            rcstats::make_mut(entries, rcstats::K_MAP).insert(key, value);
            Ok(Value::Unit)
        }
        ("remove", Value::HMap(entries)) => {
            let key = next();
            key_check(entries.first_key(), &key, at)?;
            // A key that is not there changes nothing, and copies nothing.
            Ok(match entries.get(&key) {
                Some(_) => match rcstats::make_mut(entries, rcstats::K_MAP).remove(&key) {
                    Some(v) => Value::Some(Box::new(v)),
                    None => Value::None,
                },
                None => Value::None,
            })
        }
        ("insert", Value::Map(entries)) => {
            let key = next();
            let value = next();
            map_key_check(entries, &key, at)?;
            rcstats::make_mut(entries, rcstats::K_MAP).insert(key, value);
            Ok(Value::Unit)
        }
        ("remove", Value::Map(entries)) => {
            let key = next();
            map_key_check(entries, &key, at)?;
            // A key that is not there changes nothing, and copies nothing.
            Ok(match entries.get(&key) {
                Some(_) => match rcstats::make_mut(entries, rcstats::K_MAP).remove(&key) {
                    Some(v) => Value::Some(Box::new(v)),
                    None => Value::None,
                },
                None => Value::None,
            })
        }
        (_, other) => fail(
            "R006",
            format!("{} has no method `.{name}()`", other.type_name()),
            at,
        ),
    }
}

/// Checks that `item` can be an item of the set `items`, as `map_key_check` does for keys.
fn set_item_check(items: &SetItems, item: &Value, at: Span) -> R<()> {
    if !matches!(
        item,
        Value::Int(_) | Value::Str(_) | Value::Bool(_) | Value::Big(_)
    ) {
        return fail(
            "R006",
            format!(
                "set items must be Int, Str, Bool or BigInt, not {}",
                item.type_name()
            ),
            at,
        );
    }
    if let Some(k) = items.first()
        && std::mem::discriminant(k) != std::mem::discriminant(item)
    {
        return fail(
            "R006",
            format!(
                "this set's items are {}, not {}",
                k.type_name(),
                item.type_name()
            ),
            at,
        );
    }
    Ok(())
}

/// Checks that `key` can be a key of the map `entries`: an Int, a Str, a Bool or a
/// BigInt, of the type of the keys already there.
fn map_key_check(entries: &MapItems, key: &Value, at: Span) -> R<()> {
    key_check(entries.first_key(), key, at)
}

/// `map_key_check` for a map whose first key is `first`, if it has one.
fn key_check(first: Option<&Value>, key: &Value, at: Span) -> R<()> {
    if !matches!(
        key,
        Value::Int(_) | Value::Str(_) | Value::Bool(_) | Value::Big(_)
    ) {
        return fail(
            "R006",
            format!(
                "map keys must be Int, Str, Bool or BigInt, not {}",
                key.type_name()
            ),
            at,
        );
    }
    if let Some(k) = first
        && std::mem::discriminant(k) != std::mem::discriminant(key)
    {
        return fail(
            "R006",
            format!(
                "this map's keys are {}, not {}",
                k.type_name(),
                key.type_name()
            ),
            at,
        );
    }
    Ok(())
}

/// Sorts values of one type: Ints, Floats, Strs or Bools.
fn sort_values<T>(items: &mut [T], key: impl Fn(&T) -> &Value, at: Span) -> R<()> {
    if let Some(first) = items.first() {
        let first = key(first);
        let t = first.type_name();
        // Values of one simple kind have one type name; only others need theirs made.
        let simple = |v: &Value| {
            matches!(
                v,
                Value::Int(_) | Value::Float(_) | Value::Str(_) | Value::Bool(_) | Value::Big(_)
            )
        };
        let same_type = |v: &Value| {
            if simple(first) && simple(v) {
                std::mem::discriminant(first) == std::mem::discriminant(v)
            } else {
                v.type_name() == t
            }
        };
        if let Some(bad) = items
            .iter()
            .map(&key)
            .find(|v| !same_type(v) || compare(v, v).is_none())
        {
            return fail(
                "R006",
                format!(
                    "can only sort Ints, Floats, Strs or Bools of one type, but found {} with {t}",
                    bad.type_name()
                ),
                at,
            );
        }
    }
    items.sort_by(|a, b| compare(key(a), key(b)).unwrap_or(Ordering::Equal));
    Ok(())
}

/// Whether `new` may replace `old` in an assignment: the same kind of value.
/// Takes the value out of a register or a variable whose value is not read again. With `keep`, it
/// leaves an empty value of the same kind, because an `AssignVar` checks the kind of
/// what a variable holds before it replaces it (`same_kind`); a scalar, a function or a
/// big integer is copied, which costs no more.
fn vacate(slot: &mut Value, keep: bool) -> Value {
    if !keep {
        return std::mem::take(slot);
    }
    let hollow = match slot {
        Value::List(_) => Value::List(Arc::default()),
        Value::Map(_) => Value::Map(Arc::default()),
        Value::HMap(_) => Value::HMap(Arc::default()),
        Value::Heap(_) => Value::Heap(Arc::default()),
        Value::Set(_) => Value::Set(Arc::default()),
        Value::Str(_) => Value::Str(Text::new(String::new())),
        Value::Struct(shape, _) => Value::Struct(shape.clone(), Arc::from(Vec::new())),
        Value::Variant(tag, _) => Value::Variant(tag.clone(), Arc::from(Vec::new())),
        Value::Tuple(xs) => Value::Tuple(vec![Value::Unit; xs.len()]),
        Value::Ok(_) | Value::Err(_) => Value::Err(Box::new(Value::Unit)),
        Value::Some(_) | Value::None => Value::None,
        other => return other.clone(),
    };
    std::mem::replace(slot, hollow)
}

fn same_kind(old: &Value, new: &Value) -> bool {
    use Value::*;
    match (old, new) {
        (Struct(a, _), Struct(b, _)) => a.name == b.name,
        (Variant(a, _), Variant(b, _)) => a.enum_name == b.enum_name,
        (Tuple(a), Tuple(b)) => a.len() == b.len(),
        (Ok(_) | Err(_), Ok(_) | Err(_)) | (Some(_) | None, Some(_) | None) => true,
        _ => std::mem::discriminant(old) == std::mem::discriminant(new),
    }
}

fn match_pat<'e>(p: &'e Pat, v: &Value, binds: &mut Vec<(&'e str, Value)>) -> bool {
    match (p, v) {
        (Pat::Wild, _) => true,
        (Pat::Tuple(subs, _), Value::Tuple(vals)) => {
            subs.len() == vals.len() && subs.iter().zip(vals).all(|(p, v)| match_pat(p, v, binds))
        }
        (Pat::Bind(n), v) => {
            binds.push((n, v.clone()));
            true
        }
        (Pat::Int(a), Value::Int(b)) => a == b,
        (Pat::Str(a), Value::Str(b)) => a.as_str() == b.as_str(),
        (Pat::Bool(a), Value::Bool(b)) => a == b,
        (Pat::Ok(i), Value::Ok(x))
        | (Pat::Err(i), Value::Err(x))
        | (Pat::Some(i), Value::Some(x)) => match_pat(i, x, binds),
        (Pat::None, Value::None) => true,
        (Pat::Or(alts, _), v) => alts.iter().any(|a| match_pat(a, v, binds)),
        (Pat::Variant(n, subs, _), Value::Variant(tag, vals)) => {
            *n == tag.name
                && subs.len() == vals.len()
                && subs
                    .iter()
                    .zip(vals.iter())
                    .all(|(p, v)| match_pat(p, v, binds))
        }
        _ => false,
    }
}

/// Every name a block mentions, so a function literal captures only what it uses.
/// The variable a statement could take the value of, by its shape: `let y = x`, `y = x`
/// (`y` not naming `x`), or `x = match x { ... }`, with no arm that names `x` or could
/// leave the statement by `break` or `continue` before `x` is assigned.
fn move_shape(s: &Stmt) -> Option<(&str, bool)> {
    match s {
        Stmt::Let { value, .. } => match &value.kind {
            ExprKind::Var(x) => Some((x, false)),
            _ => None,
        },
        Stmt::Assign { target, value, .. } => match &value.kind {
            ExprKind::Var(x) => {
                let mut t = HashSet::new();
                names_in_expr(target, &mut t);
                (!t.contains(x)).then_some((x.as_str(), false))
            }
            ExprKind::Match { scrut, arms } => {
                let (ExprKind::Var(x), ExprKind::Var(t)) = (&scrut.kind, &target.kind) else {
                    return None;
                };
                let mut names = HashSet::new();
                for a in arms {
                    names_in_expr(&a.body, &mut names);
                }
                (x == t && !names.contains(x) && !arms.iter().any(|a| jumps_in_expr(&a.body)))
                    .then_some((x.as_str(), true))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Whether a variable is dead after a statement (`dead_after`).
#[derive(Debug, Clone, Copy)]
enum Dead {
    Yes,
    /// When the variable ends with the block (`Interp::block_locals`).
    IfLocal,
    No,
}

/// Whether `x` is not read after statement `i` of `b` (and before it is written): the
/// first later statement that names it assigns it a value that does not read it, with no
/// `break` or `continue` before (a `return`, a `?` or an error leave the function, where
/// `x` ends); or nothing later names it, and it ends with the block. A statement that may
/// `break` or `continue` before that only makes the answer `IfLocal`: the jump may skip the
/// assignment, but the statements after it may still run and read `x`, so the scan goes on
/// (fuzz seed 1000012858: `let y = x`, then a `while` with a `break`, then a read of `x`,
/// which found the value moved out).
fn dead_after(b: &[Stmt], i: usize, x: &str) -> Dead {
    let mut jumped = false;
    for s in &b[i + 1..] {
        let mut names = HashSet::new();
        names_in_block(std::slice::from_ref(s), &mut names);
        if !names.contains(x) {
            jumped |= jumps_in_block(std::slice::from_ref(s));
            continue;
        }
        if let Stmt::Assign { target, value, .. } = s
            && matches!(&target.kind, ExprKind::Var(n) if n == x)
        {
            let mut v = HashSet::new();
            names_in_expr(value, &mut v);
            if !v.contains(x) && !jumps_in_expr(value) {
                return if jumped { Dead::IfLocal } else { Dead::Yes };
            }
        }
        return Dead::No;
    }
    Dead::IfLocal
}

/// Whether a `break` or a `continue` is anywhere in `b`.
fn jumps_in_block(b: &[Stmt]) -> bool {
    b.iter().any(|s| match s {
        Stmt::Break { .. } | Stmt::Continue { .. } => true,
        Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => jumps_in_expr(value),
        Stmt::Assign { target, value, .. } => jumps_in_expr(target) || jumps_in_expr(value),
        Stmt::Return { value, .. } => value.as_ref().is_some_and(jumps_in_expr),
        Stmt::While { cond, body } => jumps_in_expr(cond) || jumps_in_block(body),
        Stmt::For { iter, body, .. } => jumps_in_expr(iter) || jumps_in_block(body),
        Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => jumps_in_expr(expr),
    })
}

fn jumps_in_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If { cond, then, els } => {
            jumps_in_expr(cond)
                || jumps_in_block(then)
                || els.as_ref().is_some_and(|b| jumps_in_block(b))
        }
        ExprKind::Match { scrut, arms } => {
            jumps_in_expr(scrut) || arms.iter().any(|a| jumps_in_expr(&a.body))
        }
        ExprKind::Block(b) => jumps_in_block(b),
        ExprKind::Tuple(items) | ExprKind::List(items) => items.iter().any(jumps_in_expr),
        ExprKind::StructLit { fields, .. } => fields.iter().any(|(_, v, _)| jumps_in_expr(v)),
        ExprKind::Call { args, .. } => args.iter().any(jumps_in_expr),
        ExprKind::Apply { callee, args } => jumps_in_expr(callee) || args.iter().any(jumps_in_expr),
        ExprKind::Method { recv, args, .. } => {
            jumps_in_expr(recv) || args.iter().any(jumps_in_expr)
        }
        ExprKind::Field { recv, .. } | ExprKind::Unary { expr: recv, .. } | ExprKind::Try(recv) => {
            jumps_in_expr(recv)
        }
        ExprKind::Index { recv, index } => jumps_in_expr(recv) || jumps_in_expr(index),
        ExprKind::Binary { left, right, .. } => jumps_in_expr(left) || jumps_in_expr(right),
        ExprKind::Str(pieces) => pieces.iter().any(|p| match p {
            StrPiece::Lit(_) => false,
            StrPiece::Expr(x) => jumps_in_expr(x),
        }),
        // A function literal's `break` cannot leave the statement around it.
        ExprKind::Lambda(_)
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Unit
        | ExprKind::Hole(_)
        | ExprKind::Var(_) => false,
    }
}

fn names_in_block(b: &[Stmt], out: &mut HashSet<String>) {
    for s in b {
        match s {
            Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => names_in_expr(value, out),
            Stmt::Assign { target, value, .. } => {
                names_in_expr(target, out);
                names_in_expr(value, out);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    names_in_expr(v, out);
                }
            }
            Stmt::While { cond, body } => {
                names_in_expr(cond, out);
                names_in_block(body, out);
            }
            Stmt::For { iter, body, .. } => {
                names_in_expr(iter, out);
                names_in_block(body, out);
            }
            Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => {
                names_in_expr(expr, out)
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }
}

/// How a hole is written: `?name`, or `_`.
fn hole_text(name: &str) -> String {
    if name.is_empty() {
        "_".into()
    } else {
        format!("?{name}")
    }
}

fn names_in_expr(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Unit
        | ExprKind::Hole(_) => {}
        ExprKind::Tuple(items) => items.iter().for_each(|i| names_in_expr(i, out)),
        ExprKind::Str(pieces) => {
            for p in pieces {
                if let StrPiece::Expr(x) = p {
                    names_in_expr(x, out);
                }
            }
        }
        ExprKind::Var(n) => {
            out.insert(n.clone());
        }
        ExprKind::List(items) => items.iter().for_each(|i| names_in_expr(i, out)),
        ExprKind::StructLit { fields, .. } => {
            fields.iter().for_each(|(_, v, _)| names_in_expr(v, out))
        }
        ExprKind::Call { name, args } => {
            out.insert(name.clone());
            args.iter().for_each(|a| names_in_expr(a, out));
        }
        ExprKind::Apply { callee, args } => {
            names_in_expr(callee, out);
            args.iter().for_each(|a| names_in_expr(a, out));
        }
        ExprKind::Method { recv, args, .. } => {
            names_in_expr(recv, out);
            args.iter().for_each(|a| names_in_expr(a, out));
        }
        ExprKind::Field { recv, .. } | ExprKind::Unary { expr: recv, .. } | ExprKind::Try(recv) => {
            names_in_expr(recv, out)
        }
        ExprKind::Index { recv, index } => {
            names_in_expr(recv, out);
            names_in_expr(index, out);
        }
        ExprKind::Binary { left, right, .. } => {
            names_in_expr(left, out);
            names_in_expr(right, out);
        }
        ExprKind::If { cond, then, els } => {
            names_in_expr(cond, out);
            names_in_block(then, out);
            if let Some(b) = els {
                names_in_block(b, out);
            }
        }
        ExprKind::Match { scrut, arms } => {
            names_in_expr(scrut, out);
            arms.iter().for_each(|a| names_in_expr(&a.body, out));
        }
        ExprKind::Block(b) => names_in_block(b, out),
        ExprKind::Lambda(l) => names_in_block(&l.body, out),
    }
}

/// Every function value inside `v`, at any depth.
fn collect_funcs(v: &Value, out: &mut Vec<Func>) {
    match v {
        Value::Func(f) => out.push(f.clone()),
        Value::List(items) => items.iter().for_each(|i| collect_funcs(i, out)),
        Value::Variant(_, items) => items.iter().for_each(|i| collect_funcs(i, out)),
        Value::Map(entries) => entries.iter().for_each(|(_, v)| collect_funcs(v, out)),
        Value::HMap(entries) => entries.iter().for_each(|(_, v)| collect_funcs(v, out)),
        Value::Tuple(items) => items.iter().for_each(|i| collect_funcs(i, out)),
        Value::Struct(_, fields) => fields.iter().for_each(|v| collect_funcs(v, out)),
        Value::Ok(x) | Value::Err(x) | Value::Some(x) => collect_funcs(x, out),
        _ => {}
    }
}

/// How many items of a container `matches_type` looks at: all of them when the container's
/// type holds a function type anywhere (or a declared type, which may hold one), else the first.
fn items_to_check(t: &TypeRef) -> usize {
    fn may_hold_fn(t: &TypeRef) -> bool {
        const DATA: [&str; 10] = [
            "Int", "Float", "Bool", "Str", "Unit", "BigInt", "List", "Map", "Heap", "Option",
        ];
        const MORE: [&str; 2] = ["Result", "Tuple"];
        t.is_fn()
            || !(DATA.contains(&t.name.as_str()) || MORE.contains(&t.name.as_str()))
            || t.args.iter().any(may_hold_fn)
    }
    if t.args.iter().any(may_hold_fn) {
        usize::MAX
    } else {
        1
    }
}

fn has_func(v: &Value) -> bool {
    let mut funcs = vec![];
    collect_funcs(v, &mut funcs);
    !funcs.is_empty()
}

/// The value of `.sum()` on a `List<Float>`: an empty list sums to the Int 0 in `method`,
/// which has no static type to go by, and that is `0.0`.
fn float_sum(v: Value) -> Value {
    match v {
        Value::Int(_) => Value::Float(0.0),
        v => v,
    }
}

/// Whether the effect variable `u` appears in a function type anywhere inside `t`.
fn fn_type_vars_contain(t: &TypeRef, u: &str) -> bool {
    t.uses.iter().any(|x| x == u) || t.args.iter().any(|a| fn_type_vars_contain(a, u))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every list item is a `Value`, so its size is the memory of a list: keep it at 32
    /// bytes (it was 80 before 0.9.2), with the larger payloads behind an `Arc`.
    #[test]
    fn a_value_is_four_words() {
        assert_eq!(std::mem::size_of::<Value>(), 32);
    }

    /// The typed IR (RFC 0010, stage 1): lowering records the static type of every
    /// register write, and the VM, which does not read it, runs the same code.
    #[test]
    fn the_typed_ir_gives_each_write_its_static_type() {
        use lower::RegTy;
        let src = "fn f(n: Int, x: Float, b: Bool) -> Float uses Io {\n    let mut t = x * 2.0\n    let c = b and n < 3\n    if c {\n        t = -t\n    }\n    for i in range(0, n) {\n        t += 1.0\n    }\n    print(n + 1)\n    t\n}\n\nfn main() uses Io {\n    print(f(2, 1.5, true))\n}\n";
        let prog = crate::parser::parse_program(src).unwrap();
        let it = Interp::new(&prog, false);
        let (code, _) = lower::lower_fn(&it, &prog.fns[0]);
        let code = code.unwrap();
        assert_eq!(code.param_tys, [RegTy::Int, RegTy::Float, RegTy::Bool]);
        assert_eq!(code.tys.len(), code.ops.len());
        let written: Vec<(String, RegTy)> = code
            .ops
            .iter()
            .zip(&code.tys)
            .filter(|(_, t)| **t != RegTy::None)
            .map(|(op, t)| {
                (
                    format!("{op:?}")
                        .split([' ', '{'])
                        .next()
                        .unwrap_or("")
                        .to_string(),
                    *t,
                )
            })
            .collect();
        let has = |op: &str, t: RegTy| written.iter().any(|(o, w)| o == op && *w == t);
        assert!(has("Bin", RegTy::Float), "{written:?}");
        assert!(has("Const", RegTy::Float), "{written:?}");
        assert!(has("Neg", RegTy::Float), "{written:?}");
        assert!(
            has("Logic", RegTy::Bool) && has("LogicEnd", RegTy::Bool),
            "{written:?}"
        );
        assert!(has("BinK", RegTy::Int), "{written:?}");
        assert!(has("CallBuiltin", RegTy::Unit), "{written:?}");
        assert!(has("RangePrep", RegTy::Int), "{written:?}");
        assert!(
            written.iter().all(|(_, t)| *t != RegTy::Other),
            "{written:?}"
        );
        let mut vm = Interp::new(&prog, false);
        let r = vm.run_main();
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(vm.output, ["3", "-1.0"]);
    }
}
