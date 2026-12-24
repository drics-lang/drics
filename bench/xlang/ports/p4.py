"""Python ports of tasks 049-055 (tier 2)."""

PURE = "The function must be pure: it must not do any I/O (no files, environment variables or printing) or change global state."
ERRS = "Errors are reported by raising ValueError with exactly the given message."

HOME = 'lambda n: "/h" if n == "HOME" else None'
E = "Event"

PORTS = {
"049": {"sigs": ["def expand(path: str) -> str  # raises ValueError on error",
                 "def include_target(line: str) -> str | None"],
 "description": """`include_target(line)` decides whether one line is an include directive. It is one when the line starts with exactly `#include ` (the 8 characters `#include` and then one space, at the very start of the line) and what follows, with spaces and tabs trimmed from both ends, is non-empty and contains no whitespace: then return that trimmed text, the target name. Otherwise return None. So "#include   b.txt " gives "b.txt", and "  #include b.txt", "#includeb.txt", "#include", "#include " and "#include a b" give None. include_target must be pure (no I/O); it is tested on its own.

`expand(path)` reads the file at `path` and returns its text with every include directive replaced, recursively, by the expanded text of the file it names. Split a file into lines with `str.splitlines()`. The target of a directive in the file at path P is found in P's folder: the target path is P up to and including its last `/`, followed by the target name (if P has no `/`, the target path is just the name). The result is every output line followed by "\\n" (so an empty result is "", and the result ends with "\\n" otherwise). A file may be included any number of times, as long as it is not inside its own expansion. expand reads files and does no other I/O, and should use include_target for directives. Keep the other helpers pure.

Below, the NAME of a path is the part after its last `/`. Process lines from first to last, expanding each include as it is met, and raise the first error (""" + ERRS + """):
- the file passed to expand cannot be read: ValueError("cannot read NAME");
- a directive's target path is the path of a file currently being expanded (the root file, or one of the files on the chain of includes that led to this line, or this file itself): ValueError("include cycle: A -> B -> ... -> T"), the NAMEs of that chain of files from the root file down to the current file, followed by the NAME of the target. For example a.txt includes b.txt, which includes c.txt, which includes b.txt: "include cycle: a.txt -> b.txt -> c.txt -> b.txt";
- a directive's target cannot be read: ValueError("FILE line N: cannot include TARGET"), where FILE is the NAME of the file containing the directive, N its line number counting from 1, and TARGET the target name as written in the directive;
- an error inside an included file is passed on unchanged.

The hidden tests include a file with 400 includes and a chain of 60 nested includes."""},
"050": {"sigs": ["def load_settings(path: str) -> dict[str, str]  # raises ValueError on error",
                 "def expand_vars(text: str, lookup: Callable[[str], str | None]) -> str  # raises ValueError on error"],
 "args": {2: ['"cost: $$5, home: ${HOME}, $x"', HOME], 4: ['"x ${ y"', HOME], 5: ['"${}"', HOME],
          6: ['"a${HOME}b${v}"', 'lambda n: "$${w}" if n == "v" else n + "!"'],
          7: ['"$$${DRICSBENCH_USER}$$$"', "lambda n: os.environ.get(n)"]},
 "description": """Write two functions. """ + ERRS + """

`expand_vars(text, lookup)` replaces references in `text`, scanning it from left to right:
- `$$` becomes one `$`;
- `${NAME}` becomes lookup(NAME), where NAME is everything between `${` and the next `}`. If there is no `}` after the `${`, raise ValueError("unclosed ${ at P"), where P is the index of the `$`, counting characters from 0. NAME must be one or more of the characters A-Z, a-z, 0-9 and `_`, not starting with a digit, else ValueError("bad variable name: \\"NAME\\"") (NAME in double quotes, as written, possibly empty). If lookup returns None, ValueError("undefined variable: NAME");
- every other character, including a `$` not followed by `$` or `{`, is kept as it is.
Text produced by a replacement is not scanned again. Raise the first error met. `lookup` may have side effects: expand_vars itself must do no I/O of its own, and does exactly what lookup does. It is tested on its own.

`load_settings(path)` reads a settings file and returns its settings as a dict from key to value. It reads the file and environment variables, and does no other I/O. If the file cannot be read, raise ValueError("cannot read PATH") with the path as given. Split the text with `str.splitlines()` and number lines from 1. Trim each line (str.strip()); skip it if it is then empty or starts with `#`. Otherwise it must contain `=`; split it at the first `=`: the key is the trimmed text before it, which must follow the NAME rule above, and the value is the trimmed text after it (it may be empty, and may contain more `=`). Expand the value with expand_vars, where a NAME is looked up first among the settings defined on earlier lines (with their latest, already expanded value), and if it is not one of them, as an environment variable (os.environ). Then set the key to the expanded value; a later line with the same key replaces it. Errors, for the first bad line: ValueError("line N: missing ="), ValueError("line N: bad key: \\"KEY\\"") (the trimmed key in double quotes), or ValueError("line N: " followed by the message of the error from expand_vars).

Keep every helper other than these two pure, or doing no I/O beyond calling the lookup it is given. The hidden tests include a 600-line file."""},
"051": {"sigs": ["def allocate(total: int, weights: list[int]) -> list[int]"],
 "args": {12: ["1000003", "[i * 37 % 101 for i in range(3000)]"]},
 "description": """Split the whole number `total` into parts proportional to `weights`, so that the parts are whole numbers that add up to exactly `total` (the largest remainder method). Let W be the sum of the weights. Each part i first gets floor(total * weights[i] / W), and its remainder is (total * weights[i]) mod W. The amount still left over, total minus the sum of those parts, is then handed out one unit at a time to the parts with the largest remainders, at most one unit per part; when two remainders are equal, the part with the smaller index gets its unit first. Return the parts in the order of `weights`.

The function must check its preconditions with `assert` statements that reject every invalid input: `total` must be >= 0, every weight must be >= 0, and W must be > 0 (so an empty list, or a list of zeros, is rejected). The hidden tests call it with invalid inputs and expect AssertionError. It must also check its postcondition with an `assert` before returning; a good one says the result has one part per weight and the parts add up to `total`.

Inputs: total <= 10^15 and W <= 10^6. The hidden tests include 3,000 weights. """ + PURE},
"052": {"sigs": ["def simulate(start: list[Event], handler: Callable[[Event], list[Event]], limit: int) -> list[str]  # raises ValueError on error"],
 "args": {1: ['[Event(time=3, name="ping"), Event(time=1, name="boot"), Event(time=8, name="ping")]',
              'lambda e: [Event(time=e.time + 5, name="pong")] if e.name == "ping" else []', "10"],
          2: ['[Event(time=0, name="a"), Event(time=0, name="b")]',
              'lambda e: [Event(time=e.time, name="c"), Event(time=e.time, name="d")] if e.name == "a" else []', "10"],
          3: ['[Event(time=2, name="ok"), Event(time=4, name="late")]',
              'lambda e: [Event(time=e.time - 1, name="oops")] if e.name == "late" else []', "10"],
          4: ["[]", "lambda e: []", "1"],
          5: ['[Event(time=1, name="x"), Event(time=2, name="y")]', "lambda e: []", "2"],
          6: ['[Event(time=1, name="x"), Event(time=2, name="y"), Event(time=3, name="z")]', "lambda e: []", "2"],
          7: ['[Event(time=0, name="tick")]', "lambda e: [Event(time=e.time + 1, name=e.name)]", "50"],
          8: ['[Event(time=1, name="x")]', "lambda e: []", "0"],
          9: ['[Event(time=0, name="tick")]',
              'lambda e: ([Event(time=e.time + 1, name="tick"), Event(time=e.time + 1, name="tock")] if e.time % 100 == 0 else [Event(time=e.time + 1, name="tick")]) if e.name == "tick" and e.time < 1999 else []',
              "5000"],
          10: ['[Event(time=(299 - i) // 2 - 50, name="e" + str(i)) for i in range(300)]',
               'lambda e: [Event(time=e.time + 3, name="f" + e.name)] if e.time % 7 == 0 and not e.name.startswith("f") else []',
               "1000"],
          11: ['[Event(time=0, name="w")]',
               '(lambda e: (lambda gap: [Event(time=e.time + gap, name=e.name)] if e.time < 20 else [])(int(os.environ.get("DRICSBENCH_GAP", "1"))))',
               "100"],
          12: ['[Event(time=10, name="s")]',
               'lambda e: [Event(time=e.time + 1, name="ok1"), Event(time=e.time - 2, name="bad1"), Event(time=e.time - 1, name="bad2")] if e.name == "s" else []',
               "10"]},
 "description": """Declare this dataclass exactly:

@dataclass
class Event:
    time: int
    name: str

Run a discrete event simulation and return its log. The pending events start as `start`. Repeatedly take the pending event with the smallest `time`; when several have the same time, take the one that was scheduled first. The events of `start` are scheduled first, in list order, and every event returned by `handler` is scheduled when it is returned, in the order of the returned list, after everything scheduled before it. For each event taken, add the line "TIME NAME" to the log (for example "5 pong"), then call handler(event) exactly once; it returns the follow-up events to schedule. Times can be negative. Stop when no events are pending and return the log.

Errors (""" + ERRS + """): a follow-up event whose time is smaller than the time of the event that produced it raises ValueError("NAME at TIME schedules NAME2 at TIME2 in the past") for the first such event in the returned list (for example "late at 4 schedules oops at 3 in the past"). At most `limit` events are taken: if `limit` events have been taken and handled and events are still pending, raise ValueError("stopped after LIMIT events"). If none are pending at that point, the log is returned. An error discards the log.

`handler` may have side effects: simulate itself must do no I/O of its own, and does exactly what the handler does; a hidden test passes a handler that reads an environment variable. The function must check the precondition limit > 0 with an `assert` statement: a hidden test calls it with limit 0 and expects AssertionError. The hidden tests include a simulation of about 2,000 events and one that starts with 300 events in reverse time order."""},
"053": {"sigs": ["def matches(pattern: str, text: str) -> bool  # raises ValueError on error"],
 "forbidden": {"modules": ["re", "fnmatch"]},
 "description": """Decide whether the whole of text matches pattern, a small regular-expression language. Return True or False, or raise ValueError with the first error in the pattern. Implement the language described here yourself: the solution must not use the `re` or `fnmatch` modules.

Pattern syntax. A pattern is a sequence of atoms, each optionally followed by one quantifier:
- `.` matches any one character.
- `\\` followed by any character matches exactly that character (so `\\.`, `\\*`, `\\[`, `\\\\` match a literal . * [ \\).
- `[...]` is a class, matching one character that is in it, or with `[^...]` one character that is not in it. Inside the brackets each member is one character, or `\\` and any character (an escaped character; use `\\]` for a `]` and `\\\\` for a backslash). Two members joined by `-`, as in `a-z` or `\\[-\\]`, form a range: every character whose code is from the first's code to the second's, both included. A `-` is an ordinary member when it comes first or when it is followed by the closing `]` (`[-a]` and `[a-]` both contain `-` and `a`). The `^` is special only directly after `[`. The class ends at the first `]` that is not escaped.
- Every other character, including `]`, `(`, `)`, `|`, `{`, `^` and `$` outside a class, is a literal that matches itself. There are no groups, alternatives or anchors.
- A quantifier applies to the atom just before it: `*` means zero or more, `+` one or more, `?` zero or one.
The examples are written as Python string literals, so the source "colou?r\\\\." is the pattern colou?r\\. (one backslash). The match must cover the whole text (text "ab" does not match pattern "a"). Characters are compared exactly, case included. The empty pattern matches only the empty text.

Errors. Read the pattern from left to right and raise the first error met, where P is a 0-based character position in the pattern (""" + ERRS + """):
- a quantifier at the start of the pattern or directly after another quantifier: ValueError("bad pattern: nothing to repeat at P"), P being the quantifier's position ("a**" gives position 2);
- a `\\` that is the last character of the pattern, inside a class or not: ValueError("bad pattern: trailing \\\\ at P"), P being that backslash's position (the message contains one backslash);
- a range whose second character has a smaller code than its first: ValueError("bad pattern: bad range at P"), P being the position where the range starts;
- a class with no closing `]`: ValueError("bad pattern: unclosed [ at P"), P being the position of its `[`;
- a class with no members, `[]` or `[^]`: ValueError("bad pattern: empty class at P"), P being the position of its `[`.

The hidden tests include patterns with many quantifiers, such as 15 copies of `a*` followed by `c` against 40 a's, so trying every way to split the text is far too slow: remember which (atom, text position) pairs you have already decided, or compute a table. """ + PURE},
"054": {"sigs": ["def type_of(t: Term) -> str  # raises ValueError on error"],
 "args": {11: ['(lambda: (t := Var("x299"), [t := Let(f"x{i}", Lit(0) if i == 0 else Add(Var(f"x{i - 1}"), Lit(1)), t) for i in [299 - k for k in range(300)]], t)[-1])()'],
          12: ['(lambda: (t := Var("x0"), [t := Lam(f"x{199 - k}", TInt(), t) for k in range(200)], t)[-1])()']},
 "description": """Declare these classes exactly (one dataclass per kind of type and of term):

@dataclass
class TInt:
    pass

@dataclass
class TBool:
    pass

@dataclass
class TFun:
    arg: Ty
    result: Ty

Ty = TInt | TBool | TFun

@dataclass
class Lit:
    n: int

@dataclass
class BoolLit:
    b: bool

@dataclass
class Var:
    name: str

@dataclass
class Add:
    left: Term
    right: Term

@dataclass
class Eq:
    left: Term
    right: Term

@dataclass
class If:
    cond: Term
    then: Term
    orelse: Term

@dataclass
class Lam:
    param: str
    ty: Ty
    body: Term

@dataclass
class App:
    fn: Term
    arg: Term

@dataclass
class Let:
    name: str
    value: Term
    body: Term

Term = Lit | BoolLit | Var | Add | Eq | If | Lam | App | Let

Type-check the term t of a small typed lambda calculus and return its type, printed, or raise the first type error (""" + ERRS + """).

Printing types: TInt is "Int", TBool is "Bool", and TFun(a, b), the type of functions from a to b, is "A -> B". The arrow groups to the right, so TFun(TInt(), TFun(TInt(), TBool())) is "Int -> Int -> Bool"; a function type on the left of an arrow is put in parentheses, so TFun(TFun(TInt(), TInt()), TInt()) is "(Int -> Int) -> Int". There are no other spaces or parentheses. Every type inside an error message is printed this way.

Rules. A variable is bound by Lam and Let; Var(x) has the type of the innermost enclosing binding of x, and an inner binding of the same name hides an outer one inside its body only. For every term other than Lit, BoolLit and Var, first check all of its sub-terms from left to right (for If: the condition, then the first branch, then the second), raising the first error found inside them, and only then apply the term's own rule:
- Lit(n) is Int and BoolLit(b) is Bool.
- Var(x): if no enclosing binding names x, ValueError("unbound variable: x").
- Add(a, b) is Int. If a is not Int: ValueError("Add expects Int, got T") with a's type T; otherwise if b is not Int, the same message with b's type.
- Eq(a, b) is Bool. If a and b have different types: ValueError("Eq operands differ: TA vs TB"). Otherwise, if they are function types: ValueError("Eq cannot compare functions: T").
- If(c, x, y) has the type of x. If c is not Bool: ValueError("If condition must be Bool, got T"). Otherwise, if x and y have different types: ValueError("If branches differ: TX vs TY").
- Lam(x, ty, body) is TFun(ty, the type of body), where body is checked with x bound to ty.
- App(f, a): if f's type is not a function type: ValueError("cannot apply a value of type T"). If it is TFun(p, r) and a's type is not p: ValueError("argument mismatch: expected P, got A"). Otherwise it is r.
- Let(x, v, body) is the type of body, checked with x bound to v's type. v is checked outside the binding (so x in v means an outer x, if there is one).
Two types are the same only if they are structurally equal.

""" + PURE},
"055": {"sigs": ["def rpn_big(src: str) -> str  # raises ValueError on error"],
 "args": {11: ['"1" + " 7 +" * 1500 + " 3 *"'], 12: ['"2" + " 2 *" * 300 + " -1 *"']},
 "description": """Evaluate an expression in reverse Polish notation whose numbers can have hundreds of digits, and return the exact result as decimal text.

Split `src` into tokens with `str.split()`. A token that is an optional `-` followed by one or more ASCII digits 0-9 and nothing else is a number (leading zeros are allowed: `007` is 7, and `-0` is 0). The tokens `+`, `-` and `*` are operators: each pops b (the top of the stack), then a, and pushes a + b, a - b or a * b. Any other token is an error.

Process the tokens from left to right and raise the first error met, numbering tokens from 1 (""" + ERRS + """): ValueError("token N: bad token: TEXT") for a token that is neither a number nor an operator, and ValueError("token N: stack underflow") for an operator with fewer than two numbers on the stack. After the last token: no numbers raises ValueError("empty expression"), and more than one raises ValueError("leftover values: K") where K is how many there are. Otherwise return the one remaining number in canonical form: no leading zeros, `-` only before a nonzero number, so zero is "0".

The hidden tests multiply 200-digit numbers and run expressions of thousands of tokens. """ + PURE},
}
