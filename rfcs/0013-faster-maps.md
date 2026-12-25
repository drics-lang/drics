# RFC 0013: Faster maps, and a hash map in `std` only if they are not enough

- **Status:** stage 1 done in 0.9.26; stage 2 approved December 25, 2026, to ship after the
  private preview (0.9.27), built on the `hashmap` branch (docs/APPROVALS.md). Differences from
  this text: a module function `hashmap.from_map(m)` instead of `Map.to_hashmap()` (no new method
  on a prelude type); `HashMap` is not `Data`. Every engine, native code included, hashes with a
  random seed per run. The native differential fuzzer (`tests/vm_fuzz.rs`) generates hash maps
  and every method on them, against the VM
- **Area:** runtime, then standard library
- **Edition:** no: stage 1 changes no behavior; stage 2 adds a type inside a `std.` module

## Summary

`Map<K, V>` is an ordered B-tree, so its keys come out sorted ([types.map]). On the speed suite's
`map` program native Drics takes **2.35×** Go's time and 3.84× Rust's `HashMap`, but only **1.07×**
Rust's ordered `BTreeMap` (docs/BENCHMARKS.md). An outside review asked for a hash map. This RFC
proposes two stages: first make the B-tree faster, which changes nothing a program can see; then,
only if the gap to Go stays above 1.5×, add `std.hashmap.HashMap<K, V>`, a hash map that keeps
insertion order.

## Motivation

- Maps are everywhere in the programs AI models write: counting, grouping, caches, graphs. The
  hard DricsBench tasks (LRU cache, cheapest path, topological order) all use them.
- The measured gap is the ordered structure, not the implementation: like for like, Drics is within
  7% of Rust's `BTreeMap`. A tree does about log2(n) key comparisons per lookup, each a string
  comparison for `Map<Str, _>`; a hash table does one hash and usually one comparison.
- Sorted order is a real feature, not an accident: two maps with the same entries print the same
  and are equal, and output never depends on a hash seed. Records, replays (`--record`) and tests
  rely on that. Any faster map must keep output deterministic.

## Design

### Stage 1: a faster B-tree (no language change)

Profile `bench/perf/progs/map.drc` natively and on the VM, then, in order of expected gain:

1. **Comparisons:** compare `Str` keys by length-prefixed `memcmp` and Int keys without a call;
   search a node with a branch-free linear scan for small nodes (CPUs scan 8–16 keys faster than
   they binary-search them).
2. **Node size:** tune `DRC_BMAX` (native_rt.h) for the cache line; today it is fixed.
3. **Copy-on-write:** check that `m[k] += 1` on an unshared map changes the node in place, with no
   copy of the path (the profile shows whether it does).
4. **Small maps:** a sorted array below a few dozen entries, a node above, as many runtimes do.

Each step keeps sorted order, so no Reference paragraph changes, and the differential fuzzing
(native = VM) and `tests/` check it. Exit: the `map` program re-measured on an idle machine.

### Stage 2: `std.hashmap`, only if stage 1 leaves native `map` above 1.5× Go

```drics
import std.hashmap

fn count(words: List<Str>) -> hashmap.HashMap<Str, Int> {
    let mut m = hashmap.HashMap()
    for w in words {
        m[w] = m.get_or(w, 0) + 1
    }
    m
}
```

- **Insertion order, not hash order.** Iteration, `keys()`, `values()`, `entries()` and printing
  follow the order keys were first inserted (as Python's `dict` does). A program's output never
  depends on the hash, so it stays deterministic, and the hash seed can be random per process,
  which defeats hash flooding (an attacker sending keys that collide) in `std.http` servers. The
  seed never becomes visible, so `HashMap` stays pure: it needs no effect.
- **Equality:** two `HashMap`s are equal when they hold the same entries, in any order. A `HashMap`
  is `Eq` when `V` is; it is not `Ord` and not `Key` (no sorted order to compare by).
- **The same API as `Map`**, so switching is a one-word change: `HashMap()`, `m[k]`, `m[k] = v`,
  `get get_or contains insert remove len is_empty keys values entries`, and `to_map()` (sorted) and
  `Map.to_hashmap()`. Keys: the `Key` bound, as for `Map`.
- **Inside `std`, not the prelude**, by Hardik's rule of December 23, 2026: `import std.hashmap`.
- **Guidance**, in the guide for models and the language guide: use `Map`; reach for `HashMap` only
  when a profile shows map lookups dominate. `drics run --profile` already shows it.
- **New diagnostics:** none expected; using a `HashMap` where a `Map` is required is an ordinary
  type mismatch (E101).

## Checklist (all required before acceptance)

- [ ] **Principles:** "one way" is the main cost of stage 2: two map types make the model choose.
      Mitigated by the same API, insertion order (no surprises when printing) and one clear rule.
- [ ] **Reference:** stage 1 none; stage 2 a `[std.hashmap]` section and the `Eq` rule.
- [ ] **Proof:** no change to the typing or effect rules (a new library type, pure).
- [ ] **AI:** DricsBench tasks that count, group and cache, run before and after stage 2, to check
      that models do not choose `HashMap` where `Map` is right (or think longer about the choice).
- [ ] **Compatibility:** nothing breaks; stage 1 is invisible, stage 2 adds a module.
- [ ] **Cost:** stage 1 makes maps faster; stage 2 adds code to the runtime and the native backend.
- [ ] **Security:** the random seed protects servers from hash flooding; insertion order keeps
      replays exact. No effect escapes.

## Alternatives

- **Make `Map` itself a hash map.** Faster with no new type, but it breaks [types.map] (sorted
  order), changes every program's output, and needs an edition. Rejected before 1.0.
- **A hash map in hash order** (Go, Rust). Fastest, but output then depends on the seed: printing
  and tests become non-deterministic, or a fixed seed invites hash flooding. Rejected.
- **Do nothing.** 1.07× Rust's `BTreeMap` is already good; maps are 2.35× Go only on a program that
  does nothing but map lookups. Acceptable if stage 1 closes most of the gap.

## Open questions

1. Is 1.5× Go the right threshold for stage 2, or should stage 2 wait for pilot users' profiles?
2. Should `Set` get the same treatment (`std.hashmap.HashSet`) at the same time?
3. Stage 1 step 4 (small maps as arrays) changes memory use: measure before deciding.
