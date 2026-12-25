[Index](index.md)

# Module `std.hashmap`

std.hashmap: a map that keeps its keys in the order they were first inserted, found by
hashing (RFC 0013, stage 2). Pure.

`hashmap.HashMap<K, V>` has the methods and indexing of `Map<K, V>`, so switching between
them is a one-word change. The difference is the order: a `Map` keeps its keys sorted, in a
B-tree; a `HashMap` keeps them in the order they were first inserted, as Python's `dict`
does, and finds a key in one hash and usually one comparison. Use `Map`; reach for a
`HashMap` when a profile (`drics run --profile`) shows that map lookups dominate.

```drics
let mut m = hashmap.HashMap()
m["pear"] = 3
m["apple"] = 1
m["pear"] += 1
expect m.keys() == ["pear", "apple"]
expect m["pear"] == 4
expect m.to_map().keys() == ["apple", "pear"]
```

Iterating (`for k in m`), `keys()`, `values()`, `entries()` and printing follow insertion
order: re-assigning a key keeps its place, and a key removed and inserted again goes to the
end. Output never depends on the hash. Two `HashMap`s are equal when they hold the same
entries, in any order. A `HashMap` is `Eq` when its values are, but not `Ord`, not `Key`
(it cannot be a map key or a set item) and not `Data` (convert it with `to_map()` for
`std.json`). Keys are `Int`, `Str`, `Bool` or `BigInt`, as for `Map`. Values are copied,
never shared, like every Drics value.

Source: `src/std/hashmap.drc`

## Contents

- [type `HashMap`](#type-hashmap): A map in insertion order, found by hashing. `hashmap.HashMap()` makes an empty one; it has the methods of `Map` (`get`, `get_or`, `contains`, `insert`, `remove`, `len`, `is_empty`, `keys`, `values`, `entries`), indexing `m[k]` and `m[k] = v`, and `to_map()`, which gives the same entries in a sorted `Map`.
- [fn `from_map`](#fn-from_map): A `HashMap` with the entries of `m`, in `m`'s (sorted) order.

<a id="type-hashmap"></a>

## type `HashMap`

```drics
pub type HashMap<K: Key, V> {

}
```

Line 32.

A map in insertion order, found by hashing. `hashmap.HashMap()` makes an empty one; it has
the methods of `Map` (`get`, `get_or`, `contains`, `insert`, `remove`, `len`, `is_empty`,
`keys`, `values`, `entries`), indexing `m[k]` and `m[k] = v`, and `to_map()`, which gives
the same entries in a sorted `Map`.

<a id="fn-from_map"></a>

## fn `from_map`

```drics
pub fn from_map<K: Key, V>(m: Map<K, V>) -> HashMap<K, V>
```

Effects: pure. Line 44.

A `HashMap` with the entries of `m`, in `m`'s (sorted) order.

```drics
let mut m = Map()
m["b"] = 2
m["a"] = 1
let h = hashmap.from_map(m)
expect h.keys() == ["a", "b"]
expect h.to_map() == m
```
