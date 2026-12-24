[Index](index.md)

# Module `std.json`

std.json: JSON text (RFC 8259) to Drics values and back (RFC 0011, 4). Pure, and written in
Drics, so it behaves the same on every engine.

```drics
type Line { sku: Str, qty: Int, note: Option<Str> }

test "json" {
    let line: Line = json.decode("{\"sku\": \"a\", \"qty\": 2}")?
    expect json.encode(line) == "{\"sku\":\"a\",\"qty\":2,\"note\":null}"
    let v: json.Value = json.decode("[1, 2.5, null]")?
    expect v == json.Arr([json.Int(1), json.Float(2.5), json.Null])
}
```

`decode` reads into any `Data` type, `json.Value` included. The defaults are strict: a key
twice in one object, nesting deeper than 128, and text after the value are errors. Unknown
keys are ignored when decoding into a record. An error says where it is, as a JSON Pointer
and a line and column: "at /lines/0/qty: expected Int, found Str \"2\" (line 1, column 32)".
A record is written with its fields in the order they are declared, a `Map` with its keys
in order, and an object of a `json.Value` with its keys as they came.

On the tree-walker and the VM, `parse` and `write_text` are done in Rust (`__json_parse`,
`__json_write`, 0.9.13); the Drics code below (`parse_reference`, `write_text_reference`) is
the reference they must agree with, byte for byte and error for error, and it is what native
code runs. `DRICS_JSON=reference` runs it on the other engines too (tests/json_diff.rs).

Source: `src/std/json.drc`

## Contents

- [enum `Value`](#enum-value): A JSON value. An integer token that fits in an Int is `Int`, another integer token is `Big` (exact), and any other number is `Float`. An object keeps its keys in the order of the text; `decode` never gives one with a key twice.
- [fn `decode`](#fn-decode): The value that `text` holds, as any `Data` type: `let o: Order = json.decode(text)?`.
- [fn `encode`](#fn-encode): Compact JSON text: no spaces. A Float that is NaN or an infinity stops the program (R701): JSON has no form for it.
- [fn `pretty`](#fn-pretty): Indented JSON text: two spaces for each level, `[]` and `{}` when empty.
- [fn `to_value`](#fn-to_value): The `json.Value` of a Drics value, by the same rules as `encode`. A NaN stays a `Float`.
- [fn `from_value`](#fn-from_value): A Drics value from a `json.Value`, by the same rules as `decode`. Errors have a pointer but no line and column: "at /id: expected Int, found Str \"x\"".
- [fn `pointer`](#fn-pointer): The value at a JSON Pointer (RFC 6901), such as "/items/0/name"; "" is the whole value. `~1` stands for `/` and `~0` for `~` in a key. In an object with a key twice (one made in code), the first one counts.

<a id="enum-value"></a>

## enum `Value`

```drics
pub enum Value {
    Null,
    Bool(Bool),
    Int(Int),
    Big(BigInt),
    Float(Float),
    Str(Str),
    Arr(List<Value>),
    Obj(List<Tuple<Str, Value>>),
}
```

Line 31.

A JSON value. An integer token that fits in an Int is `Int`, another integer token is `Big`
(exact), and any other number is `Float`. An object keeps its keys in the order of the text;
`decode` never gives one with a key twice.

<a id="fn-decode"></a>

## fn `decode`

```drics
pub fn decode<T: Data>(text: Str) -> Result<T, Str>
```

Effects: pure. Line 45.

The value that `text` holds, as any `Data` type: `let o: Order = json.decode(text)?`.

<a id="fn-encode"></a>

## fn `encode`

```drics
pub fn encode<T: Data>(value: T) -> Str
```

Effects: pure. Line 55.

Compact JSON text: no spaces. A Float that is NaN or an infinity stops the program (R701):
JSON has no form for it.

<a id="fn-pretty"></a>

## fn `pretty`

```drics
pub fn pretty<T: Data>(value: T) -> Str
```

Effects: pure. Line 64.

Indented JSON text: two spaces for each level, `[]` and `{}` when empty.

```drics
expect json.pretty([1, 2]) == "[\n  1,\n  2\n]"
```

<a id="fn-to_value"></a>

## fn `to_value`

```drics
pub fn to_value<T: Data>(value: T) -> Value
```

Effects: pure. Line 69.

The `json.Value` of a Drics value, by the same rules as `encode`. A NaN stays a `Float`.

<a id="fn-from_value"></a>

## fn `from_value`

```drics
pub fn from_value<T: Data>(v: Value) -> Result<T, Str>
```

Effects: pure. Line 75.

A Drics value from a `json.Value`, by the same rules as `decode`. Errors have a pointer but
no line and column: "at /id: expected Int, found Str \"x\"".

<a id="fn-pointer"></a>

## fn `pointer`

```drics
pub fn pointer(v: Value, path: Str) -> Option<Value>
```

Effects: pure. Line 93.

The value at a JSON Pointer (RFC 6901), such as "/items/0/name"; "" is the whole value.
`~1` stands for `/` and `~0` for `~` in a key. In an object with a key twice (one made in
code), the first one counts.

```drics
let v: json.Value = json.decode("{\"a\": [10, 20]}")?
expect json.pointer(v, "/a/1") == Some(json.Int(20))
```
