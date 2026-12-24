"""DricsBench 200 specs, batch B (076-091): data transformation, records and enums modelling, Option."""
from lib200 import task, ex, Err


def E(c, a):
    return {"category": c, "amount": a}


def L(sku, qty, unit):
    return {"sku": sku, "qty": qty, "unit_cents": unit}


def S(name, points, time):
    return {"name": name, "points": points, "time": time}


def K(sku, qty):
    return {"sku": sku, "qty": qty}


def SA(region, month, amount):
    return {"region": region, "month": month, "amount": amount}


def EV(i, ts, p):
    return {"id": i, "ts": ts, "payload": p}


def ST(name, score):
    return {"name": name, "score": score}


def LA(v, d):
    return {"value": v, "depth": d}


def leaf(n):
    return ("Leaf", n)


def node(*cs):
    return ("Node", list(cs))


def num(n):
    return ("Num", n)


def text(s):
    return ("Text", s)


def arr(*xs):
    return ("Arr", list(xs))


def obj(**kw):
    return ("Obj", dict(kw))


DOC = obj(name=text("box"), size=num(3),
          items=arr(obj(id=num(7), tags=arr(text("a"), text("b"))), num(-2), arr()),
          meta=obj(**{"": num(1), "0": text("zero"), "x.y": num(9)}))

DEEP = leaf(0)
for _i in range(1, 60):
    DEEP = node(leaf(_i), DEEP) if _i % 2 else node(DEEP)

SPECS = [
task("076-group-by-category", "Group amounts by category", "easy",
     "fn group_by_category(entries: List<Entry>) -> Map<Str, List<Int>>",
     """Return a map from each category that appears in entries to the list of its amounts, in the
order the entries appear. Categories are compared exactly (case matters, and "" is a category like
any other). An empty list gives an empty map.""",
     [ex([E("food", 5), E("rent", 900), E("food", 7)], expected={"food": [5, 7], "rent": [900]}),
      ex([], expected={}),
      ex([E("a", 1), E("b", -2), E("a", 3), E("a", 0)], expected={"a": [1, 3, 0], "b": [-2]}),
      ex([E("x", 3), E("X", 4), E("x", 3)]),
      ex([E("", 1), E("", 2)]),
      ex([E("k" + str(i % 7), i) for i in range(50)]),
      ex([E("x", 3), E("X", 4), E("x", -3)])],
     types=["type Entry {\n    category: Str\n    amount: Int\n}"],
     tags=["records", "maps", "grouping"]),

task("077-invoice-total", "Invoice total with discounts", "medium",
     "fn invoice_total(lines: List<Line>, coupon: Str) -> Result<Int, Str>",
     """Compute the total of an invoice in cents.

First check every line, in order, and report the first problem: a qty below 1 gives
<<errv:line N: bad quantity>> and otherwise a unit_cents below 0 gives <<errv:line N: bad price>>,
where N is the 1-based line number.

The total of a line is qty * unit_cents; a line with qty of 10 or more gets 10% off, so its total is
qty * unit_cents * 9 / 10 rounded down. The subtotal is the sum of the line totals.

Then apply the coupon: "" (no coupon) leaves the subtotal unchanged; "SAVE5" takes 500 off, but only
if the subtotal is at least 5000; "HALF" makes the total the subtotal divided by 2, rounded down. Any
other coupon gives <<errv:unknown coupon CODE>>, where CODE is the coupon as given (coupons are
case-sensitive); the coupon is checked only after all lines are valid. No lines gives a subtotal of
0.""",
     [ex([L("pen", 2, 150), L("pad", 1, 399)], "", expected=699),
      ex([L("pen", 10, 155), L("ink", 4, 1000)], "SAVE5", expected=4895),
      ex([L("pen", 1, 100), L("pad", 0, 50), L("cup", 1, -1)], "", expected=Err("line 2: bad quantity")),
      ex([L("a", 1, -5), L("b", -1, 5)], "BOGUS"),
      ex([L("a", 1, 5)], "save5"),
      ex([], ""), ex([], "SAVE5"), ex([], "HALF"),
      ex([L("a", 9, 555), L("b", 10, 555), L("c", 11, 7)], "HALF"),
      ex([L("a", 1, 5000)], "SAVE5"), ex([L("a", 1, 4999)], "SAVE5"),
      ex([L("free", 3, 0), L("x", 1, -1)], "HALF")],
     types=["type Line {\n    sku: Str\n    qty: Int\n    unit_cents: Int\n}"],
     tags=["records", "result", "validation"]),

task("078-top-k-players", "Top k players by best score", "medium",
     "fn top_k(scores: List<Score>, k: Int) -> List<Str>",
     """Each score is one game by a player: points (higher is better) and time in seconds (lower is
better). A player may have several scores; only their best one counts: the one with the most points,
and among those the lowest time. Rank the players by their best score: more points first, then lower
time, then name in ascending code-point order. Return the names of the first k players in rank
order, or all of them if there are fewer than k. k is never negative; k of 0 or an empty list gives an
empty list.""",
     [ex([S("ann", 50, 30), S("bob", 70, 40), S("cy", 50, 20)], 2, expected=["bob", "cy"]),
      ex([S("ann", 50, 30), S("ann", 90, 99), S("bob", 90, 50)], 5, expected=["bob", "ann"]),
      ex([], 3, expected=[]),
      ex([S("b", 10, 5), S("a", 10, 5), S("c", 10, 4)], 3),
      ex([S("z", 1, 1)], 0),
      ex([S("x", 5, 9), S("x", 5, 3), S("y", 5, 4), S("x", 4, 1)], 2),
      ex([S("Bo", 3, 3), S("bo", 3, 3), S("al", 3, 3)], 10),
      ex([S("p" + str(i % 13), (i * 37) % 101, (i * 11) % 17) for i in range(80)], 6)],
     types=["type Score {\n    name: Str\n    points: Int\n    time: Int\n}"],
     tags=["records", "sorting", "maps"]),

task("079-flatten-tree", "Flatten a tree", "medium",
     "fn flatten(t: Tree) -> List<LeafAt>",
     """A Node has any number of children. Return one LeafAt for every leaf of the tree, left to
right (depth-first, children in order), giving its value and its depth: the root is at depth 0, and
the children of a node at depth d are at depth d + 1 (so a tree that is a single Leaf gives one
LeafAt with depth 0). A Node with no children contributes nothing.""",
     [ex(node(leaf(1), node(leaf(2), leaf(3)), leaf(4)),
         expected=[LA(1, 1), LA(2, 2), LA(3, 2), LA(4, 1)]),
      ex(node(node(), node(node(leaf(7)))), expected=[LA(7, 3)]),
      ex(leaf(-5), expected=[LA(-5, 0)]),
      ex(node()), ex(node(node(), node(), leaf(0), node(leaf(0)))), ex(node(node(node()), leaf(1))),
      ex(DEEP), ex(node(*[node(leaf(i), node(leaf(-i))) for i in range(12)]))],
     types=["enum Tree {\n    Leaf(Int),\n    Node(List<Tree>),\n}",
            "type LeafAt {\n    value: Int\n    depth: Int\n}"],
     variant_fields={"Leaf": ["value"], "Node": ["children"]},
     tags=["recursive-enum", "recursion"]),

task("080-shape-areas", "Areas of shapes", "easy",
     "fn largest_index(shapes: List<Shape>) -> Option<Int>",
     """The area of Square(side) is side * side, of Rect(width, height) is width * height, and of
Tri(base, height) is base * height / 2 rounded down. All dimensions are 0 or more. Return <<some:I>>,
where I is the 0-based index of the shape with the largest area (the first such shape if several
share it), or <<none>> for an empty list.""",
     [ex([("Square", 3), ("Rect", 2, 5), ("Tri", 3, 3)], expected=1),
      ex([("Tri", 4, 5), ("Rect", 2, 5), ("Square", 1)], expected=0),
      ex([], expected=None),
      ex([("Tri", 1, 1), ("Square", 0), ("Tri", 3, 1)]),
      ex([("Square", 0), ("Rect", 0, 9)]),
      ex([("Square", 1000), ("Rect", 999, 1001), ("Tri", 2001, 999)]),
      ex([("Square", 0)]),
      ex([("Rect", 1, 3), ("Tri", 3, 3), ("Square", 2), ("Rect", 4, 1)]),
      ex([("Tri", 5, 3), ("Tri", 3, 5), ("Tri", 2, 8)])],
     types=["enum Shape {\n    Square(Int),\n    Rect(Int, Int),\n    Tri(Int, Int),\n}"],
     variant_fields={"Square": ["side"], "Rect": ["width", "height"], "Tri": ["base", "height"]},
     tags=["enums", "option"]),

task("081-letter-grades", "Letter grades", "easy",
     "fn letter_grades(students: List<Student>) -> Result<Map<Str, Grade>, Str>",
     """Return a map from each student's name to their grade: a score of 90 to 100 is A, 80 to 89 is
B, 70 to 79 is C, 60 to 69 is D and 0 to 59 is F. Check the students in order and report the first
problem: a score outside 0 to 100 gives <<errv:bad score for NAME>>; otherwise a name that already
appeared earlier in the list gives <<errv:duplicate NAME>>. Names are compared exactly. An empty list
gives an empty map.""",
     [ex([ST("ann", 93), ST("bob", 59), ST("cy", 80)], expected={"ann": "A", "bob": "F", "cy": "B"}),
      ex([ST("ann", 70), ST("ann", 101)], expected=Err("bad score for ann")),
      ex([], expected={}),
      ex([ST("a", 100), ST("b", 0), ST("c", 69), ST("d", 60), ST("e", 79), ST("f", 89), ST("g", 90)]),
      ex([ST("x", 50), ST("y", 60), ST("x", 70), ST("z", -1)]),
      ex([ST("x", 50), ST("X", 60)]),
      ex([ST("q", -1)]),
      ex([ST("s" + str(i), i) for i in range(101)])],
     types=["enum Grade {\n    A,\n    B,\n    C,\n    D,\n    F,\n}",
            "type Student {\n    name: Str\n    score: Int\n}"],
     tags=["records", "enums", "maps", "result"]),

task("082-merge-inventory", "Merge two inventories", "medium",
     "fn merge_inventory(a: List<Stock>, b: List<Stock>) -> Result<List<Stock>, Str>",
     """Merge two stock lists. A sku may appear several times in either list, and a qty may be
negative (a correction). The total of a sku is the sum of all its quantities in both lists. Return
one Stock per sku with its total, sorted by sku in ascending code-point order, leaving out skus whose
total is 0. If any total is negative, <<err:negative stock for SKU>>, naming the smallest such sku in
the same order. Skus are compared exactly. Two empty lists give an empty list.""",
     [ex([K("b", 2), K("a", 1)], [K("b", 3), K("c", 4)], expected=[K("a", 1), K("b", 5), K("c", 4)]),
      ex([K("x", 5), K("y", 1)], [K("x", -5), K("y", 1)], expected=[K("y", 2)]),
      ex([K("q", 1), K("p", -2)], [K("r", -1), K("p", 1)], expected=Err("negative stock for p")),
      ex([], []), ex([], [K("a", 0)]), ex([K("A", 1), K("a", 2)], [K("A", -1)]),
      ex([K("z", 3), K("z", 3), K("z", -6)], []),
      ex([K("s" + str(i % 9), i) for i in range(30)], [K("s" + str(i % 4), -i) for i in range(10)]),
      ex([K("m", 1)], [K("m", -2), K("n", -1)])],
     types=["type Stock {\n    sku: Str\n    qty: Int\n}"],
     tags=["records", "maps", "sorting", "result"]),

task("083-pivot-sales", "Pivot sales by region and month", "hard",
     "fn pivot(sales: List<Sale>, months: Int) -> Result<List<PivotRow>, Str>",
     """Pivot sales into one row per region. Months are numbered 1 to months.

Errors: months below 1 gives <<errv:no months>>. Otherwise check the sales in order and report the
first problem: a month outside 1 to months gives <<errv:sale N: bad month>>, and otherwise a negative
amount gives <<errv:sale N: negative amount>>, where N is the 1-based position of the sale.

Each row has the region, cells (a list with one number per month: the sum of that region's amounts in
month 1, 2, ...), and total (the sum of its cells). Sort the rows by total, largest first, then by region in
ascending code-point order. After them comes one more row with region "*", whose cells and total
are the sums over all sales. Regions are compared exactly. With no sales the result is just the "*"
row, with all cells 0.""",
     [ex([SA("east", 1, 10), SA("west", 2, 30), SA("east", 2, 5)], 2,
         expected=[{"region": "west", "cells": [0, 30], "total": 30},
                   {"region": "east", "cells": [10, 5], "total": 15},
                   {"region": "*", "cells": [10, 35], "total": 45}]),
      ex([], 3, expected=[{"region": "*", "cells": [0, 0, 0], "total": 0}]),
      ex([SA("a", 1, 5), SA("b", 4, 1), SA("c", 1, -1)], 3, expected=Err("sale 2: bad month")),
      ex([SA("a", 1, 5)], 0), ex([SA("a", 0, -5)], 2), ex([SA("a", 1, 5), SA("a", 1, -5)], 1),
      ex([SA("b", 1, 7), SA("a", 2, 7), SA("c", 1, 0)], 2),
      ex([SA("N", 1, 1), SA("n", 1, 1), SA("n", 1, 1)], 1),
      ex([SA("r" + str(i % 6), i % 12 + 1, i * 3) for i in range(70)], 12)],
     types=["type Sale {\n    region: Str\n    month: Int\n    amount: Int\n}",
            "type PivotRow {\n    region: Str\n    cells: List<Int>\n    total: Int\n}"],
     tags=["records", "maps", "sorting", "result"]),

task("084-keep-latest", "Keep the latest event per id", "medium",
     "fn keep_latest(events: List<Event>) -> List<Event>",
     """For each id, keep only its latest event: the one with the largest ts; if several share the
largest ts, the one that appears last in the list. Return the kept events sorted by ts ascending, and
events with equal ts by id in ascending code-point order. Ids are compared exactly. An empty list
gives an empty list.""",
     [ex([EV("a", 1, "x"), EV("b", 2, "y"), EV("a", 3, "z")], expected=[EV("b", 2, "y"), EV("a", 3, "z")]),
      ex([EV("k", 5, "first"), EV("k", 5, "second"), EV("k", 4, "old")], expected=[EV("k", 5, "second")]),
      ex([], expected=[]),
      ex([EV("b", 7, "1"), EV("a", 7, "2"), EV("c", 1, "3")]),
      ex([EV("A", 1, "p"), EV("a", 0, "q")]),
      ex([EV("x", 9, "late"), EV("x", 2, "early")]),
      ex([EV("e" + str(i % 7), (i * 13) % 10, "p" + str(i)) for i in range(60)]),
      ex([EV("solo", -3, "")]),
      ex([EV("a", 2, "p"), EV("b", 1, "q"), EV("a", 2, "r"), EV("b", 1, "s"), EV("b", 0, "t")])],
     types=["type Event {\n    id: Str\n    ts: Int\n    payload: Str\n}"],
     tags=["records", "maps", "sorting"]),

task("085-lowest-common-manager", "Lowest common manager", "hard",
     "fn lowest_common(managers: Map<Str, Str>, a: Str, b: Str) -> Option<Str>",
     """managers maps each employee to their direct manager; a person who is not a key has no manager.
The chain of a person X is the list that starts with X, then X's manager, then that person's manager,
and so on up to a person with no manager. X has no chain if X appears nowhere in managers (neither as
a key nor as a value), or if following managers from X ever reaches a person already in X's chain (a
cycle, including someone who is their own manager).

Return <<some:P>>, where P is the first person in a's chain who is also in b's chain (so a itself if a
is in b's chain). Return <<none>> if a or b has no chain, or if the two chains share nobody. Names
are compared exactly.""",
     [ex({"ann": "bob", "bob": "cy", "dan": "cy"}, "ann", "dan", expected="cy"),
      ex({"ann": "bob", "bob": "cy"}, "cy", "ann", expected="cy"),
      ex({"ann": "bob", "x": "y"}, "ann", "x", expected=None),
      ex({"ann": "bob", "bob": "cy"}, "ann", "bob"), ex({"ann": "bob"}, "ann", "ann"),
      ex({"ann": "bob"}, "ann", "nobody"),
      ex({"me": "me", "you": "me"}, "you", "you"),
      ex({"ann": "bob", "bob": "ann", "c": "ann"}, "c", "c"),
      ex({"a": "b", "b": "c", "c": "d", "d": "b", "e": "c"}, "e", "e"),
      ex({"Ann": "boss", "ann": "Boss"}, "Ann", "ann"),
      ex({"e" + str(i): "e" + str(i // 2) for i in range(1, 64)}, "e37", "e45"),
      ex({"e" + str(i): "e" + str(i // 2) for i in range(1, 64)}, "e40", "e5")],
     tags=["maps", "option", "graphs"]),

task("086-histogram-buckets", "Histogram buckets", "easy",
     "fn histogram(values: List<Int>, width: Int) -> Map<Int, Int>",
     """Count the values in buckets of the given width. The bucket of a value v is the largest multiple
of width that is less than or equal to v, so with width 10, 0 to 9 go to bucket 0, 10 to 19 to
bucket 10, and -1 to -10 to bucket -10 (careful: this is not rounding toward zero). Return a map from
each bucket that holds at least one value to its count; an empty list gives an empty map.
<<requires:width > 0>>""",
     [ex([1, 5, 12, 19, 20], 10, expected={0: 2, 10: 2, 20: 1}),
      ex([-1, -10, -11, 0], 10, expected={-10: 2, -20: 1, 0: 1}),
      ex([4, 4, 4], 0, fails=True),
      ex([], 5), ex([7, -7, 0, 3], 1), ex([99, 100, 101], 100), ex([-3, 3], 3),
      ex([(i * 7919) % 1000 - 500 for i in range(200)], 64), ex([1], -2, fails=True)],
     contracts=["requires"], tags=["maps", "arithmetic", "contracts"]),

task("087-value-path", "Look up a path in a value tree", "hard",
     "fn value_at(v: Value, path: Str) -> Option<Value>",
     """A Value is a number, a text, an array or an object. Follow path from v and return
<<some:the value found>> or <<none>>. The empty
path gives v itself. Otherwise path is split on "." into segments (so "a..b" has an empty middle
segment), and each segment steps into the current value: in an Obj it selects the entry whose key
equals the segment exactly (any key, including "" and digits); in an Arr it selects an element by
0-based index, where the segment must be "0" or a run of ASCII digits not starting with 0, less than
the array's length (anything else, such as "-1", "01" or "+1", finds nothing); a Num or a Text has
nothing inside. If any step finds nothing, the result is <<none>>. Segments are at most 18 characters
long.""",
     [ex(DOC, "items.0.tags.1", expected=text("b")),
      ex(DOC, "items.3", expected=None),
      ex(arr(num(4), text("t")), "", expected=arr(num(4), text("t"))),
      ex(DOC, "meta.0"), ex(DOC, "meta."), ex(DOC, "meta.x.y"), ex(DOC, "items.01"),
      ex(DOC, "size.0"), ex(DOC, "items.999999999999999999"),
      ex(arr(num(1)), "+0"), ex(arr(), "0"),
      ex(arr(arr(arr(text("deep")))), "0.0.0")],
     types=["enum Value {\n    Num(Int),\n    Text(Str),\n    Arr(List<Value>),\n    Obj(Map<Str, Value>),\n}"],
     variant_fields={"Num": ["n"], "Text": ["s"], "Arr": ["items"], "Obj": ["entries"]},
     tags=["recursive-enum", "option", "maps", "parsing"]),

task("088-matrix-spiral", "Matrix in spiral order", "medium",
     "fn spiral_order(grid: List<List<Int>>) -> Result<List<Int>, Str>",
     """Return the elements of the grid in clockwise spiral order: the top row left to right, then the
right column downward, then the bottom row right to left, then the left column upward, then the same
again on the remaining inner grid, until every element has been taken exactly once. If the rows do
not all have the same length, <<err:ragged grid>>. A grid with no rows, or whose rows are all empty,
gives an empty list.""",
     [ex([[1, 2, 3], [4, 5, 6], [7, 8, 9]], expected=[1, 2, 3, 6, 9, 8, 7, 4, 5]),
      ex([[1, 2, 3, 4], [5, 6, 7, 8]], expected=[1, 2, 3, 4, 8, 7, 6, 5]),
      ex([[1, 2], [3]], expected=Err("ragged grid")),
      ex([]), ex([[], []]), ex([[7]]), ex([[1], [2], [3], [4]]), ex([[1, 2, 3, 4, 5]]),
      ex([[1, 2], [3, 4], [5, 6], [7, 8], [9, 10]]),
      ex([[r * 7 + c for c in range(7)] for r in range(6)]), ex([[1], []])],
     tags=["lists", "matrix", "result"]),

task("089-running-balance", "Running balance", "medium",
     "fn running_balance(start: Int, txns: List<Txn>) -> Result<List<Int>, Str>",
     """Apply the transactions to an account that starts with start cents (start is 0 or more) and
return the balance after each transaction. Deposit(amount) adds amount. Withdraw(amount) subtracts
amount, and a withdrawal of more than 1000 also costs a fee of 25 at the same time. Fee subtracts
25. Check each transaction in order, and stop at the first problem: a Deposit or Withdraw whose
amount is 0 or less gives <<errv:bad amount at txn N>>; otherwise a transaction that would leave the
balance below 0 gives <<errv:overdraft at txn N>>, where N is the 1-based position of the
transaction. No transactions gives an empty list.""",
     [ex(100, [("Deposit", 50), ("Withdraw", 30), "Fee"], expected=[150, 120, 95]),
      ex(2000, [("Withdraw", 1001), ("Withdraw", 1000)], expected=Err("overdraft at txn 2")),
      ex(0, [], expected=[]),
      ex(1025, [("Withdraw", 1000), ("Withdraw", 25)]),
      ex(1026, [("Withdraw", 1001)]), ex(1025, [("Withdraw", 1001)]),
      ex(10, ["Fee"]), ex(25, ["Fee", ("Deposit", 0)]), ex(5, [("Withdraw", -3)]),
      ex(0, [("Deposit", 3000), ("Withdraw", 1500), "Fee", "Fee", ("Withdraw", 1400)]),
      ex(0, [("Deposit", i + 1) if i % 3 else "Fee" for i in range(1, 30)])],
     types=["enum Txn {\n    Deposit(Int),\n    Withdraw(Int),\n    Fee,\n}"],
     variant_fields={"Deposit": ["amount"], "Withdraw": ["amount"], "Fee": []},
     tags=["enums", "result", "fold"]),

task("090-normalize-phone", "Normalize a phone number", "easy",
     "fn normalize_phone(text: Str) -> Result<Str, Str>",
     """Normalize a phone number to "+" followed by its digits only. The text may contain ASCII digits,
spaces and the separators "-", ".", "(" and ")" anywhere, and a "+" only as its very first character;
any other character, or a "+" anywhere else, gives <<errv:bad character>> (this is checked first,
over the whole text). Then, with D the digits in order: if the text starts with "+", D must have 8 to
15 digits and the result is "+" then D; otherwise D must be 10 digits (the result is "+1" then D) or 11
digits starting with 1 (the result is "+" then D). Any other number of digits gives
<<errv:bad length>>.""",
     [ex("(415) 555-0100", expected="+14155550100"),
      ex("+44 20 7946 0958", expected="+442079460958"),
      ex("555-0100 x12", expected=Err("bad character")),
      ex("2415550100 "), ex("24155501000"), ex(""), ex("12+3"),
      ex("+1234567"), ex("+123456789012345"), ex("+1234567890123456"), ex("++12345678"),
      ex("415555010")],
     tags=["strings", "parsing", "result"]),

task("091-day-of-week", "Day of the week", "hard",
     "fn day_of_week(date: Str) -> Result<Weekday, Str>",
     """Check a date written "YYYY-MM-DD" and return its day of the week in the
Gregorian calendar (2000-01-01 was a Saturday). Report the first of these problems: the text is not
exactly 10 characters with "-" at positions 4 and 7 (0-based) and ASCII digits everywhere else gives
<<errv:bad format>>; a year below 1583 gives <<errv:bad year>>; a month outside 01 to 12 gives
<<errv:bad month>>; a day below 01 or beyond the last day of that month (February has 29 days in a
leap year, else 28) gives <<errv:bad day>>. A leap year is one divisible by 4 but not by 100, or
divisible by 400.""",
     [ex("2000-01-01", expected="Saturday"),
      ex("2024-02-29", expected="Thursday"),
      ex("2023-02-29", expected=Err("bad day")),
      ex("1583-01-01"), ex("1582-12-31"), ex("9999-12-31"), ex("1900-02-29"),
      ex("2026-13-01"), ex("2026-04-31"),
      ex("0000-99-99"),
      ex("2400-02-29"), ex(" 2026-01-1")],
     types=["enum Weekday {\n    Monday,\n    Tuesday,\n    Wednesday,\n    Thursday,\n    Friday,\n    Saturday,\n    Sunday,\n}"],
     tags=["enums", "dates", "result", "validation"]),
]
