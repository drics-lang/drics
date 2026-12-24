"""TypeScript ports of tasks 041-055 (tier 2): signatures, descriptions, hand-written examples.

Drafted by target/multi/make_drafts.py from the Python ports, then edited by hand. Examples whose Drics
source is not a plain literal (function literals, loop-built inputs) are written here as JavaScript,
with the same meaning as the Drics example; their expected values are still translated from Drics.
"""

PURE = ("The function must be pure: it must not do any I/O (no files, environment variables or printing) "
        "or change global state.")
ERRS = "Errors are reported by throwing an Error whose message is exactly the given text."
SHORT = ("Below, a value is written by its kind and fields in order: {short} is short for {long}, and so on "
         "for the other kinds.")

TRUNC = "/ rounds toward zero, like Math.trunc(a / b); % is JavaScript's %, which already takes the sign of the left operand"

GRID = ("(() => { const es = []; for (let i = 0; i < 225; i++) { const r = Math.trunc(i / 15), c = i % 15; "
        "if (c + 1 < 15) { es.push({ from: i, to: i + 1, cost: (i * 7) % 5 }); "
        "es.push({ from: i + 1, to: i, cost: (i * 3) % 4 + 1 }); } "
        "if (r + 1 < 15) { es.push({ from: i, to: i + 15, cost: (i * 11) % 3 }); "
        "es.push({ from: i + 15, to: i, cost: (i * 5) % 6 }); } } return es; })()")

HOME = '(n) => n === "HOME" ? "/h" : null'


def ev(t, n):
    return "{ time: " + t + ", name: " + n + " }"


PORTS = {
"041": {
 "sigs": ["export function eval_arith(src: string): number  // throws Error on failure"],
 "description": """Evaluate an integer arithmetic expression given as text. Work in two stages: first parse the whole text (reporting the first syntax error), and only then evaluate it. """ + ERRS + """

Characters. The text may contain only digits, spaces and the characters + - * / % ( ). Positions count characters from 0. Before parsing, scan the whole text from the left: if it contains any other character, throw Error("unexpected character 'C' at P") for the first such character C at position P, even if a syntax error would come earlier.

Tokens. Spaces separate tokens and are otherwise ignored. A number is a maximal run of digits (so "1 2" is two numbers). The tests never use a number or an intermediate value beyond Number.MAX_SAFE_INTEGER. The other tokens are the single characters + - * / % ( ).

Grammar, with the usual precedence and left associativity:
  expr  = term (("+" | "-") term)*
  term  = unary (("*" | "/" | "%") unary)*
  unary = "-" unary | number | "(" expr ")"
So "-" before a number, a parenthesis or another "-" is negation and binds tighter than * / %: "2 * -3" is -6, "--4" is 4 and "-2 * 3" is (-2) * 3. There is no unary "+".

Syntax errors. Parse from left to right and throw the first error met:
- where a number, "-" or "(" is required and the text has ended: Error("unexpected end of input") (this includes an empty or all-space text, and a missing ")" at the very end, as in "(1 + 2");
- where a number, "-" or "(" is required and another token is found: Error("expected a number at P"), P being that token's position;
- where the ")" closing a "(" is required and another token is found: Error("expected ')' at P");
- when a complete expr has been parsed and tokens remain: Error("unexpected token at P") for the first remaining token (as in "3 + 4)" or "1 2").

Evaluation. + - * as usual; """ + TRUNC + """ (so -7 / 2 is -3 and 7 % -3 is 1). If the right operand of / or % is 0, throw Error("division by zero"). Syntax errors win over division by zero, because the whole text is parsed first.

""" + PURE},

"042": {
 "variant_fields": {"Bool": ["value"], "Num": ["value"], "Text": ["value"], "Arr": ["items"], "Obj": ["members"]},
 "sigs": ["export function pretty(j: Json): string"],
 "args": {7: ['{ kind: "Text", value: "bell" + String.fromCharCode(7) + " cr" + String.fromCharCode(13) + " esc" + String.fromCharCode(27) + " us" + String.fromCharCode(31) + " del\\u007f é$" }'],
          10: ['{ kind: "Arr", items: Array.from({ length: 1000 }, (_, i) => ({ kind: "Num", value: i * i - 500 })) }'],
          11: ['(() => { let j = { kind: "Text", value: "end" }; for (let i = 0; i < 60; i++) { j = i % 2 === 0 ? { kind: "Arr", items: [j] } : { kind: "Obj", members: [{ key: `k${i}`, value: j }] }; } return j; })()']},
 "description": """Declare these types exactly:

export interface Member {
  key: string;
  value: Json;
}

export type Json =
  | { kind: "Null" }
  | { kind: "Bool"; value: boolean }
  | { kind: "Num"; value: number }
  | { kind: "Text"; value: string }
  | { kind: "Arr"; items: Json[] }
  | { kind: "Obj"; members: Member[] };

Return the JSON text of j, pretty-printed by these rules. The result has no trailing newline. """ + SHORT.format(short="Text(s)", long='{ kind: "Text", value: s }') + """

- Null is null, Bool is true or false, Num is the decimal integer (with a leading - when negative, as String(n) gives).
- Text(s) is s in double quotes, escaped: a double quote becomes \\", a backslash becomes \\\\, a newline becomes \\n, a tab becomes \\t, and every other character whose code is below 32 becomes \\u00 followed by two lowercase hex digits (carriage return, code 13, is \\u000d). Every other character, including code 127 and non-ASCII letters, is copied unchanged.
- An empty Arr is [] and an empty Obj is {}, on one line.
- A non-empty Arr is "[", a newline, then each item on its own line, the lines separated by ",\\n", then a newline and "]". A non-empty Obj is the same with "{" and "}", and each member line is the key (quoted and escaped like a Text), ": " and the value.
- Indentation: the item and member lines of a value at nesting depth d (the top value has depth 0) are indented by 2 * (d + 1) spaces, and its closing bracket by 2 * d spaces. A nested Arr or Obj starts on the same line as its key or its indentation, so only its later lines are indented further.
- Members are printed in the order given, including empty keys and repeated keys (there is no sorting and no removal of duplicates).

For example pretty(Obj([{ key: "a", value: Arr([Num(1), Obj([])]) }])) is "{\\n  \\"a\\": [\\n    1,\\n    {}\\n  ]\\n}", that is:
{
  "a": [
    1,
    {}
  ]
}

""" + PURE},

"043": {
 "variant_fields": {"Push": ["n"], "Jump": ["target"], "JumpIfZero": ["target"], "Call": ["target"]},
 "sigs": ["export function run(program: Instr[]): number[]  // throws Error on failure"],
 "description": """Declare this type exactly:

export type Instr =
  | { kind: "Push"; n: number }
  | { kind: "Pop" }
  | { kind: "Add" }
  | { kind: "Sub" }
  | { kind: "Mul" }
  | { kind: "Div" }
  | { kind: "Mod" }
  | { kind: "Dup" }
  | { kind: "Swap" }
  | { kind: "Over" }
  | { kind: "Jump"; target: number }
  | { kind: "JumpIfZero"; target: number }
  | { kind: "Call"; target: number }
  | { kind: "Ret" }
  | { kind: "Halt" };

Run the program on a stack machine and return the final stack as an array, bottom first, or throw the first error. """ + ERRS + " " + SHORT.format(short="Push(n)", long='{ kind: "Push", n }') + """

State: a value stack of integers (empty at the start), a separate call stack of return addresses (empty at the start), and a program counter pc (0 at the start; instruction i is program[i]). The machine repeats: if pc == program.length, it stops normally; otherwise it executes program[pc] and, unless the instruction says otherwise, continues at pc + 1.

Instructions ("top" is the last value pushed, "second" the one below it):
- Push(n): push n.
- Pop: remove the top.
- Add, Sub, Mul, Div, Mod: remove the top (b) and then the second (a), and push a + b, a - b, a * b, a / b or a % b. Div and Mod work on integers: """ + TRUNC + """. If b is 0, Div and Mod throw Error("division by zero at I"). The tests never go beyond Number.MAX_SAFE_INTEGER.
- Dup: push a copy of the top. Over: push a copy of the second. Swap: exchange the top and the second.
- Jump(t): continue at t.
- JumpIfZero(t): remove the top; if it was 0, continue at t, otherwise at pc + 1.
- Call(t): push pc + 1 onto the call stack and continue at t.
- Ret: remove the top of the call stack and continue there. If the call stack is empty: Error("return without call at I").
- Halt: stop normally now.

In every message I is the index of the instruction being executed. Errors, checked in this order for each instruction:
1. Step limit: count every executed instruction, Halt included. If 100000 instructions have already been executed and the machine has not stopped, throw Error("step limit exceeded") instead of executing another one. (A program that executes exactly 100000 instructions and then runs off the end succeeds.)
2. Underflow: Pop, Dup and JumpIfZero need at least 1 value on the stack, and Add, Sub, Mul, Div, Mod, Swap and Over need at least 2. With fewer: Error("stack underflow at I"), before anything is removed.
3. Targets: the t of Jump, JumpIfZero and Call must be between 0 and program.length, both included (jumping to program.length stops the machine normally). Otherwise Error("bad jump target T at I"). JumpIfZero checks its target every time it runs, after removing the top, even when the value is not 0 and no jump happens.
4. Division by zero, as above.

""" + PURE},

"044": {
 "sigs": ["export function build_order(jobs: Job[]): string[]  // throws Error on failure"],
 "args": {11: ['Array.from({ length: 400 }, (_, k) => 399 - k).map((i) => i === 0 ? { name: "n0", deps: [] } : { name: `n${i}`, deps: [`n${Math.trunc(i / 2)}`, `n${Math.trunc(i / 3)}`] })'],
          13: ['[...Array.from({ length: 300 }, (_, i) => ({ name: `c${i}`, deps: [`c${i + 1}`] })), { name: "c300", deps: ["c0"] }, { name: "free", deps: [] }]']},
 "description": """Declare this type exactly:

export interface Job {
  name: string;
  deps: string[];
}

Each job has a name and the names of the jobs it depends on. Return an order in which to run all the jobs, where every job comes after all of its dependencies. When several jobs could run next (all their dependencies have already been placed), always take the one whose name is smallest by JavaScript's `<` on strings (so "job10" < "job9" < "jobb"). This gives exactly one answer: the smallest valid order, compared item by item. An empty array of jobs gives []. A job can list the same dependency more than once; that counts as one dependency.

Check for errors in this order, and throw the first one found (""" + ERRS + """):
1. Duplicate names: scan the jobs from first to last; the first job whose name already appeared earlier throws Error("duplicate job: NAME").
2. Unknown dependencies: scan the jobs from first to last, and each job's deps in the order listed; the first dependency that is not the name of any job throws Error("unknown dependency: DEP of NAME"), where NAME is the job that lists it.
3. Cycles: if the jobs cannot all be ordered (some depend, directly or indirectly, on themselves; a job that lists itself is such a case), place jobs by the rule above until no job can run next, then throw Error("cannot order: A, B, C"): the names of every job not yet placed, sorted by `<` and joined with ", ". This includes jobs that are not on a cycle themselves but depend on one.

""" + PURE + " The hidden tests include several hundred jobs."},

"045": {
 "sigs": ["export function lru(capacity: number, ops: string[]): number[]  // throws Error on failure"],
 "args": {11: ["50", 'Array.from({ length: 3000 }, (_, i) => i % 3 === 2 ? `get ${(i * 7) % 113}` : `put ${(i * 31) % 97} ${i}`)']},
 "description": """Simulate a least-recently-used (LRU) cache that holds at most capacity entries, each an integer key with an integer value, and run the operations in ops on it, starting from an empty cache. Return the results of the "get" operations, in order.

Each operation is a string. Split it into words at runs of whitespace, ignoring leading and trailing whitespace (so extra spaces anywhere are fine). The first word is the command; commands are case-sensitive:
- "put K V" stores value V under key K. If K is already in the cache, its value is replaced. Either way K becomes the most recently used key. Then, if the cache holds more than capacity entries, the least recently used entry is removed.
- "get K" gives V if K is in the cache, and K becomes the most recently used key; if K is not in the cache it gives -1 and changes nothing.
K and V are decimal integers: an optional leading + or - and then one or more ASCII digits ("007" is 7); anything else does not parse.

If an operation is malformed, stop and throw an Error with N, its position in ops counting from 1, checking in this order:
1. no words at all: Error("op N: empty op")
2. a first word other than "put" or "get": Error("op N: unknown command: WORD")
3. a word count other than 3 for put or 2 for get: Error("op N: wrong number of arguments")
4. a K or V that does not parse (K is checked before V): Error("op N: bad number: WORD")
An error discards all results so far. Operations after an error are not looked at. """ + ERRS + """

The function must check the precondition capacity > 0 with `assert` from "node:assert", so that a call with capacity 0 or less throws an AssertionError as the caller's fault; a hidden test checks this. """ + PURE + " The hidden tests include thousands of operations."},

"046": {
 "sigs": ["export function cheapest_path(n: number, edges: Edge[], start: number, goal: number): Route | null"],
 "args": {10: ["225", GRID, "0", "224"], 11: ["225", GRID, "224", "14"]},
 "description": """Declare these types exactly:

export interface Edge {
  from: number;
  to: number;
  cost: number;
}

export interface Route {
  cost: number;
  path: number[];
}

The graph has n nodes, numbered 0 to n - 1, and the given directed edges: an edge goes from `from` to `to` and costs `cost`. There can be several edges between the same two nodes, edges from a node to itself, and edges that cost 0. Find the best route from start to goal and return { cost, path }, where path lists the nodes visited, starting with start and ending with goal, and cost is the sum of the costs of its edges. The best route is:
1. the one with the smallest total cost;
2. among routes with that cost, the one with the fewest edges;
3. among those, the one whose path is smallest compared node by node (the first node where two paths differ decides, the smaller number wins).
If start == goal, the answer is { cost: 0, path: [start] }. If goal cannot be reached from start, return null.

Preconditions: the function must check with `assert` from "node:assert", throwing an AssertionError as the caller's fault, that all of these hold: n > 0; 0 <= start < n; 0 <= goal < n; and every edge has 0 <= from < n, 0 <= to < n and cost >= 0. Hidden tests call it with a negative cost and with out-of-range nodes and expect an AssertionError.

""" + PURE + " The hidden tests include a grid graph of 225 nodes and 840 edges, where trying every path cannot finish."},

"047": {
 "sigs": ["export function count_paths(n: number, step: (k: number) => number[]): number  // throws Error on failure"],
 "args": {1: ["5", "(k) => k >= 2 ? [k - 1, k - 2] : [k - 1]"], 2: ["3", "(k) => [k]"],
          3: ["0", "(k) => [5]"], 4: ["4", "(k) => k === 2 ? [] : [k - 1]"],
          5: ["2", "(k) => [k - 1, k - 1]"], 6: ["2", "(k) => [k - 1, k + 5]"],
          7: ["4", "(k) => k === 4 ? [3, 2, 9] : [k - 1]"], 8: ["1", "(k) => [-1]"],
          9: ["1500", "(k) => k >= 2 ? [k - 1, k - 2, Math.trunc(k / 2)] : [k - 1]"],
          10: ["100", "(k) => k % 2 === 0 ? [k - 2, Math.trunc(k / 4) * 2] : [k]"],
          11: ["1200", "(k) => k % 3 === 0 ? [k - 1, Math.trunc(k / 3), k - 3] : [k - 1]"],
          12: ["40", '(k) => { const v = Number.parseInt(process.env.DRICSBENCH_STRIDE ?? "1", 10); const d = Number.isNaN(v) ? 1 : v; return k >= d ? [k - d, k - 1] : [k - 1]; }']},
 "description": """Count the paths from n down to 0, where step gives the possible moves. Define ways(0) = 1, and for k > 0, ways(k) is the sum of ways(j) over the items j of the array step(k), counting an item that appears twice twice. Return ways(n) modulo 1000000007 (keep every partial sum below 1000000007). n is never negative.

Every j that step(k) returns must satisfy 0 <= j < k; otherwise throw Error("bad step from K to J"). """ + ERRS + """ Which error is reported is fixed by evaluating the definition directly, depth-first: to compute ways(k), call step(k) once, then go through its items in order; for each item j, first check 0 <= j < k (an error stops everything), then compute ways(j) completely before looking at the next item. step is never called with 0, and is called only for values that this process actually reaches from n (a value that is never reached may have a step that would be an error, and that must not matter).

The direct recursion takes exponential time on the hidden tests (n is up to 1,500 and each value has several moves; the chain of nested calls is then up to 1,500 deep, which the test harness's 512 MB stack allows), so remember each ways(k) once computed and never call step twice for the same k; reusing remembered values does not change the result or which error is reported.

step may have side effects: count_paths itself must do no I/O of its own, and does exactly what step does. A hidden test passes a step that reads an environment variable."""},

"048": {
 "sigs": ["export function diff(a: string[], b: string[]): string[]"],
 "args": {11: ['Array.from({ length: 70 }, (_, i) => `l${(i * 7) % 10}`)', 'Array.from({ length: 70 }, (_, i) => `l${(i * 3) % 10}`)']},
 "description": """Compare two arrays of lines and return an edit script that turns a into b. Each output line is one input line with a two-character prefix: "  " (two spaces) for a line kept from both, "- " for a line deleted from a, "+ " for a line inserted from b. The kept lines are a longest common subsequence of a and b, so the script has as few "- " and "+ " lines as possible.

Many scripts are that short, so build exactly this one. Let L(i, j) be the length of the longest common subsequence of a.slice(i) and b.slice(j) (L is 0 when either is empty). Start with i = 0 and j = 0 and repeat while i < a.length and j < b.length:
- if a[i] === b[j], output "  " + a[i] and advance both i and j;
- otherwise, if L(i + 1, j) >= L(i, j + 1), output "- " + a[i] and advance i;
- otherwise output "+ " + b[j] and advance j.
Then output "- " + each remaining line of a, then "+ " + each remaining line of b, in order. Lines are compared exactly (case and spaces matter; empty lines are lines too).

""" + PURE + " The hidden tests include arrays of dozens of lines that differ in many places, where a recursive LCS without a table takes exponential time; compute L for all i and j once, as a table."},

"049": {
 "sigs": ["export function expand(path: string): string  // throws Error on failure",
          "export function include_target(line: string): string | null"],
 "description": """`include_target(line)` decides whether one line is an include directive. It is one when the line starts with exactly `#include ` (the 8 characters `#include` and then one space, at the very start of the line) and what follows, with spaces and tabs trimmed from both ends, is non-empty and contains no whitespace: then return that trimmed text, the target name. Otherwise return null. So "#include   b.txt " gives "b.txt", and "  #include b.txt", "#includeb.txt", "#include", "#include " and "#include a b" give null. include_target must be pure (no I/O); it is tested on its own.

`expand(path)` reads the file at `path` (as UTF-8 text) and returns its text with every include directive replaced, recursively, by the expanded text of the file it names. Split a file into lines at "\\n"; a final "\\n" does not start another line (so "a\\nb\\n" and "a\\nb" are both the lines "a" and "b", and an empty file has no lines). The target of a directive in the file at path P is found in P's folder: the target path is P up to and including its last `/`, followed by the target name (if P has no `/`, the target path is just the name). The result is every output line followed by "\\n" (so an empty result is "", and the result ends with "\\n" otherwise). A file may be included any number of times, as long as it is not inside its own expansion. expand reads files and does no other I/O, and should use include_target for directives. Keep the other helpers pure.

Below, the NAME of a path is the part after its last `/`. Process lines from first to last, expanding each include as it is met, and throw the first error (""" + ERRS + """):
- the file passed to expand cannot be read: Error("cannot read NAME");
- a directive's target path is the path of a file currently being expanded (the root file, or one of the files on the chain of includes that led to this line, or this file itself): Error("include cycle: A -> B -> ... -> T"), the NAMEs of that chain of files from the root file down to the current file, followed by the NAME of the target. For example a.txt includes b.txt, which includes c.txt, which includes b.txt: "include cycle: a.txt -> b.txt -> c.txt -> b.txt";
- a directive's target cannot be read: Error("FILE line N: cannot include TARGET"), where FILE is the NAME of the file containing the directive, N its line number counting from 1, and TARGET the target name as written in the directive;
- an error inside an included file is passed on unchanged.

The hidden tests include a file with 400 includes and a chain of 60 nested includes."""},

"050": {
 "sigs": ["export function load_settings(path: string): Map<string, string>  // throws Error on failure",
          "export function expand_vars(text: string, lookup: (name: string) => string | null): string  // throws Error on failure"],
 "args": {2: ['"cost: $$5, home: ${HOME}, $x"', HOME], 4: ['"x ${ y"', HOME], 5: ['"${}"', HOME],
          6: ['"a${HOME}b${v}"', '(n) => n === "v" ? "$${w}" : n + "!"'],
          7: ['"$$${DRICSBENCH_USER}$$$"', "(n) => process.env[n] ?? null"]},
 "description": """Write two functions. """ + ERRS + """

`expand_vars(text, lookup)` replaces references in `text`, scanning it from left to right:
- `$$` becomes one `$`;
- `${NAME}` becomes lookup(NAME), where NAME is everything between `${` and the next `}`. If there is no `}` after the `${`, throw Error("unclosed ${ at P"), where P is the index of the `$`, counting characters from 0. NAME must be one or more of the characters A-Z, a-z, 0-9 and `_`, not starting with a digit, else Error("bad variable name: \\"NAME\\"") (NAME in double quotes, as written, possibly empty). If lookup returns null, Error("undefined variable: NAME");
- every other character, including a `$` not followed by `$` or `{`, is kept as it is.
Text produced by a replacement is not scanned again. Throw the first error met. `lookup` may have side effects: expand_vars itself must do no I/O of its own, and does exactly what lookup does. It is tested on its own.

`load_settings(path)` reads a settings file (as UTF-8 text) and returns its settings as a Map from key to value. It reads the file and environment variables, and does no other I/O. If the file cannot be read, throw Error("cannot read PATH") with the path as given. Split the text into lines at "\\n" (a final "\\n" does not start another line) and number lines from 1. Trim each line (String.prototype.trim()); skip it if it is then empty or starts with `#`. Otherwise it must contain `=`; split it at the first `=`: the key is the trimmed text before it, which must follow the NAME rule above, and the value is the trimmed text after it (it may be empty, and may contain more `=`). Expand the value with expand_vars, where a NAME is looked up first among the settings defined on earlier lines (with their latest, already expanded value), and if it is not one of them, as an environment variable (process.env; an unset variable is not found). Then set the key to the expanded value; a later line with the same key replaces it. Errors, for the first bad line: Error("line N: missing ="), Error("line N: bad key: \\"KEY\\"") (the trimmed key in double quotes), or Error("line N: " followed by the message of the error from expand_vars).

Keep every helper other than these two pure, or doing no I/O beyond calling the lookup it is given. The hidden tests include a 600-line file."""},

"051": {
 "sigs": ["export function allocate(total: number, weights: number[]): number[]"],
 "args": {12: ["1000003", "Array.from({ length: 3000 }, (_, i) => (i * 37) % 101)"]},
 "description": """Split the whole number `total` into parts proportional to `weights`, so that the parts are whole numbers that add up to exactly `total` (the largest remainder method). Let W be the sum of the weights. Each part i first gets floor(total * weights[i] / W), and its remainder is (total * weights[i]) mod W. The amount still left over, total minus the sum of those parts, is then handed out one unit at a time to the parts with the largest remainders, at most one unit per part; when two remainders are equal, the part with the smaller index gets its unit first. Return the parts in the order of `weights`.

The function must check its preconditions with `assert` from "node:assert", rejecting every invalid input with an AssertionError: `total` must be >= 0, every weight must be >= 0, and W must be > 0 (so an empty array, or an array of zeros, is rejected). The hidden tests call it with invalid inputs and expect an AssertionError. It must also check its postcondition with an `assert` before returning; a good one says the result has one part per weight and the parts add up to `total`.

Inputs: total, the weights and W are integers, with total <= 10^15 and W <= 10^6, but total * weights[i] can be far larger than Number.MAX_SAFE_INTEGER (about 9.0 * 10^15), beyond which a number loses precision silently. Compute the parts without ever making a number larger than 10^15 + 10^12 (or use BigInt). Hint: total = q * W + r with 0 <= r < W. The hidden tests include 3,000 weights. """ + PURE},

"052": {
 "sigs": ["export function simulate(start: Event[], handler: Handler, limit: number): string[]  // throws Error on failure"],
 "args": {1: ['[' + ev("3", '"ping"') + ', ' + ev("1", '"boot"') + ', ' + ev("8", '"ping"') + ']',
              '(e) => e.name === "ping" ? [' + ev("e.time + 5", '"pong"') + '] : []', "10"],
          2: ['[' + ev("0", '"a"') + ', ' + ev("0", '"b"') + ']',
              '(e) => e.name === "a" ? [' + ev("e.time", '"c"') + ', ' + ev("e.time", '"d"') + '] : []', "10"],
          3: ['[' + ev("2", '"ok"') + ', ' + ev("4", '"late"') + ']',
              '(e) => e.name === "late" ? [' + ev("e.time - 1", '"oops"') + '] : []', "10"],
          4: ["[]", "(e) => []", "1"],
          5: ['[' + ev("1", '"x"') + ', ' + ev("2", '"y"') + ']', "(e) => []", "2"],
          6: ['[' + ev("1", '"x"') + ', ' + ev("2", '"y"') + ', ' + ev("3", '"z"') + ']', "(e) => []", "2"],
          7: ['[' + ev("0", '"tick"') + ']', "(e) => [" + ev("e.time + 1", "e.name") + "]", "50"],
          8: ['[' + ev("1", '"x"') + ']', "(e) => []", "0"],
          9: ['[' + ev("0", '"tick"') + ']',
              '(e) => e.name === "tick" && e.time < 1999 ? (e.time % 100 === 0 ? [' + ev("e.time + 1", '"tick"') + ', '
              + ev("e.time + 1", '"tock"') + '] : [' + ev("e.time + 1", '"tick"') + ']) : []', "5000"],
          10: ['Array.from({ length: 300 }, (_, i) => (' + ev("Math.trunc((299 - i) / 2) - 50", '"e" + i') + '))',
               '(e) => e.time % 7 === 0 && !e.name.startsWith("f") ? [' + ev("e.time + 3", '"f" + e.name') + '] : []', "1000"],
          11: ['[' + ev("0", '"w"') + ']',
               '(e) => { const v = Number.parseInt(process.env.DRICSBENCH_GAP ?? "1", 10); const gap = Number.isNaN(v) ? 1 : v; return e.time < 20 ? ['
               + ev("e.time + gap", "e.name") + '] : []; }', "100"],
          12: ['[' + ev("10", '"s"') + ']',
               '(e) => e.name === "s" ? [' + ev("e.time + 1", '"ok1"') + ', ' + ev("e.time - 2", '"bad1"') + ', '
               + ev("e.time - 1", '"bad2"') + '] : []', "10"]},
 "description": """Declare these types exactly:

export interface Event {
  time: number;
  name: string;
}

export type Handler = (e: Event) => Event[];

Run a discrete event simulation and return its log. The pending events start as `start`. Repeatedly take the pending event with the smallest `time`; when several have the same time, take the one that was scheduled first. The events of `start` are scheduled first, in array order, and every event returned by `handler` is scheduled when it is returned, in the order of the returned array, after everything scheduled before it. For each event taken, add the line "TIME NAME" to the log (for example "5 pong"), then call handler(event) exactly once; it returns the follow-up events to schedule. Times are integers and can be negative. Stop when no events are pending and return the log.

Errors (""" + ERRS + """): a follow-up event whose time is smaller than the time of the event that produced it throws Error("NAME at TIME schedules NAME2 at TIME2 in the past") for the first such event in the returned array (for example "late at 4 schedules oops at 3 in the past"). At most `limit` events are taken: if `limit` events have been taken and handled and events are still pending, throw Error("stopped after LIMIT events"). If none are pending at that point, the log is returned. An error discards the log.

`handler` may have side effects: simulate itself must do no I/O of its own, and does exactly what the handler does; a hidden test passes a handler that reads an environment variable. The function must check the precondition limit > 0 with `assert` from "node:assert": a hidden test calls it with limit 0 and expects an AssertionError. The hidden tests include a simulation of about 2,000 events and one that starts with 300 events in reverse time order."""},

"053": {
 "sigs": ["export function matches(pattern: string, text: string): boolean  // throws Error on failure"],
 "forbidden": {"names": ["RegExp"]},
 "description": """Decide whether the whole of text matches pattern, a small regular-expression language. Return true or false, or throw an Error for the first error in the pattern. Implement the language described here yourself: the solution must not use JavaScript's regular expressions (`RegExp`).

Pattern syntax. A pattern is a sequence of atoms, each optionally followed by one quantifier:
- `.` matches any one character.
- `\\` followed by any character matches exactly that character (so `\\.`, `\\*`, `\\[`, `\\\\` match a literal . * [ \\).
- `[...]` is a class, matching one character that is in it, or with `[^...]` one character that is not in it. Inside the brackets each member is one character, or `\\` and any character (an escaped character; use `\\]` for a `]` and `\\\\` for a backslash). Two members joined by `-`, as in `a-z` or `\\[-\\]`, form a range: every character whose code is from the first's code to the second's, both included. A `-` is an ordinary member when it comes first or when it is followed by the closing `]` (`[-a]` and `[a-]` both contain `-` and `a`). The `^` is special only directly after `[`. The class ends at the first `]` that is not escaped.
- Every other character, including `]`, `(`, `)`, `|`, `{`, `^` and `$` outside a class, is a literal that matches itself. There are no groups, alternatives or anchors.
- A quantifier applies to the atom just before it: `*` means zero or more, `+` one or more, `?` zero or one.
The examples are written as JavaScript string literals, so the source "colou?r\\\\." is the pattern colou?r\\. (one backslash). The match must cover the whole text (text "ab" does not match pattern "a"). Characters are compared exactly, case included. The empty pattern matches only the empty text.

Errors. Read the pattern from left to right and throw the first error met, where P is a 0-based character position in the pattern (""" + ERRS + """):
- a quantifier at the start of the pattern or directly after another quantifier: Error("bad pattern: nothing to repeat at P"), P being the quantifier's position ("a**" gives position 2);
- a `\\` that is the last character of the pattern, inside a class or not: Error("bad pattern: trailing \\\\ at P"), P being that backslash's position (the message contains one backslash);
- a range whose second character has a smaller code than its first: Error("bad pattern: bad range at P"), P being the position where the range starts;
- a class with no closing `]`: Error("bad pattern: unclosed [ at P"), P being the position of its `[`;
- a class with no members, `[]` or `[^]`: Error("bad pattern: empty class at P"), P being the position of its `[`.

The hidden tests include patterns with many quantifiers, such as 15 copies of `a*` followed by `c` against 40 a's, so trying every way to split the text is far too slow: remember which (atom, text position) pairs you have already decided, or compute a table. """ + PURE},

"054": {
 "variant_fields": {"TFun": ["arg", "result"], "Lit": ["n"], "BoolLit": ["b"], "Var": ["name"], "Add": ["left", "right"],
                    "Eq": ["left", "right"], "If": ["cond", "then", "orelse"], "Lam": ["param", "ty", "body"],
                    "App": ["fn", "arg"], "Let": ["name", "value", "body"]},
 "sigs": ["export function type_of(t: Term): string  // throws Error on failure"],
 "args": {11: ['(() => { let t = { kind: "Var", name: "x299" }; for (let k = 0; k < 300; k++) { const i = 299 - k; t = { kind: "Let", name: `x${i}`, value: i === 0 ? { kind: "Lit", n: 0 } : { kind: "Add", left: { kind: "Var", name: `x${i - 1}` }, right: { kind: "Lit", n: 1 } }, body: t }; } return t; })()'],
          12: ['(() => { let t = { kind: "Var", name: "x0" }; for (let k = 0; k < 200; k++) { t = { kind: "Lam", param: `x${199 - k}`, ty: { kind: "TInt" }, body: t }; } return t; })()']},
 "description": """Declare these types exactly:

export type Ty =
  | { kind: "TInt" }
  | { kind: "TBool" }
  | { kind: "TFun"; arg: Ty; result: Ty };

export type Term =
  | { kind: "Lit"; n: number }
  | { kind: "BoolLit"; b: boolean }
  | { kind: "Var"; name: string }
  | { kind: "Add"; left: Term; right: Term }
  | { kind: "Eq"; left: Term; right: Term }
  | { kind: "If"; cond: Term; then: Term; orelse: Term }
  | { kind: "Lam"; param: string; ty: Ty; body: Term }
  | { kind: "App"; fn: Term; arg: Term }
  | { kind: "Let"; name: string; value: Term; body: Term };

Type-check the term t of a small typed lambda calculus and return its type, printed, or throw the first type error (""" + ERRS + """). """ + SHORT.format(short="TFun(a, b)", long='{ kind: "TFun", arg: a, result: b }') + """

Printing types: TInt is "Int", TBool is "Bool", and TFun(a, b), the type of functions from a to b, is "A -> B". The arrow groups to the right, so TFun(TInt, TFun(TInt, TBool)) is "Int -> Int -> Bool"; a function type on the left of an arrow is put in parentheses, so TFun(TFun(TInt, TInt), TInt) is "(Int -> Int) -> Int". There are no other spaces or parentheses. Every type inside an error message is printed this way.

Rules. A variable is bound by Lam and Let; Var(x) has the type of the innermost enclosing binding of x, and an inner binding of the same name hides an outer one inside its body only. For every term other than Lit, BoolLit and Var, first check all of its sub-terms from left to right (for If: the condition, then the first branch, then the second), throwing the first error found inside them, and only then apply the term's own rule:
- Lit(n) is Int and BoolLit(b) is Bool.
- Var(x): if no enclosing binding names x, Error("unbound variable: x").
- Add(a, b) is Int. If a is not Int: Error("Add expects Int, got T") with a's type T; otherwise if b is not Int, the same message with b's type.
- Eq(a, b) is Bool. If a and b have different types: Error("Eq operands differ: TA vs TB"). Otherwise, if they are function types: Error("Eq cannot compare functions: T").
- If(c, x, y) has the type of x. If c is not Bool: Error("If condition must be Bool, got T"). Otherwise, if x and y have different types: Error("If branches differ: TX vs TY").
- Lam(x, ty, body) is TFun(ty, the type of body), where body is checked with x bound to ty.
- App(f, a): if f's type is not a function type: Error("cannot apply a value of type T"). If it is TFun(p, r) and a's type is not p: Error("argument mismatch: expected P, got A"). Otherwise it is r.
- Let(x, v, body) is the type of body, checked with x bound to v's type. v is checked outside the binding (so x in v means an outer x, if there is one).
Two types are the same only if they are structurally equal.

""" + PURE},

"055": {
 "sigs": ["export function rpn_big(src: string): string  // throws Error on failure"],
 "args": {11: ['"1" + " 7 +".repeat(1500) + " 3 *"'], 12: ['"2" + " 2 *".repeat(300) + " -1 *"']},
 "spared": ["055: BigInt is allowed, as Python's int was; Drics and Rust must write big-integer arithmetic by hand"],
 "description": """Evaluate an expression in reverse Polish notation whose numbers can have hundreds of digits, and return the exact result as decimal text.

Split `src` into tokens at runs of whitespace, ignoring leading and trailing whitespace. A token that is an optional `-` followed by one or more ASCII digits 0-9 and nothing else is a number (leading zeros are allowed: `007` is 7, and `-0` is 0). The tokens `+`, `-` and `*` are operators: each pops b (the top of the stack), then a, and pushes a + b, a - b or a * b. Any other token is an error.

Process the tokens from left to right and throw the first error met, numbering tokens from 1 (""" + ERRS + """): Error("token N: bad token: TEXT") for a token that is neither a number nor an operator, and Error("token N: stack underflow") for an operator with fewer than two numbers on the stack. After the last token: no numbers throws Error("empty expression"), and more than one throws Error("leftover values: K") where K is how many there are. Otherwise return the one remaining number in canonical form: no leading zeros, `-` only before a nonzero number, so zero is "0".

The hidden tests multiply 200-digit numbers and run expressions of thousands of tokens. """ + PURE},
}

for _k in ("041", "044", "045", "046", "047", "048", "049", "050", "051", "052", "053", "055"):
    PORTS[_k].setdefault("variant_fields", {})
