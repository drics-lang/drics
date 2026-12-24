# Drics traps

The mistakes that models trained on Rust, Python and Go make most in Drics, each as the checker
reports it and then the right form. Every example here is checked by
`python3 -I docs/reference/check_reference.py docs/skill/drics/*.md`: a line that ends in
`// error: CODE` must give that code, and every other block must check clean.

## 1. Operators are words

`&&`, `||` and `!` are lexing errors (L007, L008, L009), with an edit that `drics fix` applies.

```drics
fn both(a: Bool, b: Bool) -> Bool {
    a && b // error: L007
}
```

```drics
fn both(a: Bool, b: Bool) -> Bool {
    a and not b or b
}
```

## 2. `result` is reserved

`result` names the return value in `ensures`, so it cannot be a variable or a parameter.

```drics
fn size(xs: List<Int>) -> Int {
    let result = xs.len() // error: E022
    result
}
```

```drics
fn size(xs: List<Int>) -> Int
    ensures result >= 0
{
    let n = xs.len()
    n
}
```

## 3. Methods return new values

A method never changes its receiver, except `push`, `pop`, `insert` and `remove` on a `let mut`
variable. A pure method alone on a line is E032.

```drics
fn sorted(xs: List<Int>) -> List<Int> {
    let mut ys = xs
    ys.sort() // error: E032
    ys
}
```

```drics
fn sorted(xs: List<Int>) -> List<Int> {
    let mut ys = xs
    ys = ys.sort()
    ys.push(0)
    ys
}
```

## 4. Values are copies

Taking an element out of a list copies it; a change to the copy is lost (W008). Write it back.

```drics
type Task {
    done: Bool
}

fn finish_first(tasks: List<Task>) -> List<Task> {
    let mut all = tasks
    let mut t = all[0]
    t.done = true // warning: W008
    all
}
```

```drics
type Task {
    done: Bool
}

fn finish_first(tasks: List<Task>) -> List<Task> {
    let mut all = tasks
    let mut t = all[0]
    t.done = true
    all[0] = t
    all
}
```

## 5. Parameters are immutable

```drics
fn next(n: Int) -> Int {
    n += 1 // error: E004
    n
}
```

```drics
fn next(n: Int) -> Int {
    let mut m = n
    m += 1
    m
}
```

## 6. Every effect is declared

A function that prints declares `uses Io`, and so does each function that calls it (E003, with an
edit). Tests too: `test "reads" uses File { ... }`.

```drics
fn greet(name: Str) {
    print("hello, ${name}") // error: E003
}
```

```drics
fn greet(name: Str) uses Io {
    print("hello, ${name}")
}
```

## 7. No implicit conversions

```drics
fn half(n: Int) -> Float {
    n / 2.0 // error: E101
}
```

```drics
fn half(n: Int) -> Float {
    n.to_float() / 2.0
}
```

## 8. Names that do not exist

`unwrap()`, `to_string()`, `len(xs)` and `assert` are not Drics (E015, E014). Use `match`, `?`
or `unwrap_or(d)`; `to_str()`; `xs.len()`; `expect cond`.

```drics
fn show(o: Option<Int>) -> Str {
    o.unwrap().to_string() // error: E015
}
```

```drics
fn show(o: Option<Int>) -> Str {
    o.unwrap_or(0).to_str()
}

test "show" {
    expect show(None) == "0"
    expect show(Some(4)).len() == 1
}
```

## 9. Variants are bare names

Write `Circle(r)`, not `Shape::Circle(r)` or `Shape.Circle(r)`; enum variants are separated by
commas, and a `match` has no guards (put an `if` in the arm).

```drics
enum Shape {
    Circle(Float),
    Empty,
}

fn area(s: Shape) -> Float {
    match s {
        Circle(r) => {
            if r < 0.0 {
                return 0.0
            }
            3.14 * r * r
        },
        Empty => 0.0,
    }
}
```

## 10. A module's effects have a budget

In a package, `drics.toml` can forbid effects in a module (`"pricing" = []`), and a call that
breaks the budget is E610, with the call path. Do not edit `drics.toml` to pass the check: do the
effect in a module that is allowed it, such as `main`, and pass the value in. `drics capabilities
main.drc` shows each module's budget and what uses it.
