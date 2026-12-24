"""DricsBench 200 specs, batch F: algorithms (graphs, DP, search), simulation and state machines (142-156).

All tier 2, hard. Large inputs come from a small fixed generator (_Lcg), so they are the same every build.
"""
from lib200 import task, ex, Err


class _Lcg:
    """MINSTD: next = state * 48271 % 2147483647."""

    def __init__(self, seed):
        self.s = seed

    def nxt(self, n):
        self.s = self.s * 48271 % 2147483647
        return self.s % n


# ---------------------------------------------------------------- generators for the large inputs

def _grid(h, w, seed, wall_pct):
    g = _Lcg(seed)
    rows = []
    for r in range(h):
        row = []
        for c in range(w):
            row.append("#" if g.nxt(100) < wall_pct else str(1 + g.nxt(9)))
        rows.append(row)
    rows[0][0] = "S"
    rows[h - 1][w - 1] = "G"
    return ["".join(r) for r in rows]


def _flat_grid(h, w):
    rows = [["1"] * w for _ in range(h)]
    rows[0][0] = "S"
    rows[h - 1][w - 1] = "G"
    return ["".join(r) for r in rows]


def _flow_graph(n, m, seed, cap):
    g = _Lcg(seed)
    edges = []
    for _ in range(m):
        u = g.nxt(n)
        v = g.nxt(n)
        edges.append([u, v, 1 + g.nxt(cap)])
    return edges


def _layered_flow(layers, width, seed):
    g = _Lcg(seed)
    n = layers * width + 2
    s, t = n - 2, n - 1
    edges = []
    for k in range(width):
        edges.append([s, k, 50 + g.nxt(50)])
        edges.append([(layers - 1) * width + k, t, 50 + g.nxt(50)])
    for L in range(layers - 1):
        for k in range(width):
            for _ in range(3):
                edges.append([L * width + k, (L + 1) * width + g.nxt(width), 1 + g.nxt(30)])
    return n, edges, s, t


def _digraph(n, m, seed):
    g = _Lcg(seed)
    return [[g.nxt(n), g.nxt(n)] for _ in range(m)]


def _ring_chain(k, size):
    """k rings of `size` vertices, ring i linked to ring i+1; vertices numbered so rings interleave."""
    n = k * size
    edges = []
    for i in range(k):
        vs = [j * k + (k - 1 - i) for j in range(size)]
        for a in range(size):
            edges.append([vs[a], vs[(a + 1) % size]])
        if i + 1 < k:
            edges.append([vs[0], (k - 2 - i)])
    return n, edges


def _meetings(n, seed, span, maxlen):
    g = _Lcg(seed)
    out = []
    for _ in range(n):
        s = g.nxt(span)
        out.append([s, s + 1 + g.nxt(maxlen)])
    return out


def _words(count, length, letters, seed):
    g = _Lcg(seed)
    seen, out = set(), []
    while len(out) < count:
        w = "".join(chr(97 + g.nxt(letters)) for _ in range(length))
        if w not in seen:
            seen.add(w)
            out.append(w)
    return out


def _text(n, letters, seed):
    g = _Lcg(seed)
    return "".join(chr(97 + g.nxt(letters)) for _ in range(n))


def _cars(n, ticks, seed, bias):
    g = _Lcg(seed)
    out = []
    for _ in range(n):
        lane = "NSEW"[g.nxt(4)] if g.nxt(100) >= bias else "NS"[g.nxt(2)]
        out.append({"at": g.nxt(ticks), "lane": lane})
    return out


def _customers(n, seed, gap, svc, vip_pct):
    g = _Lcg(seed)
    t, out = 0, []
    for _ in range(n):
        t += g.nxt(gap)
        out.append({"arrive": t, "service": 1 + g.nxt(svc), "vip": g.nxt(100) < vip_pct})
    k = len(out)
    for i in range(k - 1, 0, -1):  # shuffle so the list is not in arrival order
        j = g.nxt(i + 1)
        out[i], out[j] = out[j], out[i]
    return out


def _union_cmds(n, m, seed):
    g = _Lcg(seed)
    out = []
    for _ in range(m):
        k = g.nxt(10)
        if k < 5:
            out.append(f"union {g.nxt(n)} {g.nxt(n)}")
        elif k < 8:
            out.append(f"same {g.nxt(n)} {g.nxt(n)}")
        elif k < 9:
            out.append(f"size {g.nxt(n)}")
        else:
            out.append("count")
    return out


def _pairs(n, m, seed):
    g = _Lcg(seed)
    return [[g.nxt(n), g.nxt(n)] for _ in range(m)]


def _dims(n, seed, hi):
    g = _Lcg(seed)
    return [1 + g.nxt(hi) for _ in range(n + 1)]


def _jobs(layers, width, seed):
    g = _Lcg(seed)
    jobs = []
    for L in range(layers):
        for k in range(width):
            after = []
            if L > 0:
                for _ in range(1 + g.nxt(3)):
                    after.append(f"j{L - 1:02d}x{g.nxt(width):02d}")
            jobs.append({"name": f"j{L:02d}x{k:02d}", "days": 1 + g.nxt(9), "after": after})
    for i in range(len(jobs) - 1, 0, -1):
        j = g.nxt(i + 1)
        jobs[i], jobs[j] = jobs[j], jobs[i]
    return jobs


def _lfu_ops(m, keys, seed):
    g = _Lcg(seed)
    out = []
    for i in range(m):
        k = g.nxt(keys) if g.nxt(3) else g.nxt(keys // 10 + 1)
        if g.nxt(2):
            out.append(f"put {k} {i}")
        else:
            out.append(f"get {k}")
    return out


def _demand(days, seed, hi):
    g = _Lcg(seed)
    return [g.nxt(hi) for _ in range(days)]


def _job(name, days, after):
    return {"name": name, "days": days, "after": after}


def _car(at, lane):
    return {"at": at, "lane": lane}


def _cust(arrive, service, vip=False):
    return {"arrive": arrive, "service": service, "vip": vip}


_SUDOKU_EASY = ["53..7....", "6..195...", ".98....6.", "8...6...3", "4..8.3..1",
                "7...2...6", ".6....28.", "...419..5", "....8..79"]
_SUDOKU_HARD = ["8........", "..36.....", ".7..9.2..", ".5...7...", "....457..",
                "...1...3.", "..1....68", "..85...1.", ".9....4.."]
_SUDOKU_MED = ["..9748...", "7........", ".2.1.9...", "..7...24.", ".64.1.59.",
               ".98...3..", "...8.3.2.", "........6", "...2759.."]
_SUDOKU_DEAD = ["12345678.", "........9", ".........", ".........", ".........",
                ".........", ".........", ".........", "........."]
_SUDOKU_NOSOL = [".........", ".........", ".........", "....1....", ".........",
                 "......1..", ".........", "12.......", ".......1."]
# Two cells in row 0 must hold 1 and 2 with no way to place them: unsolvable, no clash among givens.
_SUDOKU_NOSOL2 = ["..3456789", "......1..", ".......2.", ".........", ".........",
                  ".........", ".........", ".........", "........."]

SPECS = [
task("142-grid-route", "Cheapest route on a weighted grid", "hard",
     "fn cheapest_route(grid: List<Str>) -> Result<Route, Str>",
     """<<types>>Write two functions about a grid given as a list of rows. Each character of a row is a cell:
`#` is a wall, a digit `1` to `9` is an open cell with that cost, and `S` (the start) and `G` (the goal)
are open cells of cost 1. A move goes one cell up (`U`), down (`D`), left (`L`) or right (`R`), never
outside the grid and never into a wall. The cost of a route is the sum of the costs of the cells it
enters; the cell it starts in is not counted.

route_costs(grid) returns a table of the grid's shape (one list per row) holding, for each cell, the
cost of the cheapest route from that cell to G (0 for G itself), or -1 for a wall or a cell from which G
cannot be reached.

cheapest_route(grid) returns the cheapest route from S to G: its cost and its moves as a text such as
"RRDL". If several routes share the cheapest cost, return the one whose moves text comes first in
alphabetical order (compare character by character; D < L < R < U). If G cannot be reached from S,
<<err:no route>>.

Both functions first check the grid, in this order, and stop at the first problem: if some row is not
as long as the first row, <<errv:ragged grid>>; a character that is not `#`, a digit `1` to `9`, `S`
or `G` gives <<errv:bad cell at R,C>> for the first such cell in reading order, with its 0-based row R
and column C (for example "bad cell at 0,3"); then a grid without exactly one S gives
<<errv:need one S>>, and one without exactly one G <<errv:need one G>>. A grid with no rows has no S.
Grids have up to 70 rows and 70 columns.""",
     [ex(["S11", "#91", "11G"], expected={"cost": 4, "moves": "RRDD"}),
      ex(["S9", "1G"], expected={"cost": 2, "moves": "DR"}),
      ex(["S1", "1G"], call="route_costs", expected=[[2, 1], [1, 0]]),
      ex(["S#G"], expected=Err("no route")),
      ex(["S1#", "11"], expected=Err("ragged grid")),
      ex(["S1x", "1G0"]), ex(["11", "1G"]), ex(["SS", "1G"]), ex(["S1", "11"]), ex([]),
      ex(["S1#", "#1#", "##G"], call="route_costs"),
      ex(["G"]), ex(["SG"]), ex(["G1S"]),
      ex(["S111", "1#91", "1191", "111G"]),
      ex(["S5", "5G", "x1"], call="route_costs"),
      ex(_flat_grid(12, 9)),
      ex(_grid(70, 70, 7, 25)),
      ex(_grid(70, 70, 11, 30)),
      ex(_grid(60, 70, 3, 22), call="route_costs"),
      ex(_flat_grid(60, 60))],
     tier=2,
     types=["type Route {\n    cost: Int\n    moves: Str\n}"],
     also=["fn route_costs(grid: List<Str>) -> Result<List<List<Int>>, Str>"],
     tags=["graphs", "shortest-path", "tie-break", "result"]),

task("143-max-flow", "Maximum flow and minimum cut", "hard",
     "fn max_flow(n: Int, edges: List<List<Int>>, source: Int, sink: Int) -> Int",
     """Write two functions about a flow network with vertices 0 to n-1 and directed edges, each a list
[from, to, capacity]. Several edges may join the same pair of vertices (their capacities add up), and an
edge from a vertex to itself carries nothing.

max_flow(n, edges, source, sink) returns the value of a maximum flow from source to sink.

min_cut(n, edges, source, sink) returns the source side of the smallest minimum cut: after a maximum
flow, the vertices that can be reached from source through the residual network (along an edge that
still has unused capacity, or backwards along an edge that carries flow), sorted ascending. This set
is the same for every maximum flow. It always contains source.

For each function: <<requires:n >= 2, source and sink are different vertices from 0 to n-1, and every
edge has exactly 3 numbers, both endpoints from 0 to n-1 and a capacity >= 0>> Networks have up to
400 vertices and 3000 edges.""",
     [ex(4, [[0, 1, 3], [0, 2, 2], [1, 2, 1], [1, 3, 2], [2, 3, 3]], 0, 3, expected=5),
      ex(4, [[0, 1, 4], [0, 2, 2], [1, 2, 1], [1, 3, 2], [2, 3, 3]], 0, 3, call="min_cut",
         expected=[0, 1]),
      ex(3, [[0, 1, 5]], 0, 2, expected=0),
      ex(3, [[0, 1, 5]], 0, 3, fails=True),
      ex(2, [[0, 1, 4], [0, 1, 6], [1, 0, 9], [0, 0, 7]], 0, 1),
      ex(2, [[0, 1, 4], [0, 1, 6], [1, 0, 9]], 1, 0, call="min_cut"),
      ex(3, [[0, 1, 5]], 0, 2, call="min_cut"),
      ex(4, [[0, 1, 0], [1, 3, 5]], 0, 3),
      ex(2, [[0, 1]], 0, 1, fails=True),
      ex(3, [[0, 1, 1]], 1, 1, call="min_cut", fails=True),
      ex(3, [[0, 1, -2]], 0, 2, fails=True),
      ex(6, [[0, 1, 16], [0, 2, 13], [1, 2, 10], [2, 1, 4], [1, 3, 12], [3, 2, 9], [2, 4, 14],
             [4, 3, 7], [3, 5, 20], [4, 5, 4]], 0, 5),
      ex(6, [[0, 1, 16], [0, 2, 13], [1, 2, 10], [2, 1, 4], [1, 3, 12], [3, 2, 9], [2, 4, 14],
             [4, 3, 7], [3, 5, 20], [4, 5, 4]], 0, 5, call="min_cut"),
      ex(4, [[0, 1, 1000000], [0, 2, 1000000], [1, 2, 1], [1, 3, 1000000], [2, 3, 1000000]], 0, 3),
      ex(300, _flow_graph(300, 3000, 5, 100), 0, 299),
      ex(300, _flow_graph(300, 3000, 5, 100), 0, 299, call="min_cut"),
      ex(*_layered_flow(10, 30, 9)),
      ex(*_layered_flow(12, 25, 13), call="min_cut"),
      ex(400, _flow_graph(400, 2500, 21, 1000000), 3, 7)],
     tier=2, contracts=["requires"],
     also=[{"sig": "fn min_cut(n: Int, edges: List<List<Int>>, source: Int, sink: Int) -> List<Int>",
            "contracts": ["requires"]}],
     tags=["graphs", "max-flow", "contracts"]),

task("144-strong-components", "Strongly connected components in order", "hard",
     "fn strong_components(n: Int, edges: List<List<Int>>) -> List<List<Int>>",
     """Write two functions about a directed graph with vertices 0 to n-1 and edges given as lists
[from, to]; repeated edges and edges from a vertex to itself may appear. Two vertices are in the same
strongly connected component when each can be reached from the other.

strong_components(n, edges) returns the components, each sorted ascending, in this order: build the
list one component at a time, and each time take, among the components not yet listed whose incoming
edges (from other components) all come from components already listed, the one with the smallest
vertex. So whenever an edge joins two components, the one it leaves comes first. With n = 0 the
result is empty.

component_links(n, edges) returns the edges between components: a list [i, j] for each pair of
different components where some edge leads from a vertex of component i to a vertex of component j,
with i and j the positions (from 0) of the components in the list strong_components returns. Each pair
appears once, sorted by i, then by j.

For each function: <<requires:n >= 0 and every edge has exactly 2 numbers, each from 0 to n-1>>
Graphs have up to 3000 vertices and paths through all of them, so a recursive search may go 3000 calls
deep.""",
     [ex(5, [[0, 1], [1, 0], [1, 2], [3, 2], [2, 4], [4, 2]], expected=[[0, 1], [3], [2, 4]]),
      ex(3, [[2, 1], [1, 0]], expected=[[2], [1], [0]]),
      ex(5, [[0, 1], [1, 0], [1, 2], [3, 2], [2, 4], [4, 2]], call="component_links",
         expected=[[0, 2], [1, 2]]),
      ex(0, []), ex(1, [[0, 0]]), ex(4, []), ex(3, [[0, 3]], fails=True),
      ex(2, [[0]], call="component_links", fails=True),
      ex(6, [[5, 4], [4, 5], [3, 1], [1, 3], [5, 1], [4, 3], [0, 2]]),
      ex(6, [[5, 4], [4, 5], [3, 1], [1, 3], [5, 1], [4, 3], [0, 2]], call="component_links"),
      ex(8, [[0, 1], [1, 2], [2, 0], [2, 3], [3, 4], [4, 5], [5, 3], [6, 5], [6, 7], [7, 6], [1, 1], [2, 3]]),
      ex(8, [[0, 1], [1, 2], [2, 0], [2, 3], [3, 4], [4, 5], [5, 3], [6, 5], [6, 7], [7, 6], [2, 3], [0, 4]],
         call="component_links"),
      ex(3000, [[i, i + 1] for i in range(2999)] + [[2999, 0]]),
      ex(3000, [[i + 1, i] for i in range(2999)]),
      ex(*_ring_chain(60, 40)),
      ex(*_ring_chain(50, 30), call="component_links"),
      ex(2000, _digraph(2000, 2600, 17)),
      ex(1500, _digraph(1500, 1700, 23), call="component_links")],
     tier=2, contracts=["requires"],
     also=[{"sig": "fn component_links(n: Int, edges: List<List<Int>>) -> List<List<Int>>",
            "contracts": ["requires"]}],
     tags=["graphs", "scc", "topological", "contracts"]),

task("145-meeting-rooms", "Assign meetings to rooms", "hard",
     "fn assign_rooms(meetings: List<List<Int>>) -> List<Int>",
     """Write two functions that assign meetings to rooms. Each meeting is a list [start, end] and
occupies its room from start up to, but not including, end, so a room whose meeting ends at 10 is free
for a meeting that starts at 10.

assign_rooms(meetings) handles the meetings in order of start time, and meetings with the same start
in their order in the list. Each meeting goes to the free room with the smallest number; if no room is
free at its start, a new room is opened, numbered one more than the highest room so far (the first
room is 0). It returns the room of each meeting, in the order of the input list.

rooms_needed(meetings) returns how many rooms assign_rooms opens (0 for no meetings).

For each function: <<requires:every meeting has exactly 2 numbers [start, end] with 0 <= start < end>>
There are up to 20000 meetings.""",
     [ex([[0, 30], [5, 10], [15, 20]], expected=[0, 1, 1]),
      ex([[10, 20], [0, 10], [0, 5], [5, 10]], expected=[0, 0, 1, 1]),
      ex([[0, 30], [5, 10], [15, 20]], call="rooms_needed", expected=2),
      ex([]), ex([], call="rooms_needed"), ex([[3, 3]], fails=True),
      ex([[1, 2, 3]], call="rooms_needed", fails=True), ex([[-1, 4]], fails=True),
      ex([[0, 10], [0, 10], [0, 10], [10, 11], [5, 12], [10, 12]]),
      ex([[1, 5], [2, 6], [3, 7], [5, 9], [6, 8], [4, 5]]),
      ex([[1, 5], [2, 6], [3, 7], [5, 9], [6, 8], [4, 5]], call="rooms_needed"),
      ex([[0, 100]] + [[i, i + 1] for i in range(0, 50)]),
      ex([[i, i + 50] for i in range(100)] + [[200, 201]]),
      ex(_meetings(20000, 3, 100000, 400)),
      ex(_meetings(20000, 8, 1000000, 50000), call="rooms_needed"),
      ex(_meetings(8000, 12, 50, 30)),
      ex([[0, 1000000000 - i] for i in range(3000)])],
     tier=2, contracts=["requires"],
     also=[{"sig": "fn rooms_needed(meetings: List<List<Int>>) -> Int", "contracts": ["requires"]}],
     tags=["greedy", "heap", "intervals", "contracts"]),

task("146-sudoku", "Solve a sudoku", "hard",
     "fn solve_sudoku(rows: List<Str>) -> Result<List<Str>, Str>",
     """Write two functions for 9x9 sudoku. A puzzle is a list of 9 rows of 9 characters, each a digit
`1` to `9` (a given) or `.` (an empty cell). A solution fills every empty cell so that each row, each
column and each of the nine 3x3 boxes holds every digit 1 to 9 once, keeping the givens.

solve_sudoku(rows) returns the solution as 9 rows of 9 digits. If the puzzle has several solutions,
return the one whose 81 digits, read row by row, form the smallest number. It checks, in this order:
not exactly 9 rows of exactly 9 characters gives <<errv:bad shape>>; any other character than `1`-`9`
and `.` gives <<errv:bad character>>; two equal givens in one row, column or box give
<<errv:invalid puzzle>>; a puzzle without a solution gives <<errv:no solution>>.

candidates(rows, r, c) returns the digits that may go in the empty cell at 0-based row r and column
c, ignoring all other empty cells: the digits not given in its row, column or box, ascending, as a text
such as "147". For a cell that holds a digit it returns the empty text.
<<requires:rows is 9 rows of 9 characters, each `1`-`9` or `.`, and 0 <= r < 9 and 0 <= c < 9>>""",
     [ex(_SUDOKU_EASY, expected=["534678912", "672195348", "198342567", "859761423", "426853791",
                                 "713924856", "961537284", "287419635", "345286179"]),
      ex(["11......."] + ["........."] * 8, expected=Err("invalid puzzle")),
      ex(_SUDOKU_EASY, 0, 2, call="candidates", expected="124"),
      ex(["........."] * 9),
      ex(["........."] * 8, expected=Err("bad shape")), ex(["........."] * 8 + [".........."]),
      ex(["........."] * 8 + ["....0...."]), ex(["........."] * 8 + ["...x"]),
      ex(_SUDOKU_DEAD), ex(_SUDOKU_NOSOL2), ex(_SUDOKU_NOSOL),
      ex(["1........", ".........", ".........", ".........", ".........", ".........",
          ".........", ".........", "1........"]),
      ex(["1........", ".........", "..1......", ".........", ".........", ".........",
          ".........", ".........", "........."]),
      ex(_SUDOKU_HARD), ex(_SUDOKU_MED),
      ex([r for r in ["534678912", "672195348", "198342567", "859761423", "426853791",
                      "713924856", "961537284", "287419635", "34528617."]]),
      ex(["..3456789"] + ["........."] * 8),
      ex(_SUDOKU_EASY, 4, 4, call="candidates"), ex(_SUDOKU_EASY, 0, 0, call="candidates"),
      ex(_SUDOKU_HARD, 8, 8, call="candidates"), ex(["........."] * 9, 3, 3, call="candidates"),
      ex(_SUDOKU_EASY, 9, 0, call="candidates", fails=True),
      ex(["........."] * 8, 0, 0, call="candidates", fails=True)],
     tier=2,
     also=[{"sig": "fn candidates(rows: List<Str>, r: Int, c: Int) -> Str", "contracts": ["requires"]}],
     tags=["search", "backtracking", "result"]),

task("147-word-ladder", "Shortest word ladders", "hard",
     "fn ladder(start: Str, goal: Str, words: List<Str>) -> Ladder",
     """<<types>>Write two functions about word ladders. Words are lowercase ASCII. A ladder from start to
goal is a list of words that begins with start and ends with goal, where each word after the first
differs from the word before it in exactly one position (same length) and is in the list words. Words
repeated in the list count once, and words of a different length are never used.

ladder(start, goal, words) returns steps, the number of words in the shortest ladder, and ways, the
number of different shortest ladders. When start equals goal, the answer is steps 1 and ways 1 (the
ladder holding just start). When there is no ladder, both are 0.

one_letter_moves(word, words) returns the distinct words of the list that differ from word in exactly
one position, sorted. There are up to 3000 words.""",
     [ex("hit", "cog", ["hot", "dot", "dog", "lot", "log", "cog"], expected={"steps": 5, "ways": 2}),
      ex("aa", "bb", ["ab", "ba", "bb"], expected={"steps": 3, "ways": 2}),
      ex("hot", ["dot", "hat", "hot", "hit", "dot", "hott", "dog"], call="one_letter_moves",
         expected=["dot", "hat", "hit"]),
      ex("abc", "abc", []), ex("abc", "xyz", ["xyz"]), ex("ab", "cd", ["cd", "ad", "ad", "cb"]),
      ex("hit", "cog", ["hot", "dot", "dog", "lot", "log"]),
      ex("a", "c", ["a", "b", "c"]), ex("ab", "ab", ["ab", "ac"]),
      ex("x", [], call="one_letter_moves"), ex("abc", ["abc", "abd", "xbc", "ab", "abcd", "bbb"],
                                              call="one_letter_moves"),
      ex("aaaa", "dddd", [a + b + c + d for a in "abcd" for b in "abcd" for c in "abcd" for d in "abcd"]),
      ex("aaaaaa", "bbbbbb", [format(i, "06b").replace("0", "a").replace("1", "b") for i in range(64)]),
      ex("aaaa", "hhhh", _words(3000, 4, 8, 5)),
      ex("abcd", "hgfe", _words(2500, 4, 8, 9)),
      ex("aaaaa", "eeeee", _words(3000, 5, 5, 31)),
      ex("abcde", _words(3000, 5, 6, 2), call="one_letter_moves")],
     tier=2,
     types=["type Ladder {\n    steps: Int\n    ways: Int\n}"],
     also=["fn one_letter_moves(word: Str, words: List<Str>) -> List<Str>"],
     tags=["graphs", "bfs", "counting"]),

task("148-palindrome-subsequence", "Smallest longest palindromic subsequence", "hard",
     "fn best_palindrome(s: Str) -> Str",
     """Write two functions. A subsequence of s keeps some of its characters (possibly none) in their
order. A palindrome reads the same forwards and backwards. s holds lowercase ASCII letters only.

palindrome_length(s) returns the length of the longest palindromic subsequence of s (0 for the empty
text).

best_palindrome(s) returns a longest palindromic subsequence of s; if there are several different
ones, the one that comes first in alphabetical order. The texts have up to 700 characters.""",
     [ex("bbbab", expected="bbbb"), ex("character", expected="carac"),
      ex("character", call="palindrome_length", expected=5),
      ex(""), ex("", call="palindrome_length"), ex("z"), ex("abc"), ex("cba"), ex("abca"),
      ex("bacab"), ex("abcdcbaxyzzyx"), ex("babcbab"), ex("zaybycxaz"), ex("aabbaa"),
      ex("cbbd", call="palindrome_length"),
      ex(_text(700, 26, 3)), ex(_text(700, 4, 7)),
      ex(_text(700, 3, 11), call="palindrome_length"),
      ex(_text(350, 26, 17) + _text(350, 26, 17)[::-1])],
     tier=2,
     also=["fn palindrome_length(s: Str) -> Int"],
     tags=["dp", "strings", "tie-break"]),

task("149-traffic-light", "Traffic light with car queues", "hard",
     "fn traffic(green_ns: Int, green_ew: Int, yellow: Int, cars: List<Car>, ticks: Int) -> List<Int>",
     """<<types>>Simulate a traffic light at a crossing for ticks time steps, numbered 0 to ticks - 1.
Cars wait in four queues, one per lane: "N" and "S" (the north-south road, NS) and "E" and "W" (the
east-west road, EW). The light goes through four phases in a cycle: NS green, NS yellow, EW green, EW
yellow, then NS green again. It starts in NS green at tick 0. Each phase starts with its full time:
green_ns ticks for NS green, green_ew ticks for EW green, and yellow ticks for each yellow phase.

Each tick does these steps in order. First, every car whose at equals the tick joins the back of its
lane's queue, in list order. Second, if the light is green for a road, the front car of each of that
road's two lanes (if the lane has one) leaves at this tick. Third, the phase's remaining time goes down
by 1, and the light moves to the next phase if that time is used up, or if the phase is green and, after
the second step, both lanes of its road are empty while some lane of the other road is not.

traffic(green_ns, green_ew, yellow, cars, ticks) returns, for each car in list order, the tick at which
it left, or -1 if it has not left by the end (cars with at >= ticks never arrive).

light_log(green_ns, green_ew, yellow, cars, ticks) returns the phase during each tick (the phase at
the second step), as "NS green", "NS yellow", "EW green" or "EW yellow".

For each function: <<requires:green_ns >= 1, green_ew >= 1, yellow >= 1, ticks >= 0, and every car has
at >= 0 and a lane of "N", "S", "E" or "W">> The cars are in any order; there are up to 5000 cars and
10000 ticks.""",
     [ex(2, 2, 1, [_car(0, "N"), _car(0, "N"), _car(0, "E"), _car(1, "S")], 8,
         expected=[0, 1, 3, 1]),
      ex(3, 2, 1, [], 4, expected=[]),
      ex(2, 2, 1, [_car(0, "N"), _car(0, "N"), _car(0, "E"), _car(1, "S")], 8, call="light_log",
         expected=["NS green", "NS green", "NS yellow", "EW green", "EW green", "EW yellow", "NS green",
                   "NS green"]),
      ex(3, 2, 1, [_car(0, "E")], 10, call="light_log"),
      ex(3, 2, 1, [_car(0, "E"), _car(5, "W"), _car(5, "N")], 10),
      ex(1, 1, 1, [_car(9, "N"), _car(0, "W"), _car(3, "W")], 9),
      ex(2, 2, 1, [_car(0, "X")], 5, fails=True),
      ex(0, 2, 1, [], 5, call="light_log", fails=True),
      ex(2, 2, 1, [_car(-1, "N")], 5, fails=True),
      ex(4, 3, 2, [_car(0, "N")] * 6 + [_car(0, "E")] * 3 + [_car(2, "S")] * 2, 30),
      ex(4, 3, 2, [_car(0, "N")] * 6 + [_car(0, "E")] * 3 + [_car(2, "S")] * 2, 30, call="light_log"),
      ex(5, 5, 1, [], 0), ex(5, 5, 1, [], 0, call="light_log"),
      ex(5, 5, 2, [_car(t, "W") for t in range(0, 40, 3)] + [_car(t, "N") for t in range(1, 40, 7)], 50),
      ex(10, 6, 3, _cars(5000, 9000, 4, 0), 10000),
      ex(4, 8, 2, _cars(5000, 6000, 6, 50), 7000),
      ex(7, 3, 2, _cars(1500, 3000, 8, 30), 3000, call="light_log")],
     tier=2, contracts=["requires"],
     types=["type Car {\n    at: Int\n    lane: Str\n}"],
     also=[{"sig": "fn light_log(green_ns: Int, green_ew: Int, yellow: Int, cars: List<Car>, ticks: Int) -> List<Str>",
            "contracts": ["requires"]}],
     tags=["simulation", "state-machine", "queues", "contracts"]),

task("150-bank-tellers", "Bank tellers with priority customers", "hard",
     "fn serve_bank(tellers: Int, patience: Int, customers: List<Customer>) -> List<Visit>",
     """<<types>>Simulate a bank with tellers numbered 0 to tellers - 1. Times are whole numbers. A
customer who starts being served at time s by a teller keeps that teller busy until s + service.

At each time t, these steps happen in order. First, every teller whose customer finishes at t becomes
free. Second, every customer with arrive equal to t joins the waiting line. Third, while some teller is
free and someone is waiting, the next customer starts at t with the free teller that has the smallest
number. The next customer is chosen like this: a waiting customer has priority if vip is true or if
they have waited at least patience (t - arrive >= patience). If anyone waiting has priority, choose
among those, otherwise among everyone waiting; take the earliest arrive, and on a tie the customer who
comes first in the list.

serve_bank(tellers, patience, customers) returns, for each customer in list order, the start time and
the teller.

teller_busy(tellers, patience, customers) returns, for each teller, the total time it spends serving
customers.

For each function: <<requires:tellers >= 1, patience >= 0, and every customer has arrive >= 0 and
service >= 1>> The customers are in any order; there are up to 5000 of them, and times can exceed
1000000000.""",
     [ex(1, 100, [_cust(0, 5), _cust(1, 2), _cust(2, 2, True)],
         expected=[{"start": 0, "teller": 0}, {"start": 7, "teller": 0}, {"start": 5, "teller": 0}]),
      ex(2, 3, [_cust(0, 10), _cust(0, 4), _cust(1, 1), _cust(2, 1, True), _cust(4, 1, True)],
         expected=[{"start": 0, "teller": 0}, {"start": 0, "teller": 1}, {"start": 4, "teller": 1},
                   {"start": 5, "teller": 1}, {"start": 6, "teller": 1}]),
      ex(2, 3, [_cust(0, 10), _cust(0, 4), _cust(1, 1), _cust(2, 1, True), _cust(4, 1, True)],
         call="teller_busy", expected=[10, 7]),
      ex(3, 0, []), ex(3, 0, [], call="teller_busy"),
      ex(0, 1, [], fails=True), ex(1, 1, [_cust(0, 0)], call="teller_busy", fails=True),
      ex(1, -1, [_cust(0, 1)], fails=True),
      ex(2, 5, [_cust(10, 3), _cust(10, 3), _cust(10, 3), _cust(10, 3, True)]),
      ex(1, 0, [_cust(5, 2), _cust(3, 2, True), _cust(4, 2)]),
      ex(1, 2, [_cust(0, 4), _cust(1, 1), _cust(2, 1), _cust(3, 1, True), _cust(4, 1, True)]),
      ex(3, 1, [_cust(0, 3), _cust(3, 1), _cust(3, 1), _cust(1, 2), _cust(2, 2, True), _cust(3, 5)]),
      ex(2, 4, [_cust(1000000000, 7), _cust(1000000001, 3), _cust(5, 1000000000, True),
                _cust(999999999, 4)]),
      ex(1, 1000, [_cust(i, 3, i % 5 == 4) for i in range(30)]),
      ex(3, 50, _customers(5000, 3, 4, 12, 15)),
      ex(5, 1000, _customers(5000, 7, 3, 20, 10), call="teller_busy"),
      ex(2, 20, [_cust(c["arrive"] * 300000, c["service"] * 400000, c["vip"])
                 for c in _customers(4000, 11, 4, 5, 25)])],
     tier=2, contracts=["requires"],
     types=["type Customer {\n    arrive: Int\n    service: Int\n    vip: Bool\n}",
            "type Visit {\n    start: Int\n    teller: Int\n}"],
     also=[{"sig": "fn teller_busy(tellers: Int, patience: Int, customers: List<Customer>) -> List<Int>",
            "contracts": ["requires"]}],
     tags=["simulation", "events", "heap", "contracts"]),

task("151-automaton-cycle", "First repeat of a cellular automaton", "hard",
     "fn find_repeat(rule: Int, cells: Str) -> Repeat",
     """<<types>>Write two functions for a one-dimensional cellular automaton. A row of cells is a text of
`#` (on) and `.` (off), and it wraps around: the left neighbour of the first cell is the last cell,
and the right neighbour of the last cell is the first. rule is a number from 0 to 255.

next_row(rule, cells) returns the next row: the new value of each cell is bit k of rule (bit 0 is the
lowest), where k = 4 * left + 2 * self + right, counting an on cell as 1 and an off cell as 0, all
taken from the old row. For a row of one cell, the cell is its own left and right neighbour.

find_repeat(rule, cells) runs the automaton from generation 0 (the row cells; generation g + 1 is
next_row of generation g) until a generation equals an earlier one. It returns start, the earlier
generation's number, and period, the distance between the two, for the first generation that repeats.

For each function: <<requires:0 <= rule <= 255, and cells is not empty and holds only `#` and `.`>>
Rows have up to 20 cells, and a repeat may take tens of thousands of generations.""",
     [ex(90, "...#...", call="next_row", expected="..#.#.."),
      ex(204, "#..#", expected={"start": 0, "period": 1}),
      ex(30, "#..", expected={"start": 2, "period": 1}),
      ex(110, "#", call="next_row"), ex(0, "##.#"), ex(255, "...."), ex(51, "#.##"),
      ex(30, "....#....", call="next_row"), ex(184, "##..#.#...", call="next_row"),
      ex(256, "#", fails=True), ex(30, "", call="next_row", fails=True), ex(30, "#o#", fails=True),
      ex(184, "##..#.#..."), ex(90, "...#..."), ex(110, "#........."),
      ex(30, "......#..........."),
      ex(30, "#.......#......#"),
      ex(106, "#..#.##.###....##"),
      ex(30, ".#.#..######.....#.#"),
      ex(30, ".#..##.#...#.#.....")],
     tier=2, contracts=["requires"],
     types=["type Repeat {\n    start: Int\n    period: Int\n}"],
     also=[{"sig": "fn next_row(rule: Int, cells: Str) -> Str", "contracts": ["requires"]}],
     tags=["simulation", "cycle-detection", "contracts"]),

task("152-union-find", "Union-find command runner", "hard",
     "fn run_sets(n: Int, commands: List<Str>) -> Result<List<Str>, Str>",
     """Write two functions about disjoint sets of the elements 0 to n-1, which start as n sets of one.

run_sets(n, commands) runs the commands in order and returns their output lines. A command is words
separated by single spaces: "union A B" joins the sets of A and B (no output); "same A B" outputs
"yes" if A and B are in the same set, else "no"; "size A" outputs the number of elements in A's set;
"count" outputs the number of sets. Numbers are output in decimal. Each argument must be one to nine
decimal digits (leading zeros allowed), naming an element from 0 to n-1. The first bad command stops
the run with an error, where N is its 1-based position in the list: an unknown first word or a wrong
number of words gives <<errv:line N: bad command>>; otherwise the first argument, left to right,
that is not one to nine digits gives <<errv:line N: bad number>>, or that is not below n gives
<<errv:line N: out of range>>. An empty line, or one with extra spaces, has the wrong words.

groups(n, pairs) joins the sets of a and b for each pair [a, b] and returns all the sets, each sorted
ascending, ordered by their smallest element. <<requires:n >= 0 and every pair has exactly 2 numbers,
each from 0 to n-1>> There are up to 20000 elements and 30000 commands or pairs.""",
     [ex(5, ["union 0 1", "same 0 1", "same 1 2", "size 1", "count"], expected=["yes", "no", "2", "4"]),
      ex(3, ["union 0 1", "size 7"], expected=Err("line 2: out of range")),
      ex(6, [[0, 1], [4, 5], [5, 0]], call="groups", expected=[[0, 1, 4, 5], [2], [3]]),
      ex(0, []), ex(0, ["count"]), ex(3, ["count", ""]), ex(3, ["count 1"]), ex(3, ["joins 1 2"]),
      ex(3, ["union 1  2"]), ex(3, ["union 1 x"]), ex(3, ["union -1 2"]), ex(3, ["union 9 x"]),
      ex(3, ["size 002", "union 2 2", "size 2", "same 2 2"]), ex(3, ["same 1 2 "]),
      ex(3, ["union 0 1", "union 1 2", "union 2 0", "size 0", "count", "same 0 2"]),
      ex(0, [], call="groups"), ex(3, [], call="groups"), ex(3, [[0, 3]], call="groups", fails=True),
      ex(20000, _union_cmds(20000, 30000, 7)),
      ex(20000, [f"union {i} {i + 1}" for i in range(19999)] + ["size 0", "count", "same 0 19999"]),
      ex(20000, _pairs(20000, 15000, 3), call="groups")],
     tier=2,
     also=[{"sig": "fn groups(n: Int, pairs: List<List<Int>>) -> List<List<Int>>", "contracts": ["requires"]}],
     tags=["union-find", "parsing", "result"]),

task("153-matrix-chain", "Matrix chain order", "hard",
     "fn chain_order(dims: List<Int>) -> Chain",
     """<<types>>Write two functions about multiplying a chain of matrices. dims describes n = len(dims) - 1
matrices: matrix k (from 0) has dims[k] rows and dims[k + 1] columns. The matrices are named by
capital letters in order: A, B, C, and so on. Multiplying a p x q matrix by a q x r matrix costs
p * q * r and gives a p x r matrix. An order is either one matrix's letter, or "(", an order for a first
run of the matrices, an order for the rest of the run, and ")", with no spaces: for three matrices,
"((AB)C)" and "(A(BC))".

chain_order(dims) returns the smallest total cost of multiplying all n matrices, and an order that
achieves it. When several split points give the smallest cost for a run, split it so that its first
part is as short as possible; this rule applies to every run in the order. One matrix costs 0 and its
order is "A".

chain_cost(dims, order) returns the total cost of multiplying in the given order. If order is not an
order of exactly the n matrices A, B, C, ... in sequence, <<err:bad order>>.

For each function: <<requires:2 <= len(dims) <= 27 and every number in dims is >= 1>>""",
     [ex([10, 30, 5, 60], expected={"cost": 4500, "order": "((AB)C)"}),
      ex([2, 2, 2, 2], expected={"cost": 16, "order": "(A(BC))"}),
      ex([10, 30, 5, 60], "(A(BC))", call="chain_cost", expected=27000),
      ex([10, 30, 5, 60], "(AB)C", call="chain_cost", expected=Err("bad order")),
      ex([5, 7]), ex([4, 5, 6]), ex([1, 2, 3, 4, 3]), ex([40, 20, 30, 10, 30]),
      ex([3], fails=True), ex([5, 0, 3], "(AB)", call="chain_cost", fails=True),
      ex([5, 7], "A", call="chain_cost"), ex([5, 7], "B", call="chain_cost"),
      ex([5, 7, 3], "(BA)", call="chain_cost"), ex([5, 7, 3], "(AB", call="chain_cost"),
      ex([5, 7, 3], "((AB))", call="chain_cost"), ex([5, 7, 3], "", call="chain_cost"),
      ex([5, 7, 3, 2], "((AB)C)", call="chain_cost"), ex([5, 7, 3, 2], "(A B)", call="chain_cost"),
      ex([5, 7, 3, 2], "((AB)C)D", call="chain_cost"),
      ex([2] * 27), ex(_dims(26, 5, 100)), ex(_dims(26, 9, 1000)),
      ex(_dims(26, 9, 1000), "(" * 25 + "A" + "".join(chr(66 + i) + ")" for i in range(25)),
         call="chain_cost")],
     tier=2, contracts=["requires"],
     types=["type Chain {\n    cost: Int\n    order: Str\n}"],
     also=[{"sig": "fn chain_cost(dims: List<Int>, order: Str) -> Result<Int, Str>", "contracts": ["requires"]}],
     tags=["dp", "parsing", "tie-break", "contracts"]),

task("154-critical-path", "Project schedule and critical path", "hard",
     "fn critical_path(jobs: List<Job>) -> Result<Plan, Str>",
     """<<types>>Write two functions that schedule a project. Each job has a name, a length in days and the
names of the jobs that must finish before it starts (after). A job starts as soon as all of those have
finished (at day 0 if it has none) and finishes days later.

earliest_starts(jobs) returns a map from each job's name to its start day.

critical_path(jobs) returns finish, the day the last job finishes (0 for no jobs), and path, a chain
of job names found like this: begin with the job that finishes last (on a tie, the smallest name);
then, while the current job has jobs in its after list, move to the one of them that finishes last (on
a tie, the smallest name). The path lists these jobs from the first started to the last.

Both functions check the jobs first, in this order: the first job (in list order) whose name was
already used by an earlier job gives <<errv:duplicate job NAME>>; then a name in an after list that is
not a job's name gives <<errv:unknown job NAME>> for the first such name, reading the jobs in order and
each after list in order; then if some job must, directly or through other jobs, finish before it
starts itself, <<errv:cycle>>.

For each function: <<requires:every job has days >= 1>> There are up to 3000 jobs.""",
     [ex([_job("dig", 3, []), _job("walls", 5, ["dig"]), _job("pipes", 2, ["dig"]),
          _job("roof", 2, ["walls", "pipes"])], expected={"finish": 10, "path": ["dig", "walls", "roof"]}),
      ex([_job("a", 1, ["b"]), _job("b", 1, ["a"])], expected=Err("cycle")),
      ex([_job("dig", 3, []), _job("walls", 5, ["dig"]), _job("pipes", 2, ["dig"]),
          _job("roof", 2, ["walls", "pipes"])], call="earliest_starts",
         expected={"dig": 0, "walls": 3, "pipes": 3, "roof": 8}),
      ex([]), ex([], call="earliest_starts"),
      ex([_job("x", 4, [])]),
      ex([_job("a", 1, []), _job("b", 2, ["a", "zz"]), _job("a", 1, [])]),
      ex([_job("a", 1, ["q"]), _job("b", 2, ["a", "zz"])]),
      ex([_job("a", 1, ["a"])]),
      ex([_job("a", 1, ["c"]), _job("b", 1, ["a"]), _job("c", 1, ["b"]), _job("d", 1, ["nope"])]),
      ex([_job("a", 0, [])], fails=True),
      ex([_job("a", 1, []), _job("b", -2, ["a"])], call="earliest_starts", fails=True),
      ex([_job("m", 2, []), _job("k", 2, []), _job("z", 1, ["m", "k"]), _job("y", 1, ["k", "m"]),
          _job("p", 3, [])]),
      ex([_job("c", 2, ["a", "a"]), _job("a", 2, []), _job("b", 4, ["a"]), _job("d", 1, ["b", "c"]),
          _job("e", 3, ["c"])]),
      ex([_job("c", 2, ["a", "a"]), _job("a", 2, []), _job("b", 4, ["a"]), _job("d", 1, ["b", "c"]),
          _job("e", 3, ["c"])], call="earliest_starts"),
      ex(_jobs(40, 60, 3)),
      ex(_jobs(50, 60, 7)),
      ex(_jobs(30, 40, 11), call="earliest_starts"),
      ex([_job(f"t{i}", 1 + i % 3, [f"t{i - 1}"] if i else []) for i in range(2500)]),
      ex(_jobs(40, 50, 5) + [_job("j00x00b", 1, ["j39x10"]), _job("j39x10b", 2, ["j39x10b"])])],
     tier=2, contracts=["requires"],
     types=["type Job {\n    name: Str\n    days: Int\n    after: List<Str>\n}",
            "type Plan {\n    finish: Int\n    path: List<Str>\n}"],
     also=[{"sig": "fn earliest_starts(jobs: List<Job>) -> Result<Map<Str, Int>, Str>", "contracts": ["requires"]}],
     tags=["graphs", "dag", "dp", "result", "contracts"]),

task("155-lfu-cache", "Least frequently used cache", "hard",
     "fn lfu_gets(capacity: Int, ops: List<Str>) -> List<Int>",
     """Write two functions that run a cache of at most capacity keys with least-frequently-used eviction.
ops is a list of operations, each "put K V" or "get K" with K and V decimal numbers >= 0 (the
operations are always well formed). Every key in the cache has a value, a use count and the position
of its last use.

"put K V" on a key in the cache sets its value and counts a use. On a new key, if the cache already
holds capacity keys, first evict the key with the smallest use count, and among those the one whose
last use is earliest; then add the key with its value and a use count of 1. "get K" on a key in the
cache returns its value and counts a use; on any other key it returns -1 and changes nothing. A use
counted at an operation makes that operation the key's last use.

lfu_gets(capacity, ops) returns the results of the get operations, in order.

lfu_order(capacity, ops) returns the keys in the cache after all the operations, in the order they
would be evicted (the next to be evicted first).

For each function: <<requires:capacity >= 1>> There are up to 30000 operations.""",
     [ex(2, ["put 1 1", "put 2 2", "get 1", "put 3 3", "get 2", "get 3", "put 4 4", "get 1", "get 3",
             "get 4"], expected=[1, -1, 3, -1, 3, 4]),
      ex(1, ["put 5 50", "get 5", "put 6 60", "get 5", "get 6"], expected=[50, -1, 60]),
      ex(3, ["put 1 1", "put 2 2", "put 3 3", "get 1", "get 1", "get 3"], call="lfu_order",
         expected=[2, 3, 1]),
      ex(2, []), ex(2, [], call="lfu_order"), ex(0, ["get 1"], fails=True),
      ex(0, [], call="lfu_order", fails=True),
      ex(2, ["get 7", "put 7 1", "get 7", "put 7 2", "get 7", "put 8 8", "put 9 9", "get 8", "get 9", "get 7"]),
      ex(2, ["put 1 10", "put 2 20", "put 1 11", "put 2 21", "put 3 30", "get 1", "get 2", "get 3"]),
      ex(2, ["put 1 10", "put 2 20", "put 1 11", "put 2 21", "put 3 30"], call="lfu_order"),
      ex(3, ["put 1 1", "put 2 2", "get 9", "get 2", "put 3 3", "get 1", "put 4 4", "get 3", "get 4"]),
      ex(3, ["put 1 1", "put 2 2", "get 9", "get 2", "put 3 3", "get 1", "put 4 4"], call="lfu_order"),
      ex(500, _lfu_ops(30000, 2000, 3)),
      ex(100, _lfu_ops(30000, 400, 9)),
      ex(800, _lfu_ops(30000, 3000, 5), call="lfu_order"),
      ex(1, _lfu_ops(5000, 3, 13))],
     tier=2, contracts=["requires"],
     also=[{"sig": "fn lfu_order(capacity: Int, ops: List<Str>) -> List<Int>", "contracts": ["requires"]}],
     tags=["cache", "heap", "simulation", "contracts"]),

task("156-inventory", "Inventory with reorders and spoilage", "hard",
     "fn run_stock(start: Int, reorder_at: Int, up_to: Int, lead: Int, shelf: Int, demand: List<Int>) -> Report",
     """<<types>>Simulate a shop's stock of one product over the days 0, 1, 2, ..., one day for each number in
demand. Stock is kept in batches, each with the day it arrived; the start stock is one batch that
arrived on day 0 (no batch if start is 0). Each day d does these steps in order:

First, every batch that arrived on day d - shelf or earlier spoils and is thrown away (so a batch can
be sold for shelf days). Second, the orders due on day d arrive together as one new batch. Third,
customers buy demand[d] items, taken from the oldest batches first; if the stock runs out, the rest of
the demand is lost. Fourth, if the stock plus the items ordered but not yet arrived is at most
reorder_at, an order is placed for up_to minus that amount, due on day d + lead.

run_stock(start, reorder_at, up_to, lead, shelf, demand) returns the total items sold, lost and
spoiled, the number of orders placed, and the stock at the end of the last day (orders still on the
way do not count; with no days it is start).

stock_by_day(start, reorder_at, up_to, lead, shelf, demand) returns the stock at the end of each day.

For each function: <<requires:start >= 0, 0 <= reorder_at < up_to, lead >= 1, shelf >= 1, and every
number in demand is >= 0>> There are up to 30000 days.""",
     [ex(5, 2, 6, 2, 10, [2, 2, 2, 2, 2],
         expected={"sold": 9, "lost": 1, "spoiled": 0, "orders": 2, "stock": 1}),
      ex(10, 0, 5, 1, 2, [3, 0, 4, 2], expected={"sold": 5, "lost": 4, "spoiled": 7, "orders": 1, "stock": 3}),
      ex(5, 2, 6, 2, 10, [2, 2, 2, 2, 2], call="stock_by_day", expected=[3, 1, 0, 3, 1]),
      ex(7, 1, 4, 1, 1, []), ex(7, 1, 4, 1, 1, [], call="stock_by_day"),
      ex(0, 0, 3, 1, 5, [0, 0, 0]), ex(0, 0, 3, 1, 5, [5, 1, 1, 4, 0, 0], call="stock_by_day"),
      ex(4, 4, 4, 1, 1, [1], fails=True), ex(4, 1, 4, 0, 1, [1], call="stock_by_day", fails=True),
      ex(4, 1, 4, 1, 1, [1, -1], fails=True),
      ex(20, 5, 20, 3, 4, [1, 1, 1, 1, 1, 1, 1, 1, 1, 1]),
      ex(20, 5, 20, 3, 4, [1, 1, 1, 1, 1, 1, 1, 1, 1, 1], call="stock_by_day"),
      ex(3, 4, 9, 2, 3, [2, 7, 1, 0, 5, 9, 2, 2, 0, 1, 6]),
      ex(100, 40, 120, 5, 7, _demand(30000, 3, 30)),
      ex(50, 60, 200, 9, 4, _demand(30000, 5, 40)),
      ex(0, 10, 50, 2, 3, _demand(3000, 9, 25), call="stock_by_day"),
      ex(1000, 999, 1000, 1, 2, _demand(20000, 13, 700))],
     tier=2, contracts=["requires"],
     types=["type Report {\n    sold: Int\n    lost: Int\n    spoiled: Int\n    orders: Int\n    stock: Int\n}"],
     also=[{"sig": "fn stock_by_day(start: Int, reorder_at: Int, up_to: Int, lead: Int, shelf: Int, demand: List<Int>) -> List<Int>",
            "contracts": ["requires"]}],
     tags=["simulation", "queues", "state-machine", "contracts"]),
]
