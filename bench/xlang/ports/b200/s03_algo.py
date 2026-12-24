"""DricsBench 200 specs, batch C (092-108): algorithms (graphs, DP, search) and closures.

The pipeline cannot express generic functions end to end (lib200 serializes values by their Drics type,
so a `T` cannot be encoded or decoded, and bench/run.py finds `fn name(` but not `fn name<T>(`), so the
higher-order tasks here use concrete element types.
"""
from lib200 import task, ex, Fn


def _lcg(n, seed, mod):
    out, s = [], seed
    for _ in range(n):
        s = s * 48271 % 2147483647
        out.append(s % mod)
    return out


def _words(n, seed):
    out = []
    for k, v in enumerate(_lcg(n, seed, 10 ** 6)):
        ln = 1 + v % 9
        out.append("".join(chr(97 + (v // (j + 1) + k) % 26) for j in range(ln)))
    return out


LEN = Fn("fn(s: Str) -> Int { s.len() }", "lambda s: len(s)", "|s: String| s.len() as i64",
         "(s) => s.length", "func(s string) int { return len(s) }")
NEG_LEN = Fn("fn(s: Str) -> Int { -s.len() }", "lambda s: -len(s)", "|s: String| -(s.len() as i64)",
             "(s) => -s.length", "func(s string) int { return -len(s) }")
COUNT_A = Fn('fn(s: Str) -> Int { s.split("a").len() - 1 }', 'lambda s: s.count("a")',
             "|s: String| s.matches('a').count() as i64", '(s) => s.split("a").length - 1',
             "func(s string) int { n := 0; for _, c := range s { if c == 'a' { n++ } }; return n }")
ZERO_S = Fn("fn(s: Str) -> Int { 0 }", "lambda s: 0", "|_s: String| 0", "(s) => 0", "func(s string) int { return 0 }")
LEN_MOD7 = Fn("fn(s: Str) -> Int { s.len() % 7 }", "lambda s: len(s) % 7", "|s: String| (s.len() % 7) as i64",
              "(s) => s.length % 7", "func(s string) int { return len(s) % 7 }")


def _pred(drics, py, rs, ts, go):
    return Fn(f"fn(v: Int) -> Bool {{ {drics} }}", f"lambda v: {py}", f"|v: i64| {rs}", f"(v) => {ts}",
              f"func(v int) bool {{ return {go} }}")


def _f(drics, py, rs, ts, go):
    return Fn(f"fn(v: Int) -> Int {{ {drics} }}", f"lambda v: {py}", f"|v: i64| {rs}", f"(v) => {ts}",
              f"func(v int) int {{ return {go} }}")


EVEN = _pred("v % 2 == 0", "v % 2 == 0", "v % 2 == 0", "v % 2 === 0", "v%2 == 0")
GT3 = _pred("v > 3", "v > 3", "v > 3", "v > 3", "v > 3")
NEVER = _pred("false", "False", "false", "false", "false")
NEG = _pred("v < 0", "v < 0", "v < 0", "v < 0", "v < 0")
MOD3 = _pred("v % 3 == 1", "v % 3 == 1", "v % 3 == 1", "v % 3 === 1", "v%3 == 1")

HALF = _f("v / 2", "v // 2", "v / 2", "Math.trunc(v / 2)", "v / 2")
SUCC = _f("v + 1", "v + 1", "v + 1", "v + 1", "v + 1")
CLAMP10 = _f("if v > 10 { v - 1 } else { v }", "v - 1 if v > 10 else v", "if v > 10 { v - 1 } else { v }",
             "v > 10 ? v - 1 : v", "func() int { if v > 10 { return v - 1 }; return v }()")
DIGSUM = _f("if v < 10 { v } else { v % 10 + v / 10 }", "v if v < 10 else v % 10 + v // 10",
            "if v < 10 { v } else { v % 10 + v / 10 }", "v < 10 ? v : v % 10 + Math.trunc(v / 10)",
            "func() int { if v < 10 { return v }; return v%10 + v/10 }()")
IDENT = _f("v", "v", "v", "v", "v")
SWING = _f("10 - v", "10 - v", "10 - v", "10 - v", "10 - v")


def _grid_open(n):
    rows = [["."] * n for _ in range(n)]
    rows[0][0] = "S"
    rows[n - 1][n - 1] = "E"
    return ["".join(r) for r in rows]


def _grid_snake(h, w):
    rows = []
    for i in range(h):
        if i % 2 == 0:
            rows.append(["."] * w)
        elif i % 4 == 1:
            rows.append(["#"] * (w - 1) + ["."])
        else:
            rows.append(["."] + ["#"] * (w - 1))
    rows[0][0] = "S"
    rows[h - 1][w - 1 if (h - 1) % 4 == 0 else 0] = "E"
    return ["".join(r) for r in rows]


def _edges_ring(n):
    return [[i, (i + 1) % n] for i in range(n)]


def _mst_rand(n, m, seed):
    vals = _lcg(3 * m, seed, 10 ** 6)
    return [{"u": vals[3 * k] % n, "v": vals[3 * k + 1] % n, "w": vals[3 * k + 2] % 1000} for k in range(m)]


SPECS = [
task("092-max-by", "Word with the largest key", "easy",
     "fn max_by(words: List<Str>, key: Fn(Str) -> Int) -> Option<Str>",
     """Return the word whose key(word) is largest. When several words share the largest key, the one
that comes first in the list wins. An empty list gives <<none>>. Words are ASCII.""",
     [ex(["pear", "fig", "banana", "kiwi"], LEN, expected="banana"),
      ex(["bb", "aa", "c"], LEN, expected="bb"),
      ex([], LEN, expected=None),
      ex(["x", "yy", "zzz", "w"], NEG_LEN, expected="x"),
      ex(["apple", "avocado", "banana", "aa"], COUNT_A),
      ex(["q", "r", "s"], ZERO_S),
      ex(["solo"], NEG_LEN),
      ex(["", "a", ""], NEG_LEN),
      ex(_words(400, 7), LEN_MOD7),
      ex(_words(400, 11), COUNT_A)],
     tags=["closures", "search"]),

task("093-partition", "Partition by a predicate", "easy",
     "fn partition_by(xs: List<Int>, pred: Fn(Int) -> Bool) -> List<List<Int>>",
     """Split xs into two lists and return them as a list of exactly two lists: first the elements for
which pred is <<true>>, then the elements for which it is <<false>>. Both keep the original order of
the elements, duplicates included. An empty list gives two empty lists.""",
     [ex([1, 2, 3, 4, 5, 6], EVEN, expected=[[2, 4, 6], [1, 3, 5]]),
      ex([5, 1, 4, 4, 2], GT3, expected=[[5, 4, 4], [1, 2]]),
      ex([], EVEN, expected=[[], []]),
      ex([3, 1, 2], NEVER),
      ex([-3, 0, -1, 7, -8], NEG),
      ex([-4, -3, -2, -1, 0, 1, 2], EVEN),
      ex([7], GT3),
      ex(_lcg(500, 3, 1000), MOD3)],
     tags=["closures", "lists"]),

task("094-grid-shortest-steps", "Shortest path in a grid", "medium",
     "fn shortest_steps(grid: List<Str>) -> Option<Int>",
     """The grid is a list of rows of equal length. Each character is "." (open), "#" (wall), "S" (the
start) or "E" (the end); there is exactly one "S" and exactly one "E". A step moves from a cell to an
adjacent cell up, down, left or right that is inside the grid and is not a wall ("S" and "E" are
open). Return the smallest number of steps from S to E, or <<none>> if E cannot be reached.""",
     [ex(["S..", ".#.", "..E"], expected=4),
      ex(["S#E"], expected=None),
      ex(["SE"], expected=1),
      ex(["S.#.", "..#.", "##..", "E..."]),
      ex(["E", ".", ".", "S"]),
      ex(["S.#", "##.", "..E"]),
      ex(_grid_open(40)),
      ex(_grid_snake(41, 30)),
      ex(["#####", "#S#E#", "#####"])],
     tags=["graphs", "bfs"]),

task("095-count-components", "Count connected components", "medium",
     "fn count_components(n: Int, edges: List<List<Int>>) -> Int",
     """An undirected graph has nodes 0 to n - 1. Each edge is a list of two node numbers [a, b], both in
range; an edge may connect a node to itself and the same edge may appear more than once. Return the
number of connected components (a node with no edges is a component on its own). n = 0 gives 0.""",
     [ex(5, [[0, 1], [1, 2], [3, 4]], expected=2),
      ex(4, [], expected=4),
      ex(0, [], expected=0),
      ex(3, [[0, 0], [1, 1], [0, 0]]),
      ex(6, [[5, 0], [4, 1], [3, 2], [2, 1], [0, 3]]),
      ex(1, []),
      ex(7, [[1, 2], [2, 1], [1, 2], [6, 5]]),
      ex(800, _edges_ring(400) + [[400 + i, 401 + i] for i in range(0, 398, 2)]),
      ex(1000, [[i, i + 1] for i in range(999)])],
     tags=["graphs", "union-find"]),

task("096-knapsack-01", "0/1 knapsack", "medium",
     "fn knapsack(weights: List<Int>, values: List<Int>, capacity: Int) -> Int",
     """Item i has weight weights[i] and value values[i]; the two lists have the same length. Choose a
set of items, each at most once, whose total weight is at most capacity, and return the largest total
value possible. Weights are at least 1, values and capacity at least 0. No items, or no item that
fits, gives 0.""",
     [ex([1, 3, 4, 5], [1, 4, 5, 7], 7, expected=9),
      ex([5], [10], 4, expected=0),
      ex([], [], 10, expected=0),
      ex([2, 2, 2], [3, 3, 3], 5),
      ex([10, 20, 30], [60, 100, 120], 50),
      ex([1, 1, 1], [0, 0, 0], 3),
      ex([4, 3], [9, 9], 0),
      ex([w % 37 + 1 for w in _lcg(60, 5, 1000)], [v % 101 for v in _lcg(60, 9, 1000)], 700),
      ex([3] * 40, [7] * 40, 100)],
     tags=["dp"]),

task("097-min-coins", "Fewest coins", "medium",
     "fn min_coins(coins: List<Int>, amount: Int) -> Option<Int>",
     """Return the smallest number of coins whose values add up to exactly amount, where every coin value
in coins (each at least 1; values may repeat) can be used any number of times. amount is at least 0;
amount 0 needs 0 coins. If amount cannot be made, return <<none>>.""",
     [ex([1, 2, 5], 11, expected=3),
      ex([2], 3, expected=None),
      ex([7, 3], 0, expected=0),
      ex([], 5),
      ex([], 0),
      ex([5, 10, 25], 30),
      ex([1, 3, 4], 6),
      ex([9, 6, 5, 1], 11),
      ex([7, 13, 29], 3000),
      ex([4, 6, 6], 2999)],
     tags=["dp", "option"]),

task("098-edit-distance", "Edit distance", "hard",
     "fn edit_distance(a: Str, b: Str) -> Int",
     """Return the Levenshtein distance between a and b: the smallest number of single-character
insertions, deletions and substitutions that turn a into b. A character is a Unicode code point, and
characters are compared exactly (case matters).""",
     [ex("kitten", "sitting", expected=3),
      ex("", "abc", expected=3),
      ex("same", "same", expected=0),
      ex("flaw", "lawn"),
      ex("abc", ""),
      ex("", ""),
      ex("Abc", "abc"),
      ex("café", "cafe"),
      ex("intention", "execution"),
      ex("".join(chr(97 + v % 4) for v in _lcg(220, 2, 1000)), "".join(chr(97 + v % 4) for v in _lcg(200, 4, 1000)))],
     tags=["dp", "strings"]),

task("099-lis-length", "Longest increasing subsequence", "hard",
     "fn lis_length(xs: List<Int>) -> Int",
     """Return the length of the longest strictly increasing subsequence of xs (elements kept in their
order, not necessarily adjacent; each one larger than the one before). An empty list gives 0. Lists
have up to 5000 elements, so a solution must be faster than trying every pair of positions.""",
     [ex([10, 9, 2, 5, 3, 7, 101, 18], expected=4),
      ex([3, 3, 3], expected=1),
      ex([], expected=0),
      ex([1, 2, 3, 4]),
      ex([5, -1, 4, -2, 3, 0, 8]),
      ex([0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15]),
      ex(_lcg(5000, 17, 100000)),
      ex(list(range(5000))),
      ex(list(range(5000, 0, -1))),
      ex([v % 50 for v in _lcg(5000, 23, 1000)])],
     tags=["dp", "binary-search"]),

task("100-is-bipartite", "Two-colourable graph", "medium",
     "fn is_bipartite(n: Int, edges: List<List<Int>>) -> Bool",
     """An undirected graph has nodes 0 to n - 1; each edge is a list of two node numbers [a, b], both in
range, and the same edge may appear more than once. Return <<true>> if the nodes can be coloured with
two colours so that every edge joins two nodes of different colours, otherwise <<false>>. An edge from
a node to itself makes that impossible. A graph with no edges (including n = 0) gives <<true>>.""",
     [ex(4, [[0, 1], [1, 2], [2, 3], [3, 0]], expected=True),
      ex(3, [[0, 1], [1, 2], [2, 0]], expected=False),
      ex(0, [], expected=True),
      ex(2, [[1, 1]]),
      ex(6, [[0, 1], [2, 3], [3, 4], [4, 2]]),
      ex(6, [[0, 1], [2, 3], [4, 5], [1, 0]]),
      ex(1000, _edges_ring(1000)),
      ex(999, _edges_ring(999)),
      ex(5, [])],
     tags=["graphs", "bfs"]),

task("101-count-in-range", "Count values in a range", "easy",
     "fn count_in_range(xs: List<Int>, lo: Int, hi: Int) -> Int",
     """xs is sorted in ascending order and may contain repeated values. Return how many elements x of
xs satisfy lo <= x <= hi. If lo > hi the answer is 0.""",
     [ex([1, 2, 2, 2, 5, 7], 2, 5, expected=4),
      ex([1, 3, 5], 6, 9, expected=0),
      ex([4, 4, 4], 5, 3, expected=0),
      ex([], 0, 10),
      ex([-5, -2, 0, 0, 3], -2, 0),
      ex([1, 2, 3], 1, 1),
      ex([1, 2, 3], -100, 100),
      ex(sorted(_lcg(3000, 31, 500)), 100, 249)],
     tags=["binary-search", "lists"]),

task("102-two-sum-indices", "Two sum with indices", "medium",
     "fn two_sum(xs: List<Int>, target: Int) -> Option<Pair>",
     """<<types>>Find two different positions i < j with xs[i] + xs[j] == target and return a
Pair whose left is i and whose right is j (0-based). If several pairs exist, choose the one with the smallest j, and
among those the smallest i. If there is none, return <<none>>.""",
     [ex([2, 7, 11, 15], 9, expected={"left": 0, "right": 1}),
      ex([3, 3], 6, expected={"left": 0, "right": 1}),
      ex([1, 2, 3], 7, expected=None),
      ex([], 0),
      ex([5], 10),
      ex([1, 4, 2, 3], 5),
      ex([0, -1, 2, -3, 1], -2),
      ex([4, 4, 4, 4], 8),
      ex([1, 2, 3, 2, 1], 2),
      ex(list(range(0, 4000, 2)) + [1], 3999)],
     types=["type Pair { left: Int, right: Int }"],
     tags=["maps", "records", "option"]),

task("103-max-window-sum", "Largest sum of k adjacent elements", "easy",
     "fn max_window_sum(xs: List<Int>, k: Int) -> Option<Int>",
     """Return the largest sum of k adjacent elements of xs (a window xs[i], ..., xs[i + k - 1]). If xs
has fewer than k elements, return <<none>>. <<requires:k >= 1>>""",
     [ex([1, 4, 2, 10, 2, 3, 1, 0, 20], 4, expected=24),
      ex([5, 1], 3, expected=None),
      ex([-3, -1, -2], 1, expected=-1),
      ex([], 1),
      ex([7], 1),
      ex([1, 2, 3], 3),
      ex([1, 2], 0, fails=True),
      ex([v - 500 for v in _lcg(3000, 41, 1000)], 50)],
     contracts=["requires"], tags=["sliding-window", "contracts"]),

task("104-fixed-point", "Iterate to a fixed point", "medium",
     "fn fixed_point(f: Fn(Int) -> Int, start: Int, limit: Int) -> Option<Int>",
     """Starting from v = start, repeat at most limit times: compute w = f(v); if w == v, return v;
otherwise set v = w. If no fixed point is found within limit calls of f, return <<none>>. So limit 0
always gives <<none>>, and f is called at most limit times.""",
     [ex(HALF, 100, 20, expected=0),
      ex(SUCC, 0, 1000, expected=None),
      ex(IDENT, 5, 1, expected=5),
      ex(IDENT, 5, 0),
      ex(HALF, 100, 7),
      ex(HALF, 100, 8),
      ex(CLAMP10, 15, 6),
      ex(CLAMP10, 15, 5),
      ex(DIGSUM, 99999, 10),
      ex(SWING, 3, 50),
      ex(SWING, 5, 50)],
     tags=["closures", "loop"]),

task("105-fib-mod", "Huge Fibonacci number modulo a prime", "hard",
     "fn fib_mod(n: Int) -> Int",
     """Return F(n) modulo 999983, where F(0) = 0, F(1) = 1 and F(k) = F(k - 1) + F(k - 2). n is between 0
and 10^15, so stepping through the sequence one term at a time is far too slow: use fast doubling or
2x2 matrix powers. Every product of two values below 999983 stays below 2^40, so ordinary integers are
enough.""",
     [ex(10, expected=55),
      ex(0, expected=0),
      ex(1, expected=1),
      ex(2), ex(50), ex(100), ex(999983), ex(123456789), ex(10 ** 15), ex(10 ** 15 - 1), ex(2 ** 49 + 12345)],
     tags=["math", "divide-and-conquer"]),

task("106-dedupe-words", "Remove repeated words, ignoring case", "easy",
     "fn dedupe_words(words: List<Str>) -> List<Str>",
     """Return the words with later repeats removed: a word is a repeat if an earlier word is equal to it
ignoring the case of letters. Words are ASCII. The kept words stay in their original order and keep
the spelling of their first occurrence. An empty list gives an empty list.""",
     [ex(["Apple", "pear", "apple", "PEAR", "fig"], expected=["Apple", "pear", "fig"]),
      ex(["a", "a", "a"], expected=["a"]),
      ex([], expected=[]),
      ex(["", "", "x"]),
      ex(["Go", "gO", "GO", "go!"]),
      ex(["b", "A", "c", "a", "B"]),
      ex(["one two", "One Two", "onetwo"]),
      ex([w.upper() if k % 3 == 0 else w for k, w in enumerate(_words(600, 13))])],
     tags=["strings", "sets"]),

task("107-distinct-permutations", "Sorted distinct permutations", "hard",
     "fn distinct_permutations(letters: Str) -> List<Str>",
     """Return every distinct arrangement of the characters of letters, each exactly once, sorted in
ascending order (strings compare character by character by code point). letters has at most 7
lowercase ASCII letters and may repeat letters, so "aab" gives "aab", "aba", "baa". The empty text
has one arrangement, the empty text.""",
     [ex("abc", expected=["abc", "acb", "bac", "bca", "cab", "cba"]),
      ex("aab", expected=["aab", "aba", "baa"]),
      ex("", expected=[""]),
      ex("z"),
      ex("zzzz"),
      ex("ba"),
      ex("cabd"),
      ex("fedcba"),
      ex("aabbccd"),
      ex("bbbaa")],
     tags=["recursion", "strings"]),

task("108-mst-weight", "Minimum spanning tree weight", "hard",
     "fn mst_weight(n: Int, edges: List<Edge>) -> Option<Int>",
     """<<types>>An undirected weighted graph has nodes 0 to n - 1; each Edge joins u and v (both in
range) with weight w >= 0. Several edges may join the same two nodes, and an edge with u == v is
allowed but never useful. Return the total weight of a minimum spanning tree: the smallest total
weight of a set of edges that connects all n nodes. If the graph is not connected, return <<none>>.
n = 0 and n = 1 give <<some:0>>.""",
     [ex(4, [{"u": 0, "v": 1, "w": 1}, {"u": 1, "v": 2, "w": 2}, {"u": 2, "v": 3, "w": 1},
             {"u": 3, "v": 0, "w": 4}, {"u": 0, "v": 2, "w": 3}], expected=4),
      ex(3, [{"u": 0, "v": 1, "w": 5}], expected=None),
      ex(1, [], expected=0),
      ex(0, []),
      ex(2, [{"u": 0, "v": 1, "w": 9}, {"u": 1, "v": 0, "w": 3}, {"u": 1, "v": 1, "w": 0}]),
      ex(3, [{"u": 0, "v": 0, "w": 1}, {"u": 1, "v": 2, "w": 1}]),
      ex(5, [{"u": 0, "v": 1, "w": 0}, {"u": 1, "v": 2, "w": 0}, {"u": 2, "v": 3, "w": 7},
             {"u": 3, "v": 4, "w": 0}, {"u": 4, "v": 0, "w": 2}]),
      ex(200, _mst_rand(200, 1500, 3)),
      ex(300, [{"u": i, "v": i + 1, "w": (i * 37) % 100} for i in range(299)]
          + [{"u": i, "v": (i * 7 + 3) % 300, "w": (i * 13) % 100} for i in range(300)])],
     types=["type Edge { u: Int, v: Int, w: Int }"],
     tags=["graphs", "greedy", "records", "option"]),
]
