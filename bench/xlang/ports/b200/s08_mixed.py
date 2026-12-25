"""DricsBench 200 specs, batch H (171-200): areas the first 170 tasks cover thinly. Bits without
bit operators, number theory, geometry with Float, encodings and compression, trees of prefixes,
heaps, monotonic stacks, Fenwick trees, graph algorithms (Bellman-Ford, bridges), calendars (cron),
seeded generation, symbolic algebra on a recursive enum, contracts with `ensures` (and invariants
checked by both `requires` and `ensures`), generic code shared by Int and Str, and effects
(File, Env, Clock, Random) around pure cores. 6 easy and 12 medium (tier 1), 12 hard (4 tier 1, 8 tier 2)."""
from lib200 import task, ex, Err

FAR = 4_000_000_000_000  # a time in ms far in the future (year 2096)


def P(x, y):
    return {"x": x, "y": y}


def S(a, b):
    return {"start": a, "end": b}


def CE(key, stored_at, ttl):
    return {"key": key, "stored_at": stored_at, "ttl": ttl}


def E(s, d, c):
    return {"src": s, "dst": d, "cost": c}


def L(a, b):
    return {"a": a, "b": b}


def TK(o, n, c):
    return {"offset": o, "length": n, "next": c}


def _lcg_words(n, seed, alphabet, lo, hi):
    out, s = [], seed
    for _ in range(n):
        s = s * 48271 % 2147483647
        k = lo + s % (hi - lo + 1)
        w = ""
        for _ in range(k):
            s = s * 48271 % 2147483647
            w += alphabet[s % len(alphabet)]
        out.append(w)
    return out


def _lcg_ints(n, seed, lo, hi):
    out, s = [], seed
    for _ in range(n):
        s = s * 48271 % 2147483647
        out.append(lo + s % (hi - lo + 1))
    return out


def _star(n):
    # a polygon with n points around the origin, alternating radii; integer coordinates
    pts = [(1000, 0), (707, 707), (0, 400), (-707, 707), (-1000, 0), (-707, -707), (0, -400), (707, -707)]
    out = []
    for k in range(n):
        x, y = pts[k % 8]
        r = 1 + k // 8
        out.append(P(x * r, y * r))
    return out


# ---------------------------------------------------------------- 190 queries

def ADD(i, d):
    return ("Add", i, d)


def ASG(i, v):
    return ("Assign", i, v)


def SUM(a, b):
    return ("RangeSum", a, b)


def _big_queries(n, q, seed):
    out, s = [], seed
    for _ in range(q):
        s = s * 48271 % 2147483647
        kind = s % 3
        s = s * 48271 % 2147483647
        a = s % n
        s = s * 48271 % 2147483647
        b = s % n
        if kind == 0:
            out.append(ADD(a, b % 2001 - 1000))
        elif kind == 1:
            out.append(ASG(a, b % 1000001 - 500000))
        else:
            out.append(SUM(min(a, b), max(a, b)))
    return out


# ---------------------------------------------------------------- 191 lengths

def _huff_lengths(n):
    # a complete code: n - 1 symbols of lengths 1, 2, ..., n - 1 and one more of length n - 1
    syms = [chr(0x4E00 + k) for k in range(n)]
    d = {syms[k]: k + 1 for k in range(n - 1)}
    d[syms[n - 1]] = n - 1
    return d


def _flat_lengths(bits):
    # 2^bits symbols of length `bits`
    return {chr(0x100 + k): bits for k in range(1 << bits)}


def _bits_of(text, lengths):
    import importlib.util, os
    here = os.path.dirname(os.path.abspath(__file__))
    ref = os.path.join(os.path.dirname(os.path.dirname(here)), "reference", "191-canonical-huffman.py")
    spec = importlib.util.spec_from_file_location("ref191", ref)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    codes = m.canonical_codes(lengths)
    return "".join(codes[c] for c in text)


# ---------------------------------------------------------------- 194 files

def _chain_mk(n):
    lines = ["# a long chain"]
    for k in range(n, 0, -1):
        lines.append(f"t{k}: t{k - 1} lib.c")
    return "\n".join(lines) + "\n"


def _chain_stamps(n, stale):
    lines = ["src 5", "lib.c 3", "t0 10"]
    for k in range(1, n + 1):
        if k != stale:
            lines.append(f"t{k} {100 + k}")
    return "\n".join(lines) + "\n"


BUILD_FILES = {
    "app.mk": "# the app\napp: main.o util.o\nmain.o: main.c util.h\n\nutil.o: util.c util.h\n",
    "stamps.txt": "app 50\nmain.o 40\nutil.o 40\nmain.c 30\nutil.c 45\nutil.h 10\n",
    "fresh.txt": "app 50\nmain.o 40\nutil.o 46\nmain.c 30\nutil.c 45\nutil.h 10\n",
    "nostamp.txt": "main.o 40\nutil.o 46\nmain.c 30\nutil.c 45\nutil.h 10\n",
    "missing-src.txt": "app 50\nmain.o 40\nutil.o 46\nmain.c 30\nutil.h 10\n",
    "bad-stamps.txt": "app 50\n\nmain.o forty\n",
    "dup-stamps.txt": "app 50\nmain.o 40\nutil.o 46\nmain.c 30\nutil.c 45\nutil.h 10\nutil.h  99 \n",
    "cycle.mk": "a: b\nb: c d\nc: e\nd: a\n",
    "cycle-stamps.txt": "e 1\n",
    "diamond.mk": "top: left right\nleft: base\nright: base\nbase: seed\n",
    "diamond-stamps.txt": "top 9\nleft 8\nright 8\nbase 5\nseed 6\n",
    "dup.mk": "a: b\n  # fine\nb:\na: c\n",
    "nocolon.mk": "a: b\nb c\n",
    "badtarget.mk": "a: b\n two words : x\n",
    "empty.txt": "",
    "chain.mk": _chain_mk(700),
    "chain-stamps.txt": _chain_stamps(700, 350),
}

# ---------------------------------------------------------------- 200 expressions


def num(n):
    return ("Num", n)


def var(s):
    return ("Var", s)


def add(a, b):
    return ("Add", a, b)


def mul(a, b):
    return ("Mul", a, b)


def pw(a, k):
    return ("Pow", a, k)


X, Y = var("x"), var("y")
POLY = add(pw(X, 3), mul(num(2), X))  # x^3 + 2 * x


def _deep_sum(n):
    e = X
    for k in range(1, n):
        e = add(e, mul(num(k % 5), pw(X, k % 4)))
    return e


def _deep_prod(n):
    e = X
    for k in range(n):
        e = mul(e, add(X, num(k % 3 - 1)))
    return e


SPECS = [
# ======================================================================== easy
task("171-gray-code", "Gray code sequence", "easy",
     "fn gray_code(n: Int) -> List<Int>",
     """Return the n-bit reflected binary Gray code: a list of 2^n integers that starts at 0, in which
consecutive numbers differ in exactly one binary digit. The sequence for 0 bits is [0]; the sequence
for n bits is the sequence for n - 1 bits, followed by the same sequence in reverse order with 2^(n - 1)
added to each number. So for n = 2 it is [0, 1, 3, 2], and for n = 3 it is [0, 1, 3, 2, 6, 7, 5, 4].
<<requires:0 <= n <= 16>>""",
     [ex(2, expected=[0, 1, 3, 2]), ex(0, expected=[0]), ex(3, expected=[0, 1, 3, 2, 6, 7, 5, 4]),
      ex(1), ex(5), ex(-1, fails=True), ex(16), ex(17, fails=True), ex(10)],
     contracts=["requires"], tags=["bits", "lists", "contracts"]),

task("172-parse-hex-color", "Parse a hex colour", "easy",
     "fn parse_hex_color(s: Str) -> Result<Rgb, Str>",
     """<<types>>Parse a CSS-style hex colour. Surrounding spaces are removed first. The text must then start
with "#", or <<errv:missing #>>. What follows the "#" must be 3 or 6 characters long, or
<<errv:bad length>>, and each of them must be a hex digit (0-9, a-f or A-F), or <<errv:bad digit C>>,
where C is the first character that is not. Six digits are the red, green and blue components, two
digits each; three digits are a short form in which each digit is doubled, so "#fa0" is the same as
"#ffaa00". The checks are made in that order.""",
     [ex("#ff8000", expected={"r": 255, "g": 128, "b": 0}), ex(" #FA0 ", expected={"r": 255, "g": 170, "b": 0}),
      ex("ff8000", expected=Err("missing #")), ex("#12345"), ex("#gg0000"), ex("#"), ex(""), ex("#0aZ"),
      ex("##fff"), ex("#\u00ff\u00ff\u00ff"), ex("#000000"), ex("#AbCdEf"), ex("  #123  "), ex("# 12"),
      ex("#1234567")],
     types=["type Rgb {\n    r: Int\n    g: Int\n    b: Int\n}"],
     tags=["parsing", "records", "result"]),

task("173-file-tail", "The last lines of a file", "easy",
     "fn tail_lines(path: Str, n: Int) -> Result<List<Str>, Str> uses File",
     """Return the last n lines of the text file at path, in file order (all of them if the file has n
lines or fewer; n = 0 gives the empty list). Lines are separated by "\\n"; a final "\\n" does not start
another line, an empty file has no lines, and a "\\r" at the end of a line is removed (so "a\\r\\nb"
has the lines "a" and "b"). Errors: n < 0 gives <<errv:bad count>> (checked before the file is read);
a file that cannot be read gives <<errv:cannot read PATH>>, where PATH is the path as given.""",
     [ex("$DIR/log.txt", 2, expected=["c", "d"]), ex("$DIR/log.txt", 10, expected=["a", "b", "c", "d"]),
      ex("$DIR/nope.txt", 1, expected=Err("cannot read $DIR/nope.txt")),
      ex("$DIR/log.txt", 0), ex("$DIR/nope.txt", -1), ex("$DIR/crlf.txt", 5), ex("$DIR/noend.txt", 1),
      ex("$DIR/empty.txt", 3), ex("$DIR/blank.txt", 2), ex("$DIR/inner-cr.txt", 3), ex("$DIR/big.txt", 3)],
     files={"log.txt": "a\nb\nc\nd\n", "crlf.txt": "x\r\ny\r\n\r\nz", "noend.txt": "one\ntwo",
            "empty.txt": "", "blank.txt": "\n\n\n", "inner-cr.txt": "a\rb\r\nc\r\r\n",
            "big.txt": "".join(f"line {k}\n" for k in range(5000))},
     shown_files=["log.txt"],
     tags=["effects", "file", "result", "strings"]),

task("174-luhn-check", "Luhn checksum", "easy",
     "fn luhn_valid(s: Str) -> Bool",
     """Check a number with the Luhn algorithm, as used for card numbers. Spaces anywhere in s are
ignored. If any other character is not an ASCII digit (0-9), or there are fewer than 2 digits, return
<<false>>. Otherwise, starting from the rightmost digit, double every second digit (the second from the
right, the fourth from the right, and so on), subtracting 9 from any doubled value above 9, and add up
all the digits (doubled or not). The number is valid, <<true>>, when that sum is a multiple of 10.""",
     [ex("4539 3195 0343 6467", expected=True), ex("8273 1232 7352 0569", expected=False), ex("0", expected=False),
      ex(" 0 0 "), ex("059"), ex("055a 444 285"), ex("-1"), ex(""), ex("      "), ex("091"),
      ex("\uff11\uff18"), ex("18"), ex("79927398713"), ex("79927398710"), ex("4" * 999 + "9"),
      ex("1\t8")],
     tags=["strings", "arithmetic", "validation"]),

task("175-pascal-row", "A row of Pascal's triangle", "easy",
     "fn pascal_row(n: Int) -> List<Int>",
     """Return row n of Pascal's triangle: the binomial coefficients C(n, 0), C(n, 1), ..., C(n, n). Row 0 is
[1] and row 4 is [1, 4, 6, 4, 1]. Every number in the rows up to 56 is below 2^53, so it is exact in a
64-bit integer and in a double, but some ways of computing them go past that (56! is far larger, and
so is C(56, 27) * 29), and an overflow or a rounded value is wrong.
<<requires:0 <= n <= 56>> <<ensures:the result has n + 1 items>>""",
     [ex(4, expected=[1, 4, 6, 4, 1]), ex(0, expected=[1]), ex(1, expected=[1, 1]),
      ex(10), ex(33), ex(55), ex(56), ex(-1, fails=True), ex(57, fails=True)],
     contracts=["requires", "ensures"], tags=["arithmetic", "overflow", "contracts"]),

task("176-weighted-choice", "Weighted random choice", "easy",
     "fn weighted_choice(items: List<Str>, weights: List<Int>) -> Result<Str, Str> uses Random",
     """Pick one of items at random, using the language's random number source: item i is picked with
probability weights[i] / W, where W is the sum of all the weights, so an item of weight 0 is never
picked. Errors, checked in this order: items and weights of different lengths give
<<errv:length mismatch>>; no items give <<errv:no items>>; a negative weight gives
<<errv:negative weight at I>>, where I is the 0-based index of the first one; weights that are all 0
give <<errv:zero total>>. Weights are at most 10^12 each, and there are at most 1,000 items.""",
     [ex(["a", "b", "c"], [0, 5, 0], expected="b"), ex(["x"], [1], expected="x"),
      ex(["a"], [1, 2], expected=Err("length mismatch")),
      ex([], []), ex(["a", "b"], [0, 0]), ex(["a", "b"], [3, -1]), ex(["a", "b", "c"], [0, 0, 7]),
      ex(["a", "b"], [-1, -2]), ex(["z"] * 999 + ["last"], [0] * 999 + [10**12]), ex([], [1]),
      ex(["a", "b"], [0, -1]), ex(["p", "q"], [10**12, 0])],
     tags=["effects", "random", "result"]),

# ======================================================================== medium
task("177-leb128-decode", "Decode LEB128 numbers", "medium",
     "fn leb128_decode(data: List<Int>) -> Result<List<Int>, Str>",
     """data is a sequence of bytes holding unsigned LEB128 numbers one after another; decode them all, in
order. A number is written in groups of 7 bits, least significant group first, one group per byte:
the group is the byte's value modulo 128, and a byte of 128 or more means that another byte of the
same number follows. So [150, 1] is 22 + 1 * 128 = 150. A number may have redundant high groups that
are zero ([128, 128, 0] is 0), and any number of bytes, as long as its value is at most 2^53 - 1
(9007199254740991).
Errors: first, if any value of data is outside 0 to 255, <<errv:bad byte at I>> for the first one
(I is its 0-based index). Then, decoding from the start: data that ends in the middle of a number gives
<<errv:truncated>>, and a number larger than 2^53 - 1 gives <<errv:overflow at I>>,
where I is the index of the number's first byte; a number is checked when its last byte is read.""",
     [ex([150, 1], expected=[150]), ex([], expected=[]), ex([128], expected=Err("truncated")),
      ex([1, 2, 127]), ex([229, 142, 38]), ex([255] * 7 + [15]), ex([128] * 7 + [16]), ex([255] * 8 + [127]), ex([5, 300]),
      ex([5, -1, 128]), ex([128] * 11 + [0]), ex([1, 128, 128]), ex([0, 0, 0]), ex([7] + [255] * 9 + [1]),
      ex([128] * 40 + [1]), ex([255] * 7 + [15, 128]), ex([128] * 60 + [0, 42]),
      ex([k % 256 for k in range(0, 3000, 7)] + [0])],
     tags=["bits", "parsing", "result", "overflow"]),

task("178-chmod-symbolic", "Apply a symbolic chmod", "medium",
     "fn apply_chmod(mode: Int, spec: Str) -> Result<Int, Str>",
     """mode is a Unix permission mode, 0 to 511 (octal 000 to 777): bits 256, 128 and 64 are read,
write and execute for the owner (u), bits 32, 16 and 8 the same for the group (g), and bits 4, 2 and 1
for others (o). Apply spec, written as in `chmod u+x,go-w`, and return the new mode.
spec is a list of clauses separated by ","; the clauses are applied left to right, each to the result of
the one before. A clause is zero or more class letters (u, g, o or a, which means all three; repeats
are allowed), then exactly one operator (+, - or =), then zero or more permission letters (r, w, x;
repeats allowed). No class letter means all three classes. For each class of the clause, "+" sets the
given permissions, "-" clears them, and "=" sets that class's permissions to exactly the given ones
(so "o=" clears all three bits of others). A clause that does not have this form (an empty clause, a
missing or second operator, any other character, spaces included) gives <<errv:bad clause N>>, where N
is its 1-based position; clauses before it are not reported. An empty spec is one empty clause.
<<requires:0 <= mode <= 511>>""",
     [ex(0o644, "u+x", expected=0o744), ex(0o777, "go-w", expected=0o755),
      ex(0o644, "u+x,,g+w", expected=Err("bad clause 2")),
      ex(0o600, "a=r"), ex(420, "u+"), ex(0, "+x"), ex(0o755, "o="), ex(0, ""), ex(0, "u+x=r"),
      ex(0, "uu+rr"), ex(0, "z+r"), ex(0o777, "a-rwx,u=rw"), ex(0o644, "u+x, g+w"), ex(0o123, "ug=x,o+rw"),
      ex(0o777, "=,+w"), ex(0o640, "g-r,o-x"), ex(0o555, "u-x,ua+w,u+x"), ex(0, "u"), ex(0, "-"),
      ex(512, "u+x", fails=True), ex(-1, "u+x", fails=True), ex(0o700, "x+u"),
      ex(0, ",".join(["u+r", "g+w", "o+x", "a-r"] * 50))],
     contracts=["requires"], tags=["bits", "parsing", "result", "contracts"]),

task("179-polygon-area", "Polygon area and orientation", "medium",
     "fn polygon_info(points: List<Point>) -> PolyInfo",
     """<<types>>points are the corners of a polygon in order; the last corner connects back to the first.
Compute S, the sum over every corner i of x_i * y_j - x_j * y_i, where j is the next corner (the first
one after the last). The area is the absolute value of S divided by 2, as a floating-point number. The
orientation is CounterClockwise when S > 0, Clockwise when S < 0, and Degenerate when S = 0 (for
example, all corners on one line). A polygon with fewer than 3 corners has area 0.0 and is Degenerate.
The polygon may cross itself; the formula is used as it is. Coordinates are between -10^6 and 10^6 and
there are at most 2,000 corners, so |S| stays below 2^53 and S / 2 is exact as a float.""",
     [ex([P(0, 0), P(4, 0), P(4, 3), P(0, 3)], expected={"area": 12.0, "orientation": "CounterClockwise"}),
      ex([P(0, 0), P(0, 1), P(1, 0)], expected={"area": 0.5, "orientation": "Clockwise"}),
      ex([], expected={"area": 0.0, "orientation": "Degenerate"}),
      ex([P(1, 1), P(5, 5)]), ex([P(0, 0), P(1, 1), P(2, 2), P(3, 3)]), ex([P(0, 0), P(2, 0), P(0, 2), P(2, 2)]),
      ex([P(-3, -3), P(3, -3), P(3, 3), P(-3, 3)]), ex([P(10**6, 10**6), P(-10**6, 10**6), P(-10**6, -10**6), P(10**6, -10**6)]),
      ex([P(0, 0), P(0, 0), P(0, 0)]), ex([P(0, 0), P(3, 0), P(3, 1), P(1, 1), P(1, 3), P(0, 3)]),
      ex(_star(2000)), ex(list(reversed(_star(999))))],
     types=["type Point {\n    x: Int\n    y: Int\n}", "enum Orientation {\n    Clockwise,\n    CounterClockwise,\n    Degenerate,\n}",
            "type PolyInfo {\n    area: Float\n    orientation: Orientation\n}"],
     tags=["geometry", "float", "records", "enum"]),

task("180-autocomplete", "Autocomplete by frequency", "medium",
     "fn autocomplete(words: List<Str>, prefix: Str, k: Int) -> List<Str>",
     """words is a log of searched words, with repeats; a word's frequency is the number of times it occurs.
Return the k most frequent distinct words that start with prefix (a word equal to prefix counts, and the
empty prefix matches every word), most frequent first; words of equal frequency are in code-point
order ("B" < "a" < "ab" < "b"). If fewer than k words match, return them all; k = 0 gives the empty
list, and k is never negative. Matching is case-sensitive. The hidden tests include 30,000 words.""",
     [ex(["car", "cat", "car", "dog", "cart", "cat", "car"], "ca", 2, expected=["car", "cat"]),
      ex(["b", "a", "b", "a"], "", 5, expected=["a", "b"]), ex(["apple"], "b", 3, expected=[]),
      ex(["ab", "a", "abc"], "ab", 10), ex(["x", "x"], "x", 0), ex([], "", 1), ex(["Car", "car", "CAR"], "c", 3),
      ex(["a", "B", "ab", "b", "B", "a", "ab"], "", 10), ex(["\u00e9t\u00e9", "\u00e9", "e", "\u00e9t\u00e9"], "\u00e9", 2),
      ex(_lcg_words(30000, 7, "abcde", 1, 4), "a", 15), ex(_lcg_words(30000, 99, "ab", 1, 12), "", 25),
      ex(_lcg_words(30000, 5, "xyz", 2, 6), "zz", 1000)],
     tags=["strings", "maps", "sorting"]),

task("181-free-slots", "Free time in a calendar", "medium",
     "fn free_slots(busy: List<Slot>, day_start: Int, day_end: Int, min_len: Int) -> List<Slot>",
     """<<types>>A Slot covers the minutes from start up to, but not including, end. Given the busy slots of
a calendar, return the free slots of the working day [day_start, day_end): the maximal slots inside the
day that no busy slot overlaps, keeping only those at least min_len minutes long, in time order. Busy
slots may be unsorted, may overlap or touch each other, and may extend outside the day (only their part
inside the day counts); a busy slot with end <= start is empty and ignored. Touching busy slots leave no
gap between them. In all tests day_start <= day_end and min_len >= 1; times may be negative.""",
     [ex([S(60, 120), S(150, 200)], 0, 300, 31, expected=[S(0, 60), S(200, 300)]),
      ex([], 540, 1020, 15, expected=[S(540, 1020)]),
      ex([S(0, 100), S(50, 80), S(100, 130)], 0, 200, 1, expected=[S(130, 200)]),
      ex([S(500, 600)], 540, 1020, 1), ex([S(1100, 1200), S(0, 10)], 540, 1020, 60), ex([S(30, 10)], 0, 60, 60),
      ex([S(0, 10), S(20, 30), S(40, 50)], 0, 60, 11), ex([S(10, 20)], 0, 0, 1), ex([S(-50, -10)], -60, 0, 5),
      ex([S(10, 20), S(5, 25), S(25, 25), S(40, 45)], 0, 50, 1), ex([S(0, 1000)], 100, 200, 1),
      ex([S(k * 7 % 1000, k * 7 % 1000 + k % 5) for k in range(5000)], 0, 1000, 1)],
     types=["type Slot {\n    start: Int\n    end: Int\n}"],
     tags=["intervals", "records", "sorting"]),

task("182-find-all-occurrences", "Find every occurrence of a pattern", "medium",
     "fn find_all(text: Str, pattern: Str) -> List<Int>",
     """Return the 0-based positions, in characters (Unicode code points), of every occurrence of pattern in
text, overlapping ones included, in ascending order: find_all("aaaa", "aa") is [0, 1, 2]. The empty
pattern occurs at every position from 0 to the length of text inclusive. The hidden tests include a
text of 60,000 characters and a pattern of 1,500 characters that occurs almost everywhere, so
comparing the pattern again at every position is too slow; use a linear-time algorithm such as
Knuth-Morris-Pratt.""",
     [ex("abracadabra", "abra", expected=[0, 7]), ex("aaaa", "aa", expected=[0, 1, 2]), ex("abc", "", expected=[0, 1, 2, 3]),
      ex("", "a"), ex("", ""), ex("abc", "abcd"), ex("abababab", "abab"), ex("h\u00e9h\u00e9h\u00e9", "\u00e9h"),
      ex("mississippi", "issi"), ex("aabaabaaab", "aab"), ex("a" * 60000, "a" * 1500),
      ex("ab" * 30000, "ab" * 700 + "b"), ex(("abc" * 20000)[:59999] + "x", "c" + "abc" * 499)],
     tags=["strings", "algorithm", "search"]),

task("183-find-on-path", "Find a file along a search path", "medium",
     "fn find_on_path(var_name: Str, name: Str) -> Result<Str, Str> uses Env, File",
     """Look for the file name along the search path held by the environment variable var_name, as a shell
looks for a command along PATH. First, name must not be empty and must not contain "/", or
<<errv:bad name>>. Then the variable must be set, or <<errv:VAR is not set>> (VAR is the variable's
name). Its value is a list of directories separated by ":"; an empty entry means ".". For each entry in
order the candidate path is the entry, "/" and name, except that an entry that already ends with "/"
gets no second "/" ("./" gives "./NAME"). Return <<ok:the first candidate>> that can be read as a text
file, exactly as built (relative paths are relative to the current directory). If none can, return
<<errv:NAME not found>>. A set but empty variable is one empty entry.""",
     [ex("DRICSBENCH_H183_A", "tool", expected="./tool"), ex("DRICSBENCH_H183_UNSET", "tool", expected=Err("DRICSBENCH_H183_UNSET is not set")),
      ex("DRICSBENCH_H183_C", "tool", expected=Err("tool not found")),
      ex("DRICSBENCH_H183_B", "tool"), ex("DRICSBENCH_H183_D", "tool"), ex("DRICSBENCH_H183_E", "data.txt"),
      ex("DRICSBENCH_H183_A", "missing"), ex("DRICSBENCH_H183_UNSET", "a/b"), ex("DRICSBENCH_H183_A", ""),
      ex("DRICSBENCH_H183_F", "data.txt"), ex("DRICSBENCH_H183_G", "tool"), ex("DRICSBENCH_H183_A", "data.txt")],
     files={"tool": "#!/bin/sh\necho hi\n", "data.txt": "1 2 3\n"},
     env={"DRICSBENCH_H183_A": "nope:.:other", "DRICSBENCH_H183_B": "", "DRICSBENCH_H183_C": "nope1:nope2/",
          "DRICSBENCH_H183_D": "./:.", "DRICSBENCH_H183_E": "/nonexistent-dricsbench::",
          "DRICSBENCH_H183_F": "./.", "DRICSBENCH_H183_G": "nope:..:./"},
     tags=["effects", "env", "file", "result"]),

task("184-fresh-cache-entries", "Fresh cache entries", "medium",
     "fn fresh_keys(entries: List<CacheEntry>) -> Result<List<Str>, Str> uses Clock",
     """<<types>>Each cache entry was stored at time stored_at and lives for ttl milliseconds; times are
milliseconds since the Unix epoch (1970-01-01 UTC). Read the current time now from the clock once and
return the keys whose entry is fresh, in code-point order, each once. First every entry is checked, in
list order: a negative ttl gives <<errv:bad ttl for KEY>>, and otherwise a stored_at later than now
gives <<errv:entry KEY from the future>> (the first problem found is reported). Then, for each key, only
its latest entry counts: the one with the largest stored_at, and of those the last in the list. That
entry is fresh when now < stored_at + ttl (so a ttl of 0 is never fresh). All times and ttls are below
10^15.""",
     [ex([CE("a", 0, FAR), CE("b", 0, 1000), CE("c", 1000, FAR)], expected=["a", "c"]),
      ex([], expected=[]), ex([CE("x", 5, -1)], expected=Err("bad ttl for x")),
      ex([CE("x", FAR, 10)]), ex([CE("k", 0, FAR), CE("k", 10, 5)]), ex([CE("k", 10, 5), CE("k", 0, FAR)]),
      ex([CE("k", 10, 5), CE("k", 10, FAR)]), ex([CE("k", 10, FAR), CE("k", 10, 0)]), ex([CE("z", 0, 0)]),
      ex([CE("a", 1, FAR), CE("b", FAR, 1), CE("c", 1, -5)]), ex([CE("a", 1, FAR), CE("c", 1, -5), CE("b", FAR, 1)]),
      ex([CE(f"key{k % 300}", k, FAR if k % 7 else 3) for k in range(1200)])],
     types=["type CacheEntry {\n    key: Str\n    stored_at: Int\n    ttl: Int\n}"],
     tags=["effects", "clock", "records", "maps", "result"]),

task("185-base-convert", "Convert between number bases", "medium",
     "fn convert_base(digits: Str, from_base: Int, to_base: Int) -> Result<Str, Str>",
     """digits is an integer written in base from_base: an optional "-", then one or more digits, where the
digits are 0-9 and then the letters a-z for 10 to 35 (upper-case letters are accepted too). Return it
written in base to_base, with lower-case letters, no leading zeros, and a "-" in front if it is
negative; zero is "0" (also for "-0"). Leading zeros in the input are allowed. Errors: no digits (the
empty text, or "-" alone) give <<errv:empty>>; otherwise a character that is not a digit of from_base
gives <<errv:bad digit C>>, C being the first such character. Inputs can have hundreds of digits, far
more than a 64-bit integer holds, so convert without using fixed-size integers for the value.
<<requires:2 <= from_base <= 36 and 2 <= to_base <= 36>>""",
     [ex("ff", 16, 2, expected="11111111"), ex("-255", 10, 16, expected="-ff"), ex("12", 2, 10, expected=Err("bad digit 2")),
      ex("0", 10, 2), ex("-0", 10, 36), ex("", 10, 2), ex("-", 10, 2), ex("000123", 10, 10), ex("ZZ", 36, 10),
      ex("zZ", 36, 2), ex("1-0", 10, 10), ex("10", 37, 10, fails=True), ex("10", 10, 1, fails=True),
      ex("9" * 300, 10, 36), ex("-" + "1" * 500, 2, 10), ex("z" * 200, 36, 7), ex("12 3", 10, 10)],
     contracts=["requires"], tags=["strings", "arithmetic", "big-numbers", "contracts"]),

task("186-unique-prefixes", "Shortest unique prefixes", "medium",
     "fn unique_prefixes(words: List<Str>) -> List<Str>",
     """For each word of words, in order, return its shortest prefix of at least one character that is not a
prefix of any other distinct word in the list. If there is none (because the word is itself a prefix of
another word), return the whole word. Equal words are the same word: they get the same answer and do
not count against each other. The empty word gives the empty text. Characters are Unicode code
points. For ["dog", "cat", "car", "dove"] the answer is ["dog", "cat", "car", "dov"]. The hidden tests
include 20,000 words, so comparing every pair of words is too slow.""",
     [ex(["dog", "cat", "car", "dove"], expected=["dog", "cat", "car", "dov"]), ex(["a", "ab", "abc"], expected=["a", "ab", "abc"]),
      ex([], expected=[]), ex(["zebra"]), ex(["same", "same"]), ex(["", "a", ""]), ex(["abc", "abd", "b"]),
      ex(["\u00e9t\u00e9", "\u00e9tag\u00e8re", "e"]), ex(["Apple", "apple", "apricot"]), ex(["x", "xy", "x", "xyz", "w"]),
      ex(_lcg_words(20000, 3, "abc", 3, 10)), ex(_lcg_words(20000, 11, "ab", 1, 16))],
     tags=["strings", "sorting", "algorithm"]),

task("187-huffman-size", "Size of a Huffman encoding", "medium",
     "fn huffman_bits(text: Str) -> Int",
     """Return the number of bits in an optimal (Huffman) prefix-code encoding of text, where each distinct
character (Unicode code point) is a symbol and its weight is the number of times it occurs. Build the
code the usual way: repeatedly merge the two lightest trees; the total length of the encoding is the sum,
over all merges, of the merged weights. Every Huffman code gives the same total, so ties may be broken
in any way. Special cases: the empty text gives 0, and a text with only one distinct character needs
one bit per character. The hidden tests include texts of 100,000 characters with 3,000 distinct ones.""",
     [ex("aab", expected=3), ex("", expected=0), ex("aaaa", expected=4),
      ex("abc"), ex("abracadabra"), ex("\u00e9\u00e9e"), ex("ab"), ex("aaaaaaaabbbbccd"),
      ex("".join(chr(0x4E00 + (k * k) % 3000) for k in range(100000))),
      ex("".join(chr(97 + (k * 7) % 26) for k in range(100000))), ex("z" * 50000)],
     tags=["heap", "greedy", "strings"]),

task("188-next-greater", "Next greater element", "medium",
     "fn next_greater(xs: List<Int>) -> List<Int>",
     """For each position i of xs, return the smallest position j > i with xs[j] > xs[i] (strictly greater),
or -1 if there is none. The result has one entry per item of xs, in order; positions are 0-based.
For [2, 1, 2, 4, 3] the result is [3, 2, 3, -1, -1]. The hidden tests include 100,000 items, among them
long decreasing runs, so scanning ahead from every position is too slow.""",
     [ex([2, 1, 2, 4, 3], expected=[3, 2, 3, -1, -1]), ex([], expected=[]), ex([5, 5, 5], expected=[-1, -1, -1]),
      ex([1, 2, 3]), ex([3, 2, 1]), ex([-1, -5, 0]), ex([7]),
      ex(list(range(100000, 0, -1)) + [100001]), ex(_lcg_ints(100000, 17, -1000, 1000)),
      ex([k % 1000 for k in range(100000, 0, -1)])],
     tags=["stack", "lists", "algorithm"]),

# ======================================================================== hard, tier 1
task("189-segmented-primes", "Primes in a window", "hard",
     "fn primes_between(lo: Int, hi: Int) -> List<Int>",
     """Return every prime p with lo <= p <= hi, in ascending order. hi can be as large as 10^10 while the
window hi - lo is at most 200,000, so testing each number by trial division, or sieving everything up to
hi, is too slow: sieve the window with the primes up to the square root of hi (a segmented sieve).
0 and 1 are not prime. The hidden tests include several windows near 10^10.
<<requires:0 <= lo <= hi <= 10^10 and hi - lo <= 200000>>""",
     [ex(0, 30, expected=[2, 3, 5, 7, 11, 13, 17, 19, 23, 29]), ex(10, 10, expected=[]), ex(2, 2, expected=[2]),
      ex(0, 1), ex(1, 3), ex(24, 28), ex(9999999900, 10000000000), ex(10**10 - 200000, 10**10),
      ex(999999937, 999999937), ex(4294967290, 4294967320), ex(10**9, 10**9 + 200000), ex(0, 200000),
      ex(5, 4, fails=True), ex(-1, 5, fails=True), ex(10**10, 10**10 + 1, fails=True), ex(0, 200001, fails=True)],
     contracts=["requires"], tags=["math", "primes", "algorithm", "contracts"]),

task("190-fenwick-queries", "Point updates and range sums", "hard",
     "fn run_queries(n: Int, queries: List<Query>) -> Result<List<Int>, Str>",
     """<<types>>An array of n integers starts with every item 0 (positions 0 to n - 1). Process the queries
in order: Add(i, d) adds d to item i; Assign(i, v) sets item i to v; RangeSum(lo, hi) appends the sum of
the items lo to hi, both included, to the result. Return the appended sums in order. Errors, which stop
processing: a position outside 0 to n - 1 (either position of a RangeSum) gives
<<errv:bad index at Q>>, and a RangeSum with lo > hi (both positions valid) gives <<errv:bad range at Q>>,
where Q is the 0-based index of the query. n >= 0 in all tests. The hidden tests have n = 100,000 and
60,000 queries, so summing the range item by item is too slow; use a Fenwick (binary indexed) tree or a
segment tree. Sums stay well within 64 bits.""",
     [ex(5, [ADD(1, 3), ADD(3, 4), SUM(0, 4), ASG(1, 10), SUM(1, 2)], expected=[7, 10]),
      ex(3, [SUM(0, 2)], expected=[0]), ex(3, [ADD(3, 1)], expected=Err("bad index at 0")),
      ex(0, []), ex(0, [SUM(0, 0)]), ex(4, [ADD(0, 1), SUM(2, 1)]), ex(4, [SUM(-1, 2)]), ex(4, [ASG(2, -7), ASG(2, 5), SUM(2, 2), ADD(2, -5), SUM(0, 3)]),
      ex(2, [ADD(0, 5), SUM(0, 1), SUM(1, 0), SUM(0, 0)]), ex(1, [ASG(0, 9), ADD(0, 1), SUM(0, 0)]),
      ex(100000, _big_queries(100000, 60000, 12345)), ex(100000, _big_queries(100000, 60000, 777) + [SUM(5, 100000)]),
      ex(7, [SUM(k % 7, 6) for k in range(50)] + [ADD(6, 2), SUM(0, 6)])],
     types=["enum Query {\n    Add(Int, Int),\n    Assign(Int, Int),\n    RangeSum(Int, Int),\n}"],
     variant_fields={"Add": ["index", "delta"], "Assign": ["index", "value"], "RangeSum": ["lo", "hi"]},
     tags=["enum", "algorithm", "result"]),

task("198-bellman-ford", "Shortest paths with negative edges", "hard",
     "fn shortest_paths(n: Int, edges: List<Edge>, source: Int) -> Result<List<Option<Int>>, Str>",
     """<<types>>A directed graph has nodes 0 to n - 1 and the given edges, each from src to dst with a
cost that may be negative; parallel edges and self-loops are allowed. Return, for every node in order,
<<some:the cost of the cheapest path from source>>, or <<none>> if the node cannot be reached
(source itself is <<some:0>>, unless a negative cycle makes it cheaper). Errors, in this order: source
outside 0 to n - 1 gives <<errv:bad source>>; an edge with an end outside the nodes gives
<<errv:bad edge I>> for the first such edge (0-based); a cycle of negative total cost that can be
reached from source gives <<errv:negative cycle>>. A negative cycle that cannot be reached from source
does not matter. n >= 1 in all tests; the hidden tests have up to 400 nodes and 4,000 edges, and every
path cost fits easily in 64 bits.""",
     [ex(4, [E(0, 1, 4), E(0, 2, 1), E(2, 1, -2), E(1, 3, 1)], 0, expected=[0, -1, 1, 0]),
      ex(3, [E(0, 1, 1)], 0, expected=[0, 1, None]),
      ex(3, [E(0, 1, 1), E(1, 2, -1), E(2, 1, -1)], 0, expected=Err("negative cycle")),
      ex(3, [E(1, 2, -1), E(2, 1, -1)], 0), ex(2, [E(0, 1, 5)], 2), ex(2, [E(0, 1, 5), E(1, 2, 1)], 0),
      ex(1, [E(0, 0, -1)], 0), ex(1, [E(0, 0, 0)], 0), ex(2, [E(0, 1, 3), E(0, 1, -3), E(1, 0, 4)], 0),
      ex(2, [E(-1, 0, 1)], 5), ex(5, [E(4, 3, -1), E(3, 2, -1), E(2, 1, -1), E(1, 0, -1)], 4),
      ex(400, [E(k, k + 1, -1) for k in range(399)] + [E(0, 399, -500)], 0),
      ex(400, [E(a % 400, (a * 37 + 11) % 400, (a * 13) % 50 - 5) for a in range(4000)], 7),
      ex(400, [E(k, k + 1, 1) for k in range(399)] + [E(200, 100, -101)] + [E(399, 0, 0)], 0),
      ex(400, [E((a * 7) % 400, (a * 7 + 1 + a % 5) % 400, a % 9 + 1) for a in range(4000)] + [E(399, 398, -1), E(398, 399, -1)], 3)],
     types=["type Edge {\n    src: Int\n    dst: Int\n    cost: Int\n}"],
     tags=["graphs", "shortest-path", "option", "result"]),

task("199-bridges", "Bridges of a graph", "hard",
     "fn bridges(n: Int, edges: List<Link>) -> Result<List<Link>, Str>",
     """<<types>>An undirected graph has nodes 0 to n - 1 and the given edges; there may be parallel edges
and self-loops, and it need not be connected. A bridge is an edge whose removal increases the number of
connected components. A self-loop is never a bridge, and neither is an edge that has a parallel twin
(two edges between the same two nodes). Return every bridge as a Link with a < b, sorted by a, then by b.
An edge with an end outside the nodes gives <<errv:bad edge I>> for the first such edge (0-based).
n >= 0 in all tests. The hidden tests include a path of 20,000 nodes, deeper than the call-depth limit
of many languages, so a recursive depth-first search must be replaced by one with an explicit stack;
they also include 30,000 edges, so removing each edge and searching again is too slow.""",
     [ex(5, [L(0, 1), L(1, 2), L(2, 0), L(1, 3), L(3, 4)], expected=[L(1, 3), L(3, 4)]),
      ex(2, [L(0, 1), L(1, 0)], expected=[]), ex(3, [L(2, 1)], expected=[L(1, 2)]),
      ex(0, []), ex(3, [L(0, 3)]), ex(3, [L(0, 0), L(0, 1)]), ex(4, [L(0, 1), L(2, 3)]),
      ex(6, [L(0, 1), L(1, 2), L(2, 0), L(3, 4), L(4, 5), L(5, 3), L(2, 3)]), ex(3, [L(0, 1), L(1, 2), L(1, 2), L(-1, 0)]),
      ex(20000, [L(k, k + 1) for k in range(19999)]),
      ex(10000, [L(k, (k + 1) % 10000) for k in range(10000)]),
      ex(12000, [L(k, k + 1) for k in range(0, 11999)] + [L(k, k + 2) for k in range(0, 11998, 2)] + [L(5, 5)]),
      ex(15000, [L(a % 15000, (a * 7919 + 3) % 15000) for a in range(30000)]),
      ex(15000, [L(k, k // 2) for k in range(1, 15000)] + [L((a * 7919) % 15000, (a * 104729 + 7) % 15000) for a in range(400)])],
     types=["type Link {\n    a: Int\n    b: Int\n}"],
     tags=["graphs", "algorithm", "stack", "result"]),

# ======================================================================== hard, tier 2
task("191-canonical-huffman", "Canonical Huffman codes", "hard",
     "fn decode_canonical(bits: Str, lengths: Map<Str, Int>) -> Result<Str, Str>",
     """Write two functions for canonical prefix codes, given the code length of every symbol.

canonical_codes(lengths) assigns the codes. lengths maps each symbol, which must be exactly one
character (code point), to its code length in bits. Errors, in this order: an empty map gives
<<errv:no symbols>>; a key that is not one character gives <<errv:bad symbol S>>; a length outside 1 to
30 gives <<errv:bad length for S>>; lengths that cannot form a prefix code, because the sum of
2^-length over all symbols is more than 1, give <<errv:over-subscribed>>. Within each check the symbols
are taken in code-point order and the first failure is reported. A sum below 1 (an incomplete code) is
allowed. The codes: sort the symbols by length, then by code point; the first gets the code 0, and each
next one gets (previous code + 1) multiplied by 2^(its length - previous length). Each code is written as
a text of "0" and "1" of exactly its symbol's length, with leading zeros. For a: 2, b: 1, c: 3, d: 3
the codes are b "0", a "10", c "110", d "111".

decode_canonical(bits, lengths) decodes bits with the codes of canonical_codes(lengths) (whose
errors it returns). Every character of bits must be "0" or "1", or <<errv:bad bit at I>> for the first
other one (I is its 0-based index; all of bits is checked before decoding). Decode from the left: read
bits until they form a code, output its symbol, and start again. If the bits read for one symbol reach
the longest code length without forming a code, return <<errv:invalid code at I>>; if bits ends in the
middle of a code, return <<errv:truncated at I>>; I is the index of the first bit of that code. The
empty bits give the empty text. The hidden tests include 200,000 bits and codes up to 30 bits long.""",
     [ex("100110111", {"a": 2, "b": 1, "c": 3, "d": 3}, expected="abcd"),
      ex({"a": 2, "b": 1, "c": 3, "d": 3}, call="canonical_codes", expected={"a": "10", "b": "0", "c": "110", "d": "111"}),
      ex("01", {"a": 1, "b": 1, "c": 1}, expected=Err("over-subscribed")),
      ex("", {"x": 1}), ex("0000", {"x": 1}), ex("01", {"x": 1}), ex("011", {"x": 2, "y": 2}), ex("10", {"x": 2, "y": 2}),
      ex("1", {"a": 2, "b": 1, "c": 3, "d": 3}), ex("0120", {"a": 1, "b": 1}), ex("0", {}), ex("0", {"ab": 1}),
      ex("0", {"a": 0}), ex("0", {"b": 31, "a": 40}), ex("0", {"zz": 0, "a": 40}),
      ex({}, call="canonical_codes"), ex({"q": 30}, call="canonical_codes"),
      ex({"\u00e9": 3, "e": 3, "E": 2, "z": 1}, call="canonical_codes"), ex(_huff_lengths(30), call="canonical_codes"),
      ex({"a": 1, "b": 2, "c": 2, "d": 3}, call="canonical_codes"),
      ex(_bits_of("".join(chr(0x4E00 + (k * k) % 30) for k in range(12000)), _huff_lengths(30)), _huff_lengths(30)),
      ex(_bits_of("".join(chr(0x100 + (k * 31) % 256) for k in range(25000)), _flat_lengths(8)), _flat_lengths(8)),
      ex(_bits_of("abc" * 100, {"a": 1, "b": 2, "c": 3}) + "111", {"a": 1, "b": 2, "c": 3}),
      ex(_bits_of("abc" * 100, {"a": 1, "b": 2, "c": 3}) + "11", {"a": 1, "b": 2, "c": 3})],
     tier=2,
     also=["fn canonical_codes(lengths: Map<Str, Int>) -> Result<Map<Str, Str>, Str>"],
     tags=["encoding", "maps", "bits", "result"]),

task("192-lz77", "LZ77 compression", "hard",
     "fn lz_compress(text: Str, window: Int) -> List<Token>",
     """<<types>>Write two functions for a simple LZ77 compressor. Positions count characters (code points).

lz_compress(text, window) turns text into tokens. Start at position i = 0. While i is less than the
length n of text: find the longest match, a length len and an offset d with 1 <= d <= min(window, i),
such that the len characters starting at i equal the len characters starting at i - d; the match may
run past position i (with d = 1 and "aaaa" it can copy the a just written), but len must be at most
n - i - 1, so that a next character remains. Among matches of the same longest length take the smallest
d. If the longest length is 0 (no match at all), the token has offset 0 and length 0; otherwise it has
offset d and length len. In both cases next is the character at position i + len, and i moves on by
len + 1. The empty text gives no tokens. <<requires:window >= 1>>

lz_decompress(tokens) rebuilds the text: for each token, copy length characters one at a time, each
the character offset places before the end of the output so far (so a copy may overlap what it is
writing), then append next. A token is bad, <<errv:bad token at K>>, when next is not exactly one
character, length or offset is negative, or exactly one of offset and length is 0; otherwise an offset
greater than the length of the output so far gives <<errv:bad offset at K>>. K is the 0-based index of
the first such token. The hidden tests compress 8,000 characters with a window of 64.""",
     [ex("abababc", 8, expected=[TK(0, 0, "a"), TK(0, 0, "b"), TK(2, 4, "c")]),
      ex("aaaa", 4, expected=[TK(0, 0, "a"), TK(1, 2, "a")]),
      ex([TK(0, 0, "a"), TK(1, 3, "b")], call="lz_decompress", expected="aaaab"),
      ex("", 3), ex("a", 1), ex("abcabcabc", 2), ex("abcabcabc", 3), ex("aab", 5), ex("abcd", 10),
      ex("xyxyxyxyz", 2), ex("\u00e9t\u00e9 \u00e9t\u00e9", 6), ex("abracadabra abracadabra", 12), ex("abc", 0, fails=True),
      ex([], call="lz_decompress"), ex([TK(1, 1, "a")], call="lz_decompress"), ex([TK(0, 0, "ab")], call="lz_decompress"),
      ex([TK(0, 0, "a"), TK(0, 2, "b")], call="lz_decompress"), ex([TK(0, 0, "a"), TK(2, 0, "b")], call="lz_decompress"),
      ex([TK(0, 0, "x"), TK(-1, 1, "y")], call="lz_decompress"), ex([TK(0, 0, "x"), TK(1, -1, "y")], call="lz_decompress"),
      ex([TK(0, 0, "x"), TK(1, 5000, "y"), TK(3, 3, "")], call="lz_decompress"),
      ex([TK(0, 0, "a"), TK(0, 0, "b"), TK(2, 30000, "c"), TK(5, 4, "!")], call="lz_decompress"),
      ex("".join("abcdefgh"[(k * k + k // 7) % 8] for k in range(8000)), 64),
      ex(("the cat sat on the mat; " * 400)[:8000], 64), ex("ab" * 4000, 1)],
     tier=2, contracts=["requires"],
     types=["type Token {\n    offset: Int\n    length: Int\n    next: Str\n}"],
     also=["fn lz_decompress(tokens: List<Token>) -> Result<Str, Str>"],
     tags=["compression", "strings", "records", "result", "contracts"]),

task("193-sorted-set-ops", "Set operations on sorted lists, generically", "hard",
     "fn set_op_int(a: List<Int>, b: List<Int>, op: Str) -> Result<List<Int>, Str>",
     """Write three functions on sets stored as strictly increasing lists (integers by value, texts by code
point: "B" < "a" < "ab" < "b").

set_op_int(a, b, op) and set_op_str(a, b, op) compute op, which is "union", "intersection",
"difference" (the items of a that are not in b) or "symmetric" (the items in exactly one of a and b),
and return the result as a strictly increasing list. Errors, in this order: any other op gives
<<errv:unknown op OP>>; a list that is not strictly increasing gives <<errv:a is not sorted at I>> or
<<errv:b is not sorted at I>>, where I is the smallest index i >= 1 with list[i] <= list[i - 1] (a is
checked before b).

union_all_int(lists) returns the union of any number of strictly increasing integer lists, as a strictly
increasing list; a list k (0-based) that is not strictly increasing gives <<errv:list K is not sorted at
I>> for the first such list, with I as above. No lists give the empty list.

Write the merging once, as generic code over any ordered item type, shared by set_op_int and set_op_str,
rather than twice. The hidden tests include lists of 100,000 items, and 2,000 lists of 50 items for
union_all_int, so merging the lists into the result one at a time is too slow: merge them with a heap,
or pairwise in rounds (divide and conquer).""",
     [ex([1, 3, 5], [3, 4], "union", expected=[1, 3, 4, 5]),
      ex(["b", "c"], ["a", "c"], "difference", call="set_op_str", expected=["b"]),
      ex([[1, 4], [2, 4, 9], []], call="union_all_int", expected=[1, 2, 4, 9]),
      ex([1, 2], [2, 3], "intersection"), ex([1, 2], [2, 3], "symmetric"), ex([1, 2], [2, 3], "xor"),
      ex([2, 2], [1], "union"), ex([1], [3, 1], "union"), ex([5, 4], [3, 1], "nope"), ex([], [], "difference"),
      ex([-5, 0, 7], [-5, 7], "difference"), ex(["a", "B"], [], "union", call="set_op_str"),
      ex(["B", "a", "ab", "b"], ["a", "b", "c"], "symmetric", call="set_op_str"),
      ex(["\u00e9"], ["e", "z"], "union", call="set_op_str"), ex([], ["x"], "intersection", call="set_op_str"),
      ex([], call="union_all_int"), ex([[1], [2, 2]], call="union_all_int"), ex([[3, 2], [5, 4]], call="union_all_int"),
      ex(list(range(0, 200000, 2)), list(range(0, 200000, 3)), "symmetric"),
      ex(list(range(0, 300000, 3)), list(range(0, 300000, 5)), "intersection"),
      ex([f"k{j:06d}" for j in range(0, 100000)], [f"k{j:06d}" for j in range(50000, 150000, 2)], "difference", call="set_op_str"),
      ex([[k + 2000 * j for j in range(50)] for k in range(2000)], call="union_all_int"),
      ex([list(range(k, k + 50)) for k in range(2000)], call="union_all_int")],
     tier=2,
     also=["fn set_op_str(a: List<Str>, b: List<Str>, op: Str) -> Result<List<Str>, Str>",
           "fn union_all_int(lists: List<List<Int>>) -> Result<List<Int>, Str>"],
     tags=["generics", "sorting", "heap", "lists", "result"]),

task("194-build-planner", "Plan a build like make", "hard",
     "fn plan_build(rules_path: Str, stamps_path: Str, goal: Str) -> Result<List<Str>, Str> uses File",
     """<<types>>Write two functions that decide what a build tool must rebuild.

parse_rules(text) reads build rules. Lines are separated by "\\n"; each line has its surrounding spaces
removed, and lines that are then empty or start with "#" are skipped. Every other line is
"TARGET: DEPS": it must contain ":", or <<errv:line N: missing colon>>; the text before the first ":",
with surrounding spaces removed, is the target, which must be non-empty and contain no space, or
<<errv:line N: bad target>>; a target that already has a rule gives <<errv:line N: duplicate target T>>.
The deps are the words after the ":" (separated by one or more spaces; there may be none). N is the
1-based line number in text. The rules are returned in file order.

plan_build(rules_path, stamps_path, goal) reads the rules file, then the stamps file (either one that
cannot be read gives <<errv:cannot read PATH>>, PATH as given), parses the rules (returning their
errors), then the stamps: lines separated by "\\n", each split into words on spaces; lines with no
words are skipped, and every other line must be exactly two words, a name and a time of 1 to 15 ASCII
digits, or <<errv:stamps line N: bad line>>. A name listed twice keeps its last time.
Then it visits goal. Visiting a name that has no rule: it is a source file, which must have a stamp, or
<<errv:no rule or stamp for NAME>>. Visiting a target: first visit its deps, in order (a name already
visited is not visited again); a name met again while it is still being visited (it depends on itself)
gives <<errv:cycle at NAME>>. Then the target must be rebuilt if it has no stamp, or any dep is being
rebuilt, or any dep's stamp is later (strictly greater) than the target's stamp. Return the targets that
must be rebuilt in the order their visits finish (each after its deps); nothing to rebuild gives the empty
list. Errors are reported in the order the visits meet them. The hidden tests include a chain of 700
targets.""",
     [ex("$DIR/app.mk", "$DIR/stamps.txt", "app", expected=["util.o", "app"]),
      ex("$DIR/app.mk", "$DIR/fresh.txt", "app", expected=[]),
      ex("a: b\n  # note\n\nc: d e\n", call="parse_rules", expected=[{"target": "a", "deps": ["b"]}, {"target": "c", "deps": ["d", "e"]}]),
      ex("$DIR/app.mk", "$DIR/nostamp.txt", "app"), ex("$DIR/app.mk", "$DIR/missing-src.txt", "app"),
      ex("$DIR/app.mk", "$DIR/bad-stamps.txt", "app"), ex("$DIR/app.mk", "$DIR/dup-stamps.txt", "app"),
      ex("$DIR/app.mk", "$DIR/stamps.txt", "main.o"), ex("$DIR/app.mk", "$DIR/stamps.txt", "util.h"),
      ex("$DIR/app.mk", "$DIR/stamps.txt", "nothing"), ex("$DIR/cycle.mk", "$DIR/cycle-stamps.txt", "a"),
      ex("$DIR/diamond.mk", "$DIR/diamond-stamps.txt", "top"), ex("$DIR/dup.mk", "$DIR/stamps.txt", "a"),
      ex("$DIR/nocolon.mk", "$DIR/stamps.txt", "a"), ex("$DIR/badtarget.mk", "$DIR/stamps.txt", "a"),
      ex("$DIR/none.mk", "$DIR/stamps.txt", "a"), ex("$DIR/app.mk", "$DIR/none.txt", "a"),
      ex("$DIR/empty.txt", "$DIR/empty.txt", "x"), ex("$DIR/chain.mk", "$DIR/chain-stamps.txt", "t700"),
      ex("$DIR/chain.mk", "$DIR/chain-stamps.txt", "t349"),
      ex("", call="parse_rules"), ex("x:\ny :  a   b ", call="parse_rules"), ex(":a", call="parse_rules"),
      ex("a b: c", call="parse_rules"), ex("ok: x\nno colon here", call="parse_rules"), ex("a:b:c", call="parse_rules")],
     tier=2,
     types=["type Rule {\n    target: Str\n    deps: List<Str>\n}"],
     also=["fn parse_rules(text: Str) -> Result<List<Rule>, Str>"],
     files=BUILD_FILES,
     shown_files=["app.mk", "stamps.txt", "fresh.txt"],
     tags=["effects", "file", "pure-core", "graphs", "parsing", "result"]),

task("195-checked-min-heap", "A min-heap with checked invariants", "hard",
     "fn run_heap(ops: List<Str>) -> Result<List<Int>, Str>",
     """<<types>>Write four functions for a binary min-heap stored in a list, whose invariant is stated as
contracts.

is_min_heap(xs) is <<true>> when xs[(i - 1) / 2] <= xs[i] for every index i >= 1 (division rounding
down); the empty list and one item are heaps.

heap_push(heap, x) returns heap with x added: append x, then, while it is not at index 0 and its parent
(at (i - 1) / 2) is greater than it, swap it with its parent. heap_push: <<requires:is_min_heap(heap)>>
<<ensures:is_min_heap of the result>>

heap_pop(heap) returns the smallest item, heap[0], as top, and the remaining heap as rest: remove the last
item; if the list is not then empty, put that item at index 0 and, while it has a child, let c be its
left child (2i + 1), or its right child (2i + 2) if that exists and is smaller than the left one; if
the item at c is smaller than the item, swap them and continue from c, otherwise stop.
heap_pop: <<requires:the heap is not empty and is_min_heap(heap)>> <<ensures:is_min_heap of the rest>>

run_heap(ops) starts with an empty heap and applies ops in order: "push X", where X is an optional "-"
and 1 to 12 ASCII digits, pushes X; "pop" pops and records the top. It returns the recorded tops in
order. Errors: "pop" on an empty heap gives <<errv:pop from empty heap at I>>, and any other text gives
<<errv:bad op at I>>, I being the 0-based index of the op. run_heap must use heap_push and heap_pop.
The hidden tests include 2,000 operations.""",
     [ex(["push 5", "push 1", "push 3", "pop", "pop"], expected=[1, 3]),
      ex([3, 1], 0, call="heap_push", fails=True),
      ex([1, 3, 2], call="heap_pop", expected={"top": 1, "rest": [2, 3]}),
      ex([1, 5, 2, 6, 7], 0, call="heap_push", expected=[0, 5, 1, 6, 7, 2]),
      ex([]), ex(["pop"]), ex(["push 1", "pop", "pop"]), ex(["push x"]), ex(["push"]), ex(["push -7", "push 0", "pop"]),
      ex(["Push 1"]), ex(["push 1 "]), ex(["push 1234567890123"]), ex(["push --1"]), ex(["push 2", "push 2", "push 1", "pop", "pop", "pop"]),
      ex([], call="is_min_heap", expected=True), ex([2, 1], call="is_min_heap"), ex([1, 1, 1], call="is_min_heap"),
      ex([1, 2, 3, 4, 0], call="is_min_heap"), ex([], 4, call="heap_push"), ex([2, 3, 2], 2, call="heap_push"),
      ex([], call="heap_pop", fails=True), ex([2, 1], call="heap_pop", fails=True), ex([4], call="heap_pop"),
      ex([1, 4, 2, 5, 4, 3], call="heap_pop"), ex([1, 2, 2], call="heap_pop"),
      ex([f"push {(k * 7919) % 2003 - 1000}" if k % 3 != 2 else "pop" for k in range(2000)]),
      ex([f"push {k}" for k in range(1000, 0, -1)] + ["pop"] * 1000)],
     tier=2,
     types=["type PopResult {\n    top: Int\n    rest: List<Int>\n}"],
     also=["fn is_min_heap(xs: List<Int>) -> Bool",
           {"sig": "fn heap_push(heap: List<Int>, x: Int) -> List<Int>", "contracts": ["requires", "ensures"]},
           {"sig": "fn heap_pop(heap: List<Int>) -> PopResult", "contracts": ["requires", "ensures"]}],
     tags=["heap", "contracts", "records", "result"]),

task("196-seeded-maze", "Generate a maze from a seed", "hard",
     "fn generate_maze(width: Int, height: Int, seed: Int) -> List<Str>",
     """Write two functions that generate a maze reproducibly from a seed.

minstd_next(state) is one step of the MINSTD generator: it returns state * 48271 % 2147483647.
minstd_next: <<requires:1 <= state < 2147483647>>

generate_maze(width, height, seed) builds a maze of width x height cells with a depth-first search. Cell
(x, y) has 0 <= x < width and 0 <= y < height; y grows downwards. The generator's state starts at seed.
Mark cell (0, 0) visited and put it on a stack. While the stack is not empty, look at the cell (x, y) on
top: list its unvisited neighbours in the order north (x, y - 1), east (x + 1, y), south (x, y + 1),
west (x - 1, y), leaving out those outside the maze. If there are none, pop the stack. Otherwise
advance the state with minstd_next, take the neighbour at index state % (number of neighbours), remove
the wall between the two cells, mark the neighbour visited and push it. Return the maze drawn as
2 * height + 1 lines of 2 * width + 1 characters: cell (x, y) is the character at line 2y + 1, column
2x + 1; the character between two horizontally or vertically adjacent cells is their wall; every other
character (corners and the border) is a wall too. Cells and removed walls are " ", walls are "#".
generate_maze: <<requires:width >= 1, height >= 1, width * height <= 10000 and 1 <= seed < 2147483647>>
The hidden tests include a maze of 100 x 100 cells, deeper than the call-depth limit of many languages,
so keep the stack in a list rather than recursing.""",
     [ex(2, 2, 1, expected=["#####", "# # #", "# # #", "#   #", "#####"]),
      ex(48271, call="minstd_next", expected=182605794),
      ex(1, 1, 42, expected=["###", "# #", "###"]),
      ex(3, 1, 7), ex(1, 4, 7), ex(4, 3, 2024), ex(5, 5, 2147483646), ex(0, 3, 1, fails=True), ex(3, 3, 0, fails=True),
      ex(101, 100, 1, fails=True), ex(1, call="minstd_next"), ex(2147483646, call="minstd_next"),
      ex(0, call="minstd_next", fails=True), ex(2147483647, call="minstd_next", fails=True),
      ex(30, 12, 123456789), ex(100, 100, 20261225), ex(1, 10000, 99), ex(10000, 1, 5)],
     tier=2, contracts=["requires"],
     also=[{"sig": "fn minstd_next(state: Int) -> Int", "contracts": ["requires"]}],
     tags=["generator", "random-seeded", "simulation", "stack", "contracts"]),

task("197-cron-next", "When does a cron schedule fire next", "hard",
     "fn cron_next(expr: Str, after: Str) -> Result<Str, Str>",
     """Write two functions for cron schedules, all in UTC.

A schedule has 5 fields separated by one or more spaces (leading and trailing spaces ignored), or
<<errv:expected 5 fields>>: minute (0-59), hour (0-23), day of the month (1-31), month (1-12) and day of
the week (0-6, 0 is Sunday). A field is a list of items separated by ","; an item is "*" (every value of
the field), a number N, or a range N-M, optionally followed by "/S" for a step: "*/S" and "N-M/S" take
every S-th value from the start (N, N + S, ... up to M, or from the field's smallest value for "*"),
and "N/S" means N-MAX/S, MAX being the field's largest value. Numbers are 1 or 2 ASCII digits. An item
that does not have this form, a value outside the field's range, N > M, or S = 0 makes the field bad:
<<errv:bad minute field>>, <<errv:bad hour field>>, <<errv:bad day field>>, <<errv:bad month field>>
or <<errv:bad weekday field>>, for the first bad field from the left. A time matches the schedule when
its minute, hour, day, month and weekday are all in their fields' values (unlike classic cron, the day
of the month and the day of the week must both match).

cron_next(expr, after) returns the first matching time strictly after the time after, as
"YYYY-MM-DD HH:MM". after must have exactly that form (16 characters, digits elsewhere, "-" at positions
4 and 7, a space at 10, ":" at 13) and be a real time with a year from 1970 to 9990, or
<<errv:bad time>>; the schedule is checked first. Only the day of after and the 2,922 days after it are
searched (about eight years): if no time in them matches, return <<errv:no match>>. Years follow the
Gregorian calendar (a year divisible by 4 is a leap year, except years divisible by 100 that are not
divisible by 400); 1970-01-01 was a Thursday.

cron_due_now(expr) parses expr (with the errors above), reads the current time from the clock once, and
returns <<ok:true>> when the current minute (UTC) matches, <<ok:false>> otherwise. It must read the
clock and nothing else; cron_next must be pure.""",
     [ex("30 9 * * 1-5", "2026-12-25 10:00", expected="2026-12-28 09:30"),
      ex("0 0 29 2 *", "2025-03-01 00:00", expected="2028-02-29 00:00"),
      ex("* * * *", "2026-01-01 00:00", expected=Err("expected 5 fields")),
      ex("*/15 * * * *", "2026-12-31 23:59"), ex("0 12 1 1 *", "2026-01-01 12:00"), ex("0 0 29 2 1", "2026-01-01 00:00"),
      ex("0 0 31 4 *", "2026-01-01 00:00"), ex("5/20 3-4 * * 0", "1970-01-01 00:00"), ex("  59 23 31 12 *  ", "9990-12-31 23:59"),
      ex("60 * * * *", "2026-01-01 00:00"), ex("* 24 * * *", "x"), ex("* * 0 * *", "2026-01-01 00:00"),
      ex("* * * 13 *", "2026-01-01 00:00"), ex("* * * * 7", "2026-01-01 00:00"), ex("5-1 * * * *", "2026-01-01 00:00"),
      ex("*/0 * * * *", "2026-01-01 00:00"), ex("1,,2 * * * *", "2026-01-01 00:00"), ex("001 * * * *", "2026-01-01 00:00"),
      ex("* * * * *", "2026-02-30 00:00"), ex("* * * * *", "2026-1-01 00:00"), ex("* * * * *", "1969-12-31 23:59"),
      ex("* * * * *", "2024-02-29 23:59"), ex("0 0 1 3 *", "2100-02-28 12:00"), ex("0 0 29 2 *", "2096-03-01 00:00"),
      ex("10,5,*/30 */12 13 * 5", "2026-01-01 00:00"), ex("0 0 * * *", "2026-01-01 00:00 "), ex("1-5/2,40 0 1 1 *", "2026-01-01 00:02"),
      ex("* * * * *", call="cron_due_now", expected=True), ex("0 0 31 2 *", call="cron_due_now", expected=False),
      ex("x", call="cron_due_now"), ex("* * * * 0-6", call="cron_due_now"), ex("* * 30 2 *", call="cron_due_now"),
      ex("* * * 99 *", call="cron_due_now")],
     tier=2,
     also=["fn cron_due_now(expr: Str) -> Result<Bool, Str> uses Clock"],
     tags=["calendar", "parsing", "effects", "clock", "pure-core", "result"]),

task("200-symbolic-derivative", "Symbolic derivatives", "hard",
     "fn derivative_text(e: Expr, v: Str) -> Str",
     """<<types>>Write four functions on algebraic expressions: Num is an integer, Var a variable, Add and
Mul a sum and a product of two expressions, and Pow(base, k) is base to the integer power k.

derive(e, v) is the derivative of e with respect to the variable v, built by these rules and not
simplified: Num gives Num(0); Var(v) gives Num(1) and any other Var gives Num(0); Add(a, b) gives
Add(a', b'); Mul(a, b) gives Add(Mul(a', b), Mul(a, b')); Pow(a, k) gives Mul(Mul(Num(k), Pow(a, k - 1)), a'),
where a' and b' are the derivatives of a and b.

simplify(e) simplifies the children first, then applies the first rule that matches, once:
for Add(a, b): two Nums give their sum; a = Num(0) gives b; b = Num(0) gives a;
for Mul(a, b): two Nums give their product; a or b = Num(0) gives Num(0); a = Num(1) gives b; b = Num(1) gives a;
for Pow(a, k): k = 0 gives Num(1); k = 1 gives a; a Num base with k > 0 gives Num(base^k);
otherwise the node is kept, with its simplified children. Num and Var are unchanged.

to_text(e) writes an expression with as few parentheses as this needs: Add(a, b) is A + B, Mul(a, b) is
A * B and Pow(a, k) is A^K (K in decimal, possibly negative). The precedences are 1 for Add, 2 for
Mul, 3 for Pow, 4 for Var and for a Num of 0 or more, and 0 for a negative Num (written with its
minus sign, -5). An operand is put in parentheses when its precedence is lower than this: the left
side of an Add 1 and its right side 2; the left side of a Mul 2 and its right side 3; the base of a Pow 4.
So Add(x, Add(y, z)) is "x + (y + z)", Mul(Num(-2), x) is "(-2) * x", and Pow(Mul(x, y), 2) is "(x * y)^2".

derivative_text(e, v) is to_text(simplify(derive(e, v))). The hidden tests include expressions 150
levels deep; numbers stay well within 64 bits.""",
     [ex(POLY, "x", expected="3 * x^2 + 2"),
      ex(POLY, "x", call="derive", expected=add(mul(mul(num(3), pw(X, 2)), num(1)), add(mul(num(0), X), mul(num(2), num(1))))),
      ex(add(X, add(Y, var("z"))), call="to_text", expected="x + (y + z)"),
      ex(mul(X, Y), "y"), ex(num(7), "x"), ex(Y, "x"), ex(X, "x"), ex(pw(X, 0), "x"), ex(pw(X, 1), "x"),
      ex(pw(add(X, num(1)), 3), "x"), ex(pw(X, -1), "x"), ex(mul(X, pw(Y, 2)), "y"), ex(mul(num(-2), X), "x"),
      ex(pw(mul(X, Y), 2), call="to_text"), ex(mul(num(-2), X), call="to_text"), ex(add(num(-1), num(-2)), call="to_text"),
      ex(pw(num(-3), -2), call="to_text"), ex(mul(add(X, Y), mul(X, Y)), call="to_text"), ex(add(add(X, Y), X), call="to_text"),
      ex(mul(X, mul(Y, X)), call="to_text"), ex(pw(pw(X, 2), 3), call="to_text"),
      ex(add(num(2), num(3)), call="simplify"), ex(mul(add(num(0), X), num(1)), call="simplify"), ex(pw(num(2), 10), call="simplify"),
      ex(pw(num(0), 0), call="simplify"), ex(add(X, num(0)), call="simplify"), ex(mul(num(0), var("q")), call="simplify"),
      ex(pw(add(num(1), num(1)), -1), call="simplify"), ex(add(mul(num(1), num(1)), pw(X, 1)), call="simplify"),
      ex(pw(X, 3), "y", call="derive"), ex(var("q"), "q", call="derive"),
      ex(_deep_sum(150), "x"), ex(_deep_prod(12), "x"), ex(_deep_sum(150), "y")],
     tier=2,
     types=["enum Expr {\n    Num(Int),\n    Var(Str),\n    Add(Expr, Expr),\n    Mul(Expr, Expr),\n    Pow(Expr, Int),\n}"],
     variant_fields={"Num": ["value"], "Var": ["name"], "Add": ["left", "right"], "Mul": ["left", "right"],
                     "Pow": ["base", "exp"]},
     also=["fn derive(e: Expr, v: Str) -> Expr", "fn simplify(e: Expr) -> Expr", "fn to_text(e: Expr) -> Str"],
     tags=["recursive-enum", "recursion", "symbolic", "formatting"]),
]
