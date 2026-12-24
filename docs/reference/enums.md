# 11. Enums

*The Drics Reference, v0.5 (paragraphs affected by static types revised, and [enum.exhaustive] for
0.8.1, and [enum.variant.global] for 0.9.0 (modules) and 0.9.2 (shadowed built-in functions), checked
against `target/release/drics` 0.9.3; the rest as in v0.2). Ground truth: `src/parser.rs` (`enum_decl`, `pattern`),
`src/checker.rs` (`program`, `var`, `call`, `pattern`, `exhaustive`), `src/interp.rs` (`eval` for
`Var` and `Call`, `match_pat`).*

An enum is a type whose values are one of several named variants, each holding zero or more values.
New in v0.2.

## 11.1 Declarations

[enum.decl]
`enum Name { V1(T1, T2), V2, ... }` declares an enum at the top level, in any order relative to other
items. Variants are separated by `,`, and a trailing `,` is allowed. A variant's payload is a
parenthesized list of types, which are positional and unnamed; `V` and `V()` both declare a variant
with no payload.

```drics
enum Shape {
    Circle(Float),
    Rect(Float, Float),
    Empty,
}
```

[enum.decl.empty]
An enum with no variants is error E026, with a fix.

[enum.decl.names]
An enum whose name is a built-in type, `Fn`, a record type or another enum is error E011 ("type `X` is
defined twice"). An enum is a type name: it can be used wherever a type is written, and takes no type
arguments (E012).

```drics
type Shape {
    x: Int
}

enum Shape { A } // error: E011

enum Int { B } // error: E011

enum Color { Red }

fn f(c: Color<Int>) -> Int { // error: E012
    1
}
```

[enum.decl.payload]
Payload types are checked like any other type ([types.where-checked]). A function type in a payload
cannot use an effect variable (E023, [effects.var.where]).

```drics
enum E {
    P(Strr),                    // error: E005
    Q((Fn(Int) -> Int uses e)), // error: E023
}
```

## 11.2 Variant names

[enum.variant.global]
Variant names are global: a variant is used by its name alone, never as `Enum.Variant`. Two variants
with the same name, in the same enum or in different enums, are error E011, with a fix. A variant named
`Ok`, `Err`, `Some`, `None`, `Map` or `Heap` is E011 ("`Map` is built in and cannot be a variant
name"), and so is a top-level function with the name of a variant. (Other built-in functions have
lowercase names, which a variant cannot have, [enum.variant.case].) Since 0.9.0, in a program of
several modules, variant names are global within their module only: two modules may each have a
variant `Missing`, and another module writes `a.Missing` ([mod.scope], [mod.qualified]).

[enum.variant.case]
A variant name must start with an uppercase letter: a lowercase one is error E027 ("variant `lower`
must start with an uppercase letter"), with the fix "rename it `Lower`" and the note that in a pattern
a lowercase name binds a variable ([expr.match.pattern]), so the variant could never be matched. (In
v0.2 a lowercase variant name was accepted and could not be matched; see [errata](index.md#errata),
E25. E027 came with 0.3.)

```drics
enum E { lower, Upper } // error: E027
```

## 11.3 Building values

[enum.ctor]
`V(e1, ..., en)` builds a value of variant `V`. The arguments are evaluated left to right, then each is
checked against the payload type at the same position; a mismatch is R006 ("`V` holds T, but got
..."). A wrong number of arguments is error E002 ("variant `Enum.V` holds N value(s), but M were
given").

[enum.ctor.fn]
When a payload type is a function type, a function value given for it must fit the type's effects
(E025, [effects.fn-type.fit]).

```drics
enum Op {
    Run(Fn(Int) -> Int),
}

fn noisy(n: Int) -> Int uses Io {
    print(n)
    n
}

fn main() uses Io {
    let o = Run(noisy) // error: E025
}
```

[enum.unit]
A variant with no payload is a value, written as its name: `Empty`. `Empty()` is the same value. A
variant with a payload written without arguments, as a value, is E002 with a fix showing `V(...)`.

[enum.no-struct]
A struct literal whose name is a variant, such as `Circle { }`, is E005 with the fix "`Circle` is an
enum variant: write `Circle(...)`".

```drics
enum Shape {
    Circle(Float),
    Empty,
}

fn main() {
    let c = Circle {} // error: E005
}
```

[enum.resolution]
A local variable with the same name as a variant hides the variant in expressions ([expr.call]).

```drics
enum Shape {
    Circle(Float),
    Empty,
}

fn main() uses Io {
    let Empty = 5
    print(Empty)       // output: 5
    print(Circle(1.5)) // output: Circle(1.5)
}
```

## 11.4 Using values

[enum.eq]
`==` and `!=` on two values of the same enum compare the variant and then the payloads structurally
([expr.compare.eq]). Values of different enums are E101 (R006 at run time). Enums are not `Ord`: `<`, `<=`, `>` and `>=`
on enum values are E105 (R006 at run time). An enum is `Eq` as described in [types.bound.eq.enum].

[enum.show]
A variant with no payload prints as its name, `Empty`; a variant with a payload prints as
`Circle(1.5)` or `Rect(2.0, 3.0)`, with the payload in its printed form inside values
([builtins.show]).

[enum.pattern]
The pattern `V(p1, ..., pn)` matches a value of variant `V` whose payload values match `p1` to `pn`,
binding the names in them. For a variant with no payload the pattern is `V` (or `V()`). A pattern with
the wrong number of sub-patterns is error E002 ("variant `V` holds N value(s), but the pattern has
M"). A name in a pattern that starts with an uppercase letter and is not a variant, `Ok`, `Err`, `Some`
or `None` is error E024 ("unknown variant"), with a "did you mean" fix or a note listing the kinds of
pattern.

```drics
enum Shape {
    Circle(Float),
    Rect(Float, Float),
    Empty,
}

fn area(s: Shape) -> Float {
    match s {
        Circle(r) => 3.14 * r * r,
        Rect(w, h) => w * h,
        Empty => 0.0,
    }
}

fn main() uses Io {
    print(area(Rect(2.0, 3.0))) // output: 6.0
}
```

[enum.exhaustive]
In a `match` without a catch-all arm ([expr.match.exhaustive] rule 1), if any arm is a variant pattern
of a declared variant, the enum of the first such arm decides: every variant of that enum must have an
arm whose sub-patterns are all irrefutable: `_`, names, or, since 0.8.1, tuples of these, as in
`P((x, _))` ([expr.match.exhaustive.partial]). The first variant without one, in declaration order, is
reported as E009, written as `V` or `V(_, _)`, with a fix to add an arm for it. Arms naming variants
of another enum are not checked. If every variant pattern names an unknown variant, only E024 is
reported, not E009.

```drics
enum Color { Red, Green, Blue }

fn code(c: Color) -> Int {
    match c { Red => 1, Green => 2 } // error: E009
}
```

The `match` is E009, "`Blue` is missing", with the fix "add an arm `Blue => ...`".
