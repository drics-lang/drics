"""DricsBench 200 specs: the pilot tasks that proved the pipeline (056-059, 126)."""
from lib200 import task, ex, Fn, Err

SPECS = [
task("056-run-length", "Run-length encoding", "easy",
     "fn run_length(text: Str) -> Str",
     """Encode the text with run-length encoding: every maximal run of the same character becomes the
character followed by the decimal length of the run, so "aaabcc" gives "a3b1c2". Characters are
compared exactly (case matters, and a space is a character like any other). The empty text gives the
empty text.""",
     [ex("aaabcc", expected="a3b1c2"), ex("", expected=""), ex("abc"), ex("zzzzzzzzzzzz", expected="z12"),
      ex("aA  a"), ex("x"), ex("é" * 3 + "e"), ex("ab" * 50 + "c" * 120)],
     tags=["strings", "loop"]),

task("057-parse-duration", "Parse a duration", "medium",
     "fn parse_duration(text: Str) -> Result<Int, Str>",
     """Parse a duration such as "1h30m" or "45s" and return it in seconds. A duration is one or more
parts, each a run of decimal digits followed by a unit: h (3600 seconds), m (60) or s (1). Units must
appear in the order h, m, s, each at most once, so "1h2m3s", "2m" and "1h5s" are valid. There are no
spaces or signs. Errors, for the first problem found reading left to right: the empty text gives
<<errv:empty duration>>; a unit with no digits before it, or a character that is neither a digit nor
a unit, gives <<errv:bad duration>>; digits at the end with no unit give <<errv:missing unit>>; a unit
that appears again or out of order gives <<errv:unit out of order>>. Leading zeros are allowed
("007s" is 7). Numbers have at most 9 digits.""",
     [ex("1h30m", expected=5400), ex("45s", expected=45), ex("2m1h", expected=Err("unit out of order")),
      ex("", expected=Err("empty duration")), ex("1h2m3s"), ex("10"), ex("h"), ex("1x"), ex("007s"),
      ex("1h1h"), ex("0s"), ex("999999999h"), ex("1h5s"), ex("5s3m")],
     tags=["parsing", "result"]),

task("058-apply-n", "Apply a function n times", "easy",
     "fn apply_n(f: Fn(Int) -> Int, x: Int, n: Int) -> Int",
     """Return f applied n times to x: apply_n(f, x, 0) is x, apply_n(f, x, 1) is f(x), apply_n(f, x, 2)
is f(f(x)), and so on. <<requires:n >= 0>>""",
     [ex(Fn("fn(v: Int) -> Int { v + 3 }", "lambda v: v + 3", "|v| v + 3", "(v) => v + 3",
            "func(v int) int { return v + 3 }"), 1, 4, expected=13),
      ex(Fn("fn(v: Int) -> Int { v * 2 }", "lambda v: v * 2", "|v| v * 2", "(v) => v * 2",
            "func(v int) int { return v * 2 }"), 1, 10, expected=1024),
      ex(Fn("fn(v: Int) -> Int { v * 2 }", "lambda v: v * 2", "|v| v * 2", "(v) => v * 2",
            "func(v int) int { return v * 2 }"), 7, 0, expected=7),
      ex(Fn("fn(v: Int) -> Int { v - 1 }", "lambda v: v - 1", "|v| v - 1", "(v) => v - 1",
            "func(v int) int { return v - 1 }"), 0, 5000),
      ex(Fn("fn(v: Int) -> Int { (v * v + 1) % 1000 }", "lambda v: (v * v + 1) % 1000", "|v| (v * v + 1) % 1000",
            "(v) => (v * v + 1) % 1000", "func(v int) int { return (v*v + 1) % 1000 }"), 2, 7),
      ex(Fn("fn(v: Int) -> Int { v + 1 }", "lambda v: v + 1", "|v| v + 1", "(v) => v + 1",
            "func(v int) int { return v + 1 }"), 0, -1, fails=True)],
     contracts=["requires"], tags=["closures", "contracts"]),

task("059-count-matching-lines", "Count matching lines in a file", "easy",
     "fn count_matching(path: Str, word: Str) -> Result<Int, Str> uses File",
     """Read the text file at path and return how many of its lines contain word as a substring
(case-sensitive). Lines are separated by "\\n"; a final "\\n" does not start another line, and an
empty file has no lines. If the file cannot be read, <<err:cannot read PATH>>, where PATH is the
path as given.""",
     [ex("$DIR/a.txt", "cat", expected=2), ex("$DIR/a.txt", "dog", expected=1), ex("$DIR/empty.txt", "x", expected=0),
      ex("$DIR/missing.txt", "x"), ex("$DIR/a.txt", ""), ex("$DIR/a.txt", "Cat"), ex("$DIR/b.txt", "a")],
     files={"a.txt": "the cat\nconcatenate\nhot dog\nCAT\n", "empty.txt": "", "b.txt": "a\n\na"},
     tags=["effects", "file", "result"]),

task("126-bool-expr", "Parse and evaluate boolean expressions", "hard",
     "fn truth_table(src: Str) -> Result<List<Str>, Str>",
     """<<types>>Write three functions.

parse_bool(src) parses a boolean expression. Tokens are `true`, `false`, `!`, `&`, `|`, `(`, `)`, and
variable names (one or more lowercase ASCII letters, other than `true` and `false`); spaces between
tokens are ignored. `!` binds tightest, then `&`, then `|`; `&` and `|` group to the left, so
"a | b & !c" is Or(Var("a"), And(Var("b"), Not(Var("c")))) and "a & b & c" is And(And(a, b), c).
Errors: a character that cannot start a token gives <<errv:bad character at N>>, where N is its
0-based index in src; any other problem (a missing operand, a missing or extra parenthesis, input left
over, an empty expression) gives <<errv:syntax error>>. A bad character anywhere is reported even if
a syntax error comes earlier.

eval_bool(e, env) evaluates e with the variables' values from env; an unbound variable gives
<<errv:unbound NAME>>. `&` and `|` evaluate their left side first and short-circuit, so
"false & x" is false even when x is unbound.

truth_table(src) parses src, then evaluates it for every assignment of its distinct variables, sorted
by name. Rows are in binary counting order with the first variable as the most significant bit (all
false first). Each row is the variable values as 0 or 1 followed by the result, joined by single
spaces, for example "0 1 1". An expression with no variables gives one row with just the result. At
most 10 variables appear.""",
     [ex("a & b", expected=["0 0 0", "0 1 0", "1 0 0", "1 1 1"]),
      ex("!true", expected=["0"]),
      ex("a | b & !c", call="parse_bool",
         expected=("Or", ("Var", "a"), ("And", ("Var", "b"), ("Not", ("Var", "c"))))),
      ex("x | (y", expected=Err("syntax error")),
      ex("a $ b"), ex("(a | b", call="parse_bool"), ex("a b", call="parse_bool"), ex("", call="parse_bool"),
      ex("a & b & c", call="parse_bool"), ex("!!a", call="parse_bool"), ex("truex | false"),
      ex(("And", ("Lit", False), ("Var", "x")), {}, call="eval_bool", expected=False),
      ex(("Or", ("Var", "x"), ("Var", "y")), {"x": False}, call="eval_bool", expected=Err("unbound y")),
      ex(("Not", ("Var", "q")), {"q": False}, call="eval_bool"),
      ex("(a | !b) & (b | c) & !(a & c)"), ex(") a ("), ex("a & ) % ("),
      ex(" | ".join(chr(97 + i) * 2 for i in range(10)))],
     tier=2,
     types=["enum Expr {\n    Lit(Bool),\n    Var(Str),\n    Not(Expr),\n    And(Expr, Expr),\n    Or(Expr, Expr),\n}"],
     variant_fields={"Lit": ["value"], "Var": ["name"], "Not": ["inner"], "And": ["left", "right"],
                     "Or": ["left", "right"]},
     also=["fn parse_bool(src: Str) -> Result<Expr, Str>",
           "fn eval_bool(e: Expr, env: Map<Str, Bool>) -> Result<Bool, Str>"],
     tags=["parsing", "recursive-enum", "result", "maps"]),
]
