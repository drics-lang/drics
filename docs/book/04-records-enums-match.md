# 4. Records, enums and `match`

Drics has two ways to define your own types: **records** (a value with named fields) and
**enums** (a value that is one of several variants). There are no classes, methods or
inheritance: you write plain functions that take these values.

## Records

```drics
type Item {
    name: Str
    price: Int
    qty: Int
}

fn line_total(item: Item) -> Int {
    item.price * item.qty
}

fn main() uses Io {
    let pen = Item { name: "pen", price: 150, qty: 2 }
    print(line_total(pen)) // output: 300
    print(pen)             // output: Item { name: "pen", price: 150, qty: 2 }
}
```

Fields are written one per line, or with commas on one line: `type Point { x: Int, y: Int }`.
Every field must be given when you build a record. When a variable has the field's name, you can
write it once:

```drics
type Point {
    x: Int
    y: Int
}

fn main() uses Io {
    let x = 3
    let y = 4
    let p = Point { x, y }
    print(p == Point { x: 3, y: 4 }) // output: true
}
```

Records compare with `==` field by field, and sort by their fields in the order they are declared.

### Changing a record

A record is a value, like everything in Drics. To change a field, the variable must be `let mut`:

```drics
type Task {
    title: Str
    done: Bool
}

fn finish(t: Task) -> Task {
    let mut copy = t
    copy.done = true
    copy
}

fn main() uses Io {
    let t = Task { title: "write book", done: false }
    let d = finish(t)
    print(t.done) // output: false
    print(d.done) // output: true
}
```

`finish` cannot change the caller's `t`; it returns a new task. There is no `..spread` syntax for
copying a record with a few changes; copy it into a `let mut` and assign the fields, as above.

A common mistake from other languages is to take an item out of a list, change it, and expect the
list to change. Drics warns:

```drics
type Task { title: Str, done: Bool }

fn main() uses Io {
    let mut tasks = [Task { title: "a", done: false }]
    let mut t = tasks[0]
    t.done = true // warning: W008
    print(tasks)
}
```

The fix is to write it back: `tasks[0] = t`, or to change it in place: `tasks[0].done = true`.

## Enums

An enum's variants may carry values:

```drics
enum Shape {
    Circle(Float),
    Rect(Float, Float),
    Empty,
}

fn area(s: Shape) -> Float {
    match s {
        Circle(r) => 3.14159 * r * r,
        Rect(w, h) => w * h,
        Empty => 0.0,
    }
}

fn main() uses Io {
    print(area(Rect(2.0, 3.0))) // output: 6.0
    print([Circle(1.0), Empty]) // output: [Circle(1.0), Empty]
}
```

Variants are used by their bare name: `Circle(1.0)`, not `Shape.Circle` or `Shape::Circle`. So
variant names are global, and two enums cannot share one:

```drics
enum Color { Red, Green }

enum Light { Red, Off } // error: E011
```

An enum with no payloads fits on one line: `enum Status { Open, Done }`.

## `match`

`match` picks the first arm whose pattern fits, and it must cover every case. Leaving one out is an
error that names the missing case:

```drics
enum Shape {
    Circle(Float),
    Rect(Float, Float),
    Empty,
}

fn area(s: Shape) -> Float {
    match s { // error: E009
        Circle(r) => 3.14159 * r * r,
        Rect(w, h) => w * h,
    }
}
```

This is what makes enums safe to change: add a variant, and `drics check` lists every `match`
that has to handle it.

Patterns can be literals, `_` (anything), a name (anything, and bind it), variants, tuples, and
alternatives joined with `|`:

```drics
fn describe(n: Int) -> Str {
    match n {
        0 => "zero",
        1 | 2 | 3 => "small",
        other => "big: ${other}",
    }
}

fn quadrant(p: (Int, Int)) -> Str {
    match p {
        (0, 0) => "origin",
        (0, _) | (_, 0) => "on an axis",
        _ => "somewhere",
    }
}

fn main() uses Io {
    print(describe(2))      // output: small
    print(describe(40))     // output: big: 40
    print(quadrant((0, 5))) // output: on an axis
}
```

Patterns nest, so `Ok(Some(x))`, `Ok(None)` and `Err(_)` together cover a `Result<Option<T>, E>`.

**There are no match guards** (`n if n > 0 => ...`). Put an `if` inside the arm instead:

```drics
fn sign(n: Int) -> Str {
    match n {
        0 => "zero",
        x => if x > 0 { "positive" } else { "negative" },
    }
}

fn main() uses Io {
    print(sign(-4)) // output: negative
}
```

An arm can also be a statement, such as `return`, `continue` or an assignment:

```drics
fn first_bad(items: List<Str>) -> Option<Str> {
    for s in items {
        match s.parse_int() {
            Ok(_) => continue,
            Err(_) => return Some(s),
        }
    }
    None
}

fn main() uses Io {
    print(first_bad(["1", "2", "x", "y"])) // output: Some("x")
}
```

## `if let`

When you care about only one case, `if let` is shorter than a `match`:

```drics
fn main() uses Io {
    let ages = [("ada", 36)]
    if let Some(entry) = ages.first() {
        print("${entry.0} is ${entry.1}") // output: ada is 36
    } else {
        print("nobody")
    }
}
```

## Generic records and enums

Records and enums take type parameters, just like functions. An enum may contain itself, which
is how you build trees:

```drics
type Pair<A, B> {
    first: A
    second: B
}

enum Tree<T> {
    Leaf,
    Node(Tree<T>, T, Tree<T>),
}

fn insert(t: Tree<Int>, v: Int) -> Tree<Int> {
    match t {
        Leaf => Node(Leaf, v, Leaf),
        Node(l, x, r) => if v < x { Node(insert(l, v), x, r) } else { Node(l, x, insert(r, v)) },
    }
}

fn to_list(t: Tree<Int>) -> List<Int> {
    match t {
        Leaf => [],
        Node(l, x, r) => to_list(l) + [x] + to_list(r),
    }
}

fn main() uses Io {
    let mut t = Leaf
    for v in [5, 2, 8, 1] {
        t = insert(t, v)
    }
    print(to_list(t)) // output: [1, 2, 5, 8]
    let p = Pair { first: "a", second: 1 }
    print(p.second) // output: 1
}
```

Enums cannot be map keys, and they are not `Ord`, so `sort` does not take a list of them; sort by a
key with `sort_by` instead.
