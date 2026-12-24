"""Python ports of tasks 041-048 (tier 2)."""

PURE = "The function must be pure: it must not do any I/O (no files, environment variables or printing) or change global state."
ERRS = "Errors are reported by raising ValueError with exactly the given message."

GRID = ("[e for i in range(225) for e in "
        "(([Edge(from_=i, to=i + 1, cost=(i * 7) % 5), Edge(from_=i + 1, to=i, cost=(i * 3) % 4 + 1)] if i % 15 + 1 < 15 else [])"
        " + ([Edge(from_=i, to=i + 15, cost=(i * 11) % 3), Edge(from_=i + 15, to=i, cost=(i * 5) % 6)] if i // 15 + 1 < 15 else []))]")

PORTS = {
"041": {"sigs": ["def eval_arith(src: str) -> int  # raises ValueError on error"],
 "description": """Evaluate an integer arithmetic expression given as text. Work in two stages: first parse the whole text (reporting the first syntax error), and only then evaluate it. """ + ERRS + """

Characters. The text may contain only digits, spaces and the characters + - * / % ( ). Positions count characters from 0. Before parsing, scan the whole text from the left: if it contains any other character, raise ValueError("unexpected character 'C' at P") for the first such character C at position P, even if a syntax error would come earlier.

Tokens. Spaces separate tokens and are otherwise ignored. A number is a maximal run of digits (so "1 2" is two numbers). The tests never use a number or an intermediate value that overflows a 64-bit integer. The other tokens are the single characters + - * / % ( ).

Grammar, with the usual precedence and left associativity:
  expr  = term (("+" | "-") term)*
  term  = unary (("*" | "/" | "%") unary)*
  unary = "-" unary | number | "(" expr ")"
So "-" before a number, a parenthesis or another "-" is negation and binds tighter than * / %: "2 * -3" is -6, "--4" is 4 and "-2 * 3" is (-2) * 3. There is no unary "+".

Syntax errors. Parse from left to right and raise the first error met:
- where a number, "-" or "(" is required and the text has ended: ValueError("unexpected end of input") (this includes an empty or all-space text, and a missing ")" at the very end, as in "(1 + 2");
- where a number, "-" or "(" is required and another token is found: ValueError("expected a number at P"), P being that token's position;
- where the ")" closing a "(" is required and another token is found: ValueError("expected ')' at P");
- when a complete expr has been parsed and tokens remain: ValueError("unexpected token at P") for the first remaining token (as in "3 + 4)" or "1 2").

Evaluation. + - * as usual; / and % round toward zero, like C's / and % and unlike Python's // and % (so -7 / 2 is -3 and 7 % -3 is 1). If the right operand of / or % is 0, raise ValueError("division by zero"). Syntax errors win over division by zero, because the whole text is parsed first.

""" + PURE},
"042": {"sigs": ["def pretty(j: Json) -> str"],
 "args": {7: ['Text("bell" + chr(7) + " cr" + chr(13) + " esc" + chr(27) + " us" + chr(31) + " del\\x7f é$")'],
          10: ["Arr([Num(i * i - 500) for i in range(0, 1000)])"],
          11: ["(lambda: (j := Text('end'), [j := (Arr([j]) if i % 2 == 0 else Obj([Member(key=f'k{i}', value=j)])) for i in range(60)], j)[-1])()"]},
 "description": """Declare these classes exactly (one dataclass per kind of JSON value):

@dataclass
class Member:
    key: str
    value: Json

@dataclass
class Null:
    pass

@dataclass
class Bool:
    value: bool

@dataclass
class Num:
    value: int

@dataclass
class Text:
    value: str

@dataclass
class Arr:
    items: list[Json]

@dataclass
class Obj:
    members: list[Member]

Json = Null | Bool | Num | Text | Arr | Obj

Return the JSON text of j, pretty-printed by these rules. The result has no trailing newline.

- Null is null, Bool is true or false, Num is the decimal number (with a leading - when negative, as str(int) gives).
- Text(s) is s in double quotes, escaped: a double quote becomes \\", a backslash becomes \\\\, a newline becomes \\n, a tab becomes \\t, and every other character whose code is below 32 becomes \\u00 followed by two lowercase hex digits (carriage return, code 13, is \\u000d). Every other character, including code 127 and non-ASCII letters, is copied unchanged.
- An empty Arr is [] and an empty Obj is {}, on one line.
- A non-empty Arr is "[", a newline, then each item on its own line, the lines separated by ",\\n", then a newline and "]". A non-empty Obj is the same with "{" and "}", and each member line is the key (quoted and escaped like a Text), ": " and the value.
- Indentation: the item and member lines of a value at nesting depth d (the top value has depth 0) are indented by 2 * (d + 1) spaces, and its closing bracket by 2 * d spaces. A nested Arr or Obj starts on the same line as its key or its indentation, so only its later lines are indented further.
- Members are printed in the order given, including empty keys and repeated keys (there is no sorting and no removal of duplicates).

For example pretty(Obj([Member(key="a", value=Arr([Num(1), Obj([])]))])) is "{\\n  \\"a\\": [\\n    1,\\n    {}\\n  ]\\n}", that is:
{
  "a": [
    1,
    {}
  ]
}

""" + PURE},
"043": {"sigs": ["def run(program: list[Instr]) -> list[int]  # raises ValueError on error"],
 "description": """Declare these classes exactly (one dataclass per instruction):

@dataclass
class Push:
    n: int

@dataclass
class Jump:
    target: int

(JumpIfZero and Call are declared exactly like Jump.)

@dataclass
class Pop:
    pass

(Add, Sub, Mul, Div, Mod, Dup, Swap, Over, Ret and Halt are declared exactly like Pop.)

Instr = Push | Pop | Add | Sub | Mul | Div | Mod | Dup | Swap | Over | Jump | JumpIfZero | Call | Ret | Halt

Run the program on a stack machine and return the final stack as a list, bottom first, or raise the first error. """ + ERRS + """

State: a value stack of ints (empty at the start), a separate call stack of return addresses (empty at the start), and a program counter pc (0 at the start; instruction i is program[i]). The machine repeats: if pc == len(program), it stops normally; otherwise it executes program[pc] and, unless the instruction says otherwise, continues at pc + 1.

Instructions ("top" is the last value pushed, "second" the one below it):
- Push(n): push n.
- Pop: remove the top.
- Add, Sub, Mul, Div, Mod: remove the top (b) and then the second (a), and push a + b, a - b, a * b, a / b or a % b. Div and Mod round toward zero, like C's / and % (unlike Python's // and %). If b is 0, Div and Mod raise ValueError("division by zero at I"). The tests never overflow a 64-bit integer.
- Dup: push a copy of the top. Over: push a copy of the second. Swap: exchange the top and the second.
- Jump(t): continue at t.
- JumpIfZero(t): remove the top; if it was 0, continue at t, otherwise at pc + 1.
- Call(t): push pc + 1 onto the call stack and continue at t.
- Ret: remove the top of the call stack and continue there. If the call stack is empty: ValueError("return without call at I").
- Halt: stop normally now.

In every message I is the index of the instruction being executed. Errors, checked in this order for each instruction:
1. Step limit: count every executed instruction, Halt included. If 100000 instructions have already been executed and the machine has not stopped, raise ValueError("step limit exceeded") instead of executing another one. (A program that executes exactly 100000 instructions and then runs off the end succeeds.)
2. Underflow: Pop, Dup and JumpIfZero need at least 1 value on the stack, and Add, Sub, Mul, Div, Mod, Swap and Over need at least 2. With fewer: ValueError("stack underflow at I"), before anything is removed.
3. Targets: the t of Jump, JumpIfZero and Call must be between 0 and len(program), both included (jumping to len(program) stops the machine normally). Otherwise ValueError("bad jump target T at I"). JumpIfZero checks its target every time it runs, after removing the top, even when the value is not 0 and no jump happens.
4. Division by zero, as above.

""" + PURE},
"044": {"sigs": ["def build_order(jobs: list[Job]) -> list[str]  # raises ValueError on error"],
 "args": {11: ['[Job(name="n0", deps=[]) if i == 0 else Job(name=f"n{i}", deps=[f"n{i // 2}", f"n{i // 3}"]) for i in [399 - k for k in range(400)]]'],
          13: ['[Job(name=f"c{i}", deps=[f"c{i + 1}"]) for i in range(300)] + [Job(name="c300", deps=["c0"]), Job(name="free", deps=[])]']},
 "description": """Declare this dataclass exactly:

@dataclass
class Job:
    name: str
    deps: list[str]

Each job has a name and the names of the jobs it depends on. Return an order in which to run all the jobs, where every job comes after all of its dependencies. When several jobs could run next (all their dependencies have already been placed), always take the one whose name is smallest by Python's `<` on str (so "job10" < "job9" < "jobb"). This gives exactly one answer: the smallest valid order, compared item by item. An empty list of jobs gives []. A job can list the same dependency more than once; that counts as one dependency.

Check for errors in this order, and raise the first one found (""" + ERRS + """):
1. Duplicate names: scan the jobs from first to last; the first job whose name already appeared earlier raises ValueError("duplicate job: NAME").
2. Unknown dependencies: scan the jobs from first to last, and each job's deps in the order listed; the first dependency that is not the name of any job raises ValueError("unknown dependency: DEP of NAME"), where NAME is the job that lists it.
3. Cycles: if the jobs cannot all be ordered (some depend, directly or indirectly, on themselves; a job that lists itself is such a case), place jobs by the rule above until no job can run next, then raise ValueError("cannot order: A, B, C"): the names of every job not yet placed, sorted by `<` and joined with ", ". This includes jobs that are not on a cycle themselves but depend on one.

""" + PURE + " The hidden tests include several hundred jobs."},
"045": {"sigs": ["def lru(capacity: int, ops: list[str]) -> list[int]  # raises ValueError on error"],
 "args": {11: ["50", '[f"get {(i * 7) % 113}" if i % 3 == 2 else f"put {(i * 31) % 97} {i}" for i in range(3000)]']},
 "description": """Simulate a least-recently-used (LRU) cache that holds at most capacity entries, each an int key with an int value, and run the operations in ops on it, starting from an empty cache. Return the results of the "get" operations, in order.

Each operation is a str. Split it into words with str.split() (so extra spaces anywhere are fine). The first word is the command; commands are case-sensitive:
- "put K V" stores value V under key K. If K is already in the cache, its value is replaced. Either way K becomes the most recently used key. Then, if the cache holds more than capacity entries, the least recently used entry is removed.
- "get K" gives V if K is in the cache, and K becomes the most recently used key; if K is not in the cache it gives -1 and changes nothing.
K and V are decimal integers: an optional leading + or - and then one or more ASCII digits ("007" is 7); anything else does not parse.

If an operation is malformed, stop and raise ValueError with N, its position in ops counting from 1, checking in this order:
1. no words at all: ValueError("op N: empty op")
2. a first word other than "put" or "get": ValueError("op N: unknown command: WORD")
3. a word count other than 3 for put or 2 for get: ValueError("op N: wrong number of arguments")
4. a K or V that does not parse (K is checked before V): ValueError("op N: bad number: WORD")
An error discards all results so far. Operations after an error are not looked at. """ + ERRS + """

The function must check the precondition capacity > 0 with an `assert` statement, so that a call with capacity 0 or less raises AssertionError as the caller's fault; a hidden test checks this. """ + PURE + " The hidden tests include thousands of operations."},
"046": {"sigs": ["def cheapest_path(n: int, edges: list[Edge], start: int, goal: int) -> Route | None"],
 "fields": {"from": "from_"},
 "args": {10: ["225", GRID, "0", "224"], 11: ["225", GRID, "224", "14"]},
 "description": """Declare these dataclasses exactly (the field `from` is spelled `from_`, since `from` is a Python keyword):

@dataclass
class Edge:
    from_: int
    to: int
    cost: int

@dataclass
class Route:
    cost: int
    path: list[int]

The graph has n nodes, numbered 0 to n - 1, and the given directed edges: an edge goes from `from_` to `to` and costs `cost`. There can be several edges between the same two nodes, edges from a node to itself, and edges that cost 0. Find the best route from start to goal and return Route(cost, path), where path lists the nodes visited, starting with start and ending with goal, and cost is the sum of the costs of its edges. The best route is:
1. the one with the smallest total cost;
2. among routes with that cost, the one with the fewest edges;
3. among those, the one whose path is smallest compared node by node (the first node where two paths differ decides, the smaller number wins).
If start == goal, the answer is Route(cost=0, path=[start]). If goal cannot be reached from start, return None.

Preconditions: the function must check with `assert` statements, raising AssertionError as the caller's fault, that all of these hold: n > 0; 0 <= start < n; 0 <= goal < n; and every edge has 0 <= from_ < n, 0 <= to < n and cost >= 0. Hidden tests call it with a negative cost and with out-of-range nodes and expect AssertionError.

""" + PURE + " The hidden tests include a grid graph of 225 nodes and 840 edges, where trying every path cannot finish."},
"047": {"sigs": ["def count_paths(n: int, step: Callable[[int], list[int]]) -> int  # raises ValueError on error"],
 "args": {1: ["5", "lambda k: [k - 1, k - 2] if k >= 2 else [k - 1]"], 2: ["3", "lambda k: [k]"],
          3: ["0", "lambda k: [5]"], 4: ["4", "lambda k: [] if k == 2 else [k - 1]"],
          5: ["2", "lambda k: [k - 1, k - 1]"], 6: ["2", "lambda k: [k - 1, k + 5]"],
          7: ["4", "lambda k: [3, 2, 9] if k == 4 else [k - 1]"], 8: ["1", "lambda k: [-1]"],
          9: ["1500", "lambda k: [k - 1, k - 2, k // 2] if k >= 2 else [k - 1]"],
          10: ["100", "lambda k: [k - 2, (k // 4) * 2] if k % 2 == 0 else [k]"],
          11: ["1200", "lambda k: [k - 1, k // 3, k - 3] if k % 3 == 0 else [k - 1]"],
          12: ["40", '(lambda k: (lambda d: [k - d, k - 1] if k >= d else [k - 1])(int(os.environ.get("DRICSBENCH_STRIDE", "1"))))']},
 "description": """Count the paths from n down to 0, where step gives the possible moves. Define ways(0) = 1, and for k > 0, ways(k) is the sum of ways(j) over the items j of the list step(k), counting an item that appears twice twice. Return ways(n) modulo 1000000007 (keep every partial sum below 1000000007). n is never negative.

Every j that step(k) returns must satisfy 0 <= j < k; otherwise raise ValueError("bad step from K to J"). """ + ERRS + """ Which error is reported is fixed by evaluating the definition directly, depth-first: to compute ways(k), call step(k) once, then go through its items in order; for each item j, first check 0 <= j < k (an error stops everything), then compute ways(j) completely before looking at the next item. step is never called with 0, and is called only for values that this process actually reaches from n (a value that is never reached may have a step that would be an error, and that must not matter).

The direct recursion takes exponential time on the hidden tests (n is up to 1,500 and each value has several moves; the chain of nested calls is then up to 1,500 deep, well within the test harness's recursion limit of 10,000), so remember each ways(k) once computed and never call step twice for the same k; reusing remembered values does not change the result or which error is reported.

step may have side effects: count_paths itself must do no I/O of its own, and does exactly what step does. A hidden test passes a step that reads an environment variable."""},
"048": {"sigs": ["def diff(a: list[str], b: list[str]) -> list[str]"],
 "args": {11: ['[f"l{(i * 7) % 10}" for i in range(70)]', '[f"l{(i * 3) % 10}" for i in range(70)]']},
 "description": """Compare two lists of lines and return an edit script that turns a into b. Each output line is one input line with a two-character prefix: "  " (two spaces) for a line kept from both, "- " for a line deleted from a, "+ " for a line inserted from b. The kept lines are a longest common subsequence of a and b, so the script has as few "- " and "+ " lines as possible.

Many scripts are that short, so build exactly this one. Let L(i, j) be the length of the longest common subsequence of a[i:] and b[j:] (L is 0 when either is empty). Start with i = 0 and j = 0 and repeat while i < len(a) and j < len(b):
- if a[i] == b[j], output "  " + a[i] and advance both i and j;
- otherwise, if L(i + 1, j) >= L(i, j + 1), output "- " + a[i] and advance i;
- otherwise output "+ " + b[j] and advance j.
Then output "- " + each remaining line of a, then "+ " + each remaining line of b, in order. Lines are compared exactly (case and spaces matter; empty lines are lines too).

""" + PURE + " The hidden tests include lists of dozens of lines that differ in many places, where a recursive LCS without a table takes exponential time; compute L for all i and j once, as a table."},
}
