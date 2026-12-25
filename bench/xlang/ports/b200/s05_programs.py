"""DricsBench 200 specs, batch E: parsers, interpreters and larger multi-function programs (127-141).

All tier 2, hard: several cooperating functions (the `also` ones tested alone with `call=`), exact
error messages with a stated priority, and large hidden inputs."""
from lib200 import task, ex, Err


def _lcg(seed, n, mod):
    out, s = [], seed
    for _ in range(n):
        s = s * 48271 % 2147483647
        out.append(s % mod)
    return out


# ---------------------------------------------------------------- 127 helpers
_LISP_DEEP = "(+ 1 " * 400 + "0" + ")" * 400
_LISP_LET = ("(let ((x0 1) " + " ".join(f"(x{i} (+ x{i - 1} {i}))" for i in range(1, 301)) + ") (- x300 x0))")
_LISP_IF = "".join(f"(if (= n {i}) {i * 10} " for i in range(200)) + "-1" + ")" * 200

# ---------------------------------------------------------------- 128 helpers
_ASM_COUNT = """load a 0
load b 1
load c 3000
loop: add a b
out a
sub c b
jz c done
jump loop
done: halt"""
_ASM_FACT = """; factorial until overflow
load a 1
load d 1
load b 1
next: mul a d
out a
add d b
jump next"""

# ---------------------------------------------------------------- 129 helpers
_MD_BIG = "\n".join(["# Big"] + [f"- item _{i}_ & **{i * 2}**" for i in range(1500)] + [""]
                    + [f"line {i} has `code {i}` <tag>" for i in range(1500)])
_MD_INLINE = "_x_ **y** `z` " * 800

# ---------------------------------------------------------------- 130 helpers
_CTX = {"name": ("Word", "Ada"), "langs": ("Words", ["Drics", "Rust"]), "empty": ("Words", []),
        "pad": ("Word", "  hi there  ")}
_TPL_BIG_CTX = {"xs": ("Words", [f"w{i}" for i in range(3000)]),
                "ys": ("Words", [str(i) for i in range(60)]), "sep": ("Word", ";")}

# ---------------------------------------------------------------- 131 helpers
_JSON_BIG = "[" + ", ".join(str((i * 7919) % 100003 - 50000) for i in range(3000)) + "]"
_JSON_DEEP = "[" * 300 + '{"k": null}' + "]" * 300
_JSON_OBJ = "{" + ", ".join(f'"key{i}": {{"v": [{i}, "s{i}", {str(i % 2 == 0).lower()}]}}' for i in range(800)) + "}"

# ---------------------------------------------------------------- 132 helpers
_CALC_BIG = "\n".join(["let a = 0", "let b = 1"] + [f"let t{i} = a + b\na = b\nb = t{i} % 1000003" for i in range(600)]
                      + ["print a", "print b"])
_CALC_LONG = "print " + " + ".join(f"{i} * {i % 7} - {i % 5}" for i in range(1500))
_CALC_DEEP = "let x = 3\nprint " + "(" * 300 + "x" + " * 1)" * 300

# ---------------------------------------------------------------- 133 helpers
_PATHS = ["src/main.drc", "src/lib/util.drc", "README.md", "docs/a.md", "src/x.txt", "main.drc"]
_GLOB_BIG_PATHS = (["a" * 200, "a" * 199 + "b", "a" * 120 + "/" + "a" * 79 + "b"]
                   + [f"dir{i % 13}/sub{i % 7}/file{i}.{['drc', 'md', 'txt'][i % 3]}" for i in range(300)])

# ---------------------------------------------------------------- 134 helpers
_ROWS = [
    {"name": "Ann", "dept": "eng", "age": 34, "salary": 120},
    {"name": "Bo", "dept": "ops", "age": 28, "salary": 90},
    {"name": "Cy", "dept": "eng", "age": 45, "salary": 150},
    {"name": "Di", "dept": "eng", "age": 30, "salary": 120},
    {"name": "Ed", "dept": "hr", "age": 51, "salary": 80},
    {"name": "Flo", "dept": "ops", "age": 30, "salary": 95},
    {"name": "Gus", "dept": "hr", "age": 23, "salary": 60},
    {"name": "Hal", "dept": "eng", "age": 28, "salary": 101},
]
_R = _lcg(7, 3000 * 3, 1000)
_ROWS_BIG = [{"name": f"p{i:04d}", "dept": ["eng", "ops", "hr", "art"][_R[3 * i] % 4], "age": 20 + _R[3 * i + 1] % 45,
              "salary": 50 + _R[3 * i + 2] % 200} for i in range(3000)]
_Q_BIG = "where " + " or ".join(f"age = {20 + k} and salary > {k * 3}" for k in range(100)) \
    + " order by dept desc, age, salary desc, name limit 500"


SPECS = [
task("127-tiny-lisp", "Parse and evaluate a tiny Lisp", "hard",
     "fn run_lisp(src: Str) -> Result<Int, Str>",
     """<<types>>Write three functions.

parse_sexp(src) parses one s-expression. The text is split into tokens: `(`, `)`, and words, a word
being a maximal run of characters that are not a space, tab, newline or parenthesis. A word that is
an optional `-` followed by one or more decimal digits is a Num (leading zeros allowed, "-0" is 0;
numbers have at most 15 digits); every other word is an Atom (so "-", "--5" and "5a" are atoms). A
parenthesised sequence of expressions is an Items list, possibly empty. The text must hold exactly
one expression. Errors, for the first problem met reading the tokens left to right: no tokens at all
gives <<errv:empty input>>; a `)` where an expression should start gives <<errv:unexpected )>>; the
end of the text inside an open list gives <<errv:unclosed (>>; tokens left after the expression give
<<errv:trailing input>>.

eval_sexp(e, env) evaluates e. A Num is its value. An Atom is looked up in env: missing gives
<<errv:unbound NAME>>. An empty Items gives <<errv:empty list>>. Otherwise the first item is the
operator: if it is not an Atom, <<errv:bad operator>>. The operators:
- `+` and `*` take any number of arguments (none gives 0 and 1); `-` takes at least one (one argument
  negates it, more subtract the rest from the first, left to right); `/` takes exactly two and
  divides, rounding toward zero, with <<errv:division by zero>> for a zero divisor; `<` and `=` take
  exactly two and give 1 when the comparison holds, else 0. A wrong number of arguments gives
  <<errv:bad arity for OP>> and is checked before any argument is evaluated. Arguments are evaluated
  left to right and the first error is returned.
- `(if c t e)` needs exactly three arguments (else <<errv:bad arity for if>>); it evaluates c, then
  only t when c is not 0, or only e when c is 0.
- `(let ((x e1) (y e2) ...) body)` needs exactly two arguments: an Items list of bindings, each an Items
  of exactly two elements whose first is an Atom; any other shape gives <<errv:bad let>>, checked for
  the whole let before anything is evaluated. The bindings are evaluated in order, each seeing the
  ones before it, then body is evaluated with all of them; a binding hides an env entry of the same
  name. env itself is not changed.
- Any other Atom operator gives <<errv:unknown operator NAME>>.
Inputs keep every value within -10^15 to 10^15.

run_lisp(src) parses src and evaluates it with an empty env.""",
     [ex("(+ 1 2 (* 3 4))", expected=15),
      ex("(let ((x 5) (y (* x 2))) (if (< x y) (- y x) 0))", expected=5),
      ex("(a (-7 b) ())", call="parse_sexp",
         expected=("Items", [("Atom", "a"), ("Items", [("Num", -7), ("Atom", "b")]), ("Items", [])])),
      ex("(/ 7 0)", expected=Err("division by zero")),
      ex("(/ -7 2)"), ex(""), ex(" )", call="parse_sexp"), ex("(+ 1 (2", call="parse_sexp"),
      ex("1 2", call="parse_sexp"), ex("(- - --5 -0 007 5a)", call="parse_sexp"), ex("(foo 1)"),
      ex("((+ 1) 2)"), ex("()"), ex("(- 5 (-) )"), ex("(- 10 1 2 3)"), ex("(if 0 (/ 1 0) 7)"),
      ex("(let ((x (/ 1 0)) (2 3)) x)"), ex("(let ((x 1)) (+ x y))"), ex("(= (/ 1 0))"), ex("(+\n1\t2 (*)) "),
      ex(("Items", [("Atom", "let"), ("Items", [("Items", [("Atom", "a"), ("Num", 9)])]),
                    ("Items", [("Atom", "*"), ("Atom", "a"), ("Atom", "b")])]), {"a": 2, "b": 3}, call="eval_sexp"),
      ex("(+ " + " ".join(str(i) for i in range(1, 3001)) + ")"), ex(_LISP_DEEP), ex(_LISP_LET),
      ex("(let ((n 137)) " + _LISP_IF + ")")],
     tier=2,
     types=["enum Sexp {\n    Atom(Str),\n    Num(Int),\n    Items(List<Sexp>),\n}"],
     variant_fields={"Atom": ["name"], "Num": ["value"], "Items": ["items"]},
     also=["fn parse_sexp(src: Str) -> Result<Sexp, Str>",
           "fn eval_sexp(e: Sexp, env: Map<Str, Int>) -> Result<Int, Str>"],
     tags=["parsing", "interpreter", "recursive-enum", "result", "maps"]),

task("128-assemble-and-run", "Assemble and run a register machine", "hard",
     "fn assemble_and_run(src: Str, limit: Int) -> Result<List<Int>, Str>",
     """<<types>>Write three functions.

assemble(src) turns assembly text into instructions. src is split into lines on "\\n" (numbered from
1). On each line, everything from the first `;` is a comment and is dropped; the rest is split into
words on spaces (runs of spaces count as one, and leading or trailing spaces are ignored). If the
first word ends with `:` it defines a label (the word without the colon); the remaining words, if
any, are one instruction. A line with no instruction emits nothing. The instructions, with R and S
registers, N a number and L a label:
- `load R N` is Load(R, N); `move R S` is Move(R, S) (R = S); `add R S`, `sub R S`, `mul R S` are
  Add, Sub, Mul (R = R op S); `jump L` is Jump(target); `jz R L` is JumpZero(R, target) (jump when R
  is 0); `out R` is Out(R) (append R to the output); `halt` is Halt.
- A register is one of the single letters a to h. A number is an optional `-` and 1 to 9 decimal
  digits. A label name is a lowercase ASCII letter followed by lowercase letters, digits or `_`.
- A label's target is the index (from 0) of the first instruction on its line or after it, so a
  label after the last instruction targets the number of instructions. Labels may be used before the
  line that defines them.
Errors, all of the form "line N: ...": the error on the earliest line wins, and within a line the
first of, in this order: <<errv:line N: bad label X>> (an invalid label name), <<errv:line N:
duplicate label X>> (defined on an earlier line), <<errv:line N: unknown instruction X>>, <<errv:line
N: wrong operand count>>, then the operands left to right: <<errv:line N: bad register X>>,
<<errv:line N: bad number X>>, <<errv:line N: unknown label X>> (no line of src defines X with a valid
name).

run_program(prog, limit) runs the instructions. Registers a to h start at 0 and execution starts at
index 0. Running stops with success when the next index equals the number of instructions or after a
Halt. Before each instruction, if limit instructions have already run, return <<errv:step limit
exceeded>> (Halt counts as an instruction; reaching the end does not). A jump that is taken to a
target below 0 or above the number of instructions gives <<errv:bad jump at I>>, I being the index of
the jump; a JumpZero that is not taken never checks its target. Every value written to a register
must be between -1000000000 and 1000000000 inclusive, otherwise <<errv:overflow at I>>, I being the
index of the instruction. The result is the output list. Register names in prog are always a to h.

assemble_and_run(src, limit) assembles src, then runs it with limit.""",
     [ex("load a 5\nload b 1\nloop: out a\nsub a b\njz a end\njump loop\nend: halt", 100, expected=[5, 4, 3, 2, 1]),
      ex("start: load c -12 ; set c\n\n   move a c\nadd a a\njz b start\nout a", call="assemble",
         expected=[("Load", "c", -12), ("Move", "a", "c"), ("Add", "a", "a"), ("JumpZero", "b", 0), ("Out", "a")]),
      ex("load a 3\nmul a a\nout a", 3, expected=[9]),
      ex("frob a", 10), ex("halt\nload a", 10), ex("load a 1x", 10),
      ex("jump nowhere", 10), ex("x: halt\nx: halt", 10), ex("Bad: halt", 10), ex("load a 1\nfrob\njump nope", 10),
      ex("load q zz", 10),
      ex("jump end\nout a\nend:", call="assemble"), ex("x: jump x", 1000),
      ex("load a 1\nhalt\nout a", 2), ex("load a 1\nhalt\nout a", 1),
      ex("load a 999999999\nout a\nadd a a", 10), ex("  load   a 7   ; comment\n;only comment\nout a\n", 10),
      ex("load a -4\nload b 6\nmove c a\nsub c b\nmul c a\nout c\nmul a b\nout a", 20),
      ex([("Jump", 5)], 10, call="run_program"),       ex([("Load", "b", 1), ("JumpZero", "b", -1), ("JumpZero", "a", 3), ("Out", "b")], 10, call="run_program"),
      ex([], 0, call="run_program"), ex([("Load", "a", 2000000000)], 5, call="run_program"),
      ex(_ASM_COUNT, 100000), ex(_ASM_COUNT, 12000), ex(_ASM_FACT, 1000)],
     tier=2,
     types=["enum Instr {\n    Load(Str, Int),\n    Move(Str, Str),\n    Add(Str, Str),\n    Sub(Str, Str),\n"
            "    Mul(Str, Str),\n    Jump(Int),\n    JumpZero(Str, Int),\n    Out(Str),\n    Halt,\n}"],
     variant_fields={"Load": ["reg", "val"], "Move": ["dst", "src"], "Add": ["dst", "src"], "Sub": ["dst", "src"],
                     "Mul": ["dst", "src"], "Jump": ["target"], "JumpZero": ["reg", "target"], "Out": ["reg"]},
     also=["fn assemble(src: Str) -> Result<List<Instr>, Str>",
           "fn run_program(prog: List<Instr>, limit: Int) -> Result<List<Int>, Str>"],
     tags=["parsing", "interpreter", "enum", "result"]),

task("129-markdown-subset", "Render a Markdown subset to HTML", "hard",
     "fn render_markdown(src: Str) -> Result<Str, Str>",
     """<<types>>Write three functions.

parse_blocks(src) splits src into lines on "\\n" (numbered from 1) and groups them into blocks:
- A line that is exactly ``` (three backticks) opens a code block; the lines after it up to the next
  line that is exactly ``` are the block's lines, kept verbatim (they are not headings, items or blank
  lines). The two fence lines are not part of it. The result is Code(lines).
- Outside code blocks, a blank line (empty or only spaces) ends the current paragraph or list.
- A heading line is 1 to 6 `#` characters followed by a space; it gives Heading(level, text) with the
  rest of the line trimmed of spaces. Any other line starting with `#` is an ordinary line.
- A line starting with "- " (no leading spaces) is a list item; its text is the rest trimmed of spaces.
  Consecutive items form one Bullets(items) block.
- Every other line is a paragraph line. Consecutive paragraph lines form one Para(text) block: each
  line trimmed of spaces, joined with single spaces.
- A heading, a fence line or a blank line ends the current paragraph or list; a paragraph line ends a
  list, and an item ends a paragraph.
Errors: a line that contains a tab character gives <<errv:line N: tab character>>, and a code block
with no closing fence gives <<errv:line N: unclosed code block>>, N being its opening fence line. If
there are several, report the one with the smallest line number.

render_inline(text) converts inline markup, reading left to right:
- A backtick starts code: if there is another backtick later and at least one character between them,
  the characters between become <code>...</code> with only escaping applied, and reading continues
  after the closing backtick.
- "**" starts strong: if the text has another "**" after it (the first occurrence starting after the
  opening pair) and at least one character between them, the part between is converted by these
  same rules and wrapped in <strong>...</strong>.
- `_` starts emphasis in the same way with the next `_`, giving <em>...</em>.
- A marker with no closing marker, or with nothing between, is ordinary text and reading continues
  after it (both characters for "**"). Ordinary characters are escaped: & as &amp;, < as &lt;, > as
  &gt;, " as &quot;. A single `*` is ordinary text.

render_markdown(src) parses src and renders each block, joining the blocks with "\\n": a Heading is
<hN>inline</hN>, a Para is <p>inline</p>, Bullets are "<ul>", then one "<li>inline</li>" line per
item, then "</ul>", these lines joined with "\\n", and Code is "<pre><code>" + the lines escaped (no
inline markup) and joined with "\\n" + "</code></pre>". A text with no blocks gives "". Inputs are ASCII
and contain no "\\r".""",
     [ex("# Title\n\nSome **bold** and _em_ text\nwith `a<b` code.\n\n- one\n- two & three",
         expected="<h1>Title</h1>\n<p>Some <strong>bold</strong> and <em>em</em> text with <code>a&lt;b</code> code.</p>\n"
                  "<ul>\n<li>one</li>\n<li>two &amp; three</li>\n</ul>"),
      ex("## Notes\ntext\n```\n# not a heading\n```\n- a\nb", call="parse_blocks",
         expected=[("Heading", 2, "Notes"), ("Para", "text"), ("Code", ["# not a heading"]), ("Bullets", ["a"]),
                   ("Para", "b")]),
      ex("**a _b_ c** and **open", call="render_inline", expected="<strong>a <em>b</em> c</strong> and **open"),
      ex("text\n```\ncode", expected=Err("line 2: unclosed code block")),
      ex("a\n\tb"), ex("```\nx\n\ty"), ex("a\tb\n```"), ex("####### seven\n#no space\n###### six"),
      ex("``", call="render_inline"), ex("a__b and ****", call="render_inline"),
      ex("`**x**` _a `b_ c`", call="render_inline"), ex('<"x"> & y', call="render_inline"),
      ex("***a***", call="render_inline"), ex(""), ex("   \n\n  "), ex("```\n<a>\n\n  x\n```\n```\n```"),
      ex("- a\n- b\npara\n- c\n\n- d\n# h\nx\ny"), ex("  - x\n-x\n- "), ex("#   **Big** _deal_  \n# "),
      ex("p1\n   \np2  \n  continued", call="parse_blocks"), ex(_MD_BIG), ex(_MD_INLINE, call="render_inline")],
     tier=2,
     types=["enum Block {\n    Heading(Int, Str),\n    Para(Str),\n    Bullets(List<Str>),\n    Code(List<Str>),\n}"],
     variant_fields={"Heading": ["level", "text"], "Para": ["text"], "Bullets": ["items"], "Code": ["lines"]},
     also=["fn parse_blocks(src: Str) -> Result<List<Block>, Str>", "fn render_inline(text: Str) -> Str"],
     tags=["parsing", "strings", "enum", "result"]),

task("130-template-render", "Render templates with filters and loops", "hard",
     "fn render_template(src: Str, ctx: Map<Str, Val>) -> Result<Str, Str>",
     """<<types>>Write three functions.

parse_template(src) reads the template left to right. Text outside tags becomes Raw(text) nodes
(consecutive text is one node; no empty Raw nodes). A tag starts at "{{" or "{%" (whichever comes
first) at index I (0-based, counting characters):
- "{{ ... }}" is a substitution, closed by the first "}}" after the "{{". Its inside is split on `|`;
  each part trimmed of spaces must be an identifier (a lowercase ASCII letter or `_`, then lowercase
  letters, digits or `_`). The first part is the variable name and the rest are filters, giving
  Subst(name, filters).
- "{% ... %}" is a statement, closed by the first "%}" after the "{%". Its inside split into words on
  spaces must be either `for X in Y` with identifiers X and Y, which opens a loop, or `endfor`, which
  closes the innermost open loop into Each(X, Y, body), body being the nodes between them.
- Errors, for the first problem met reading left to right: no closing "}}" or "%}" gives
  <<errv:unclosed tag at I>>; any other malformed tag gives <<errv:bad tag at I>>; an `endfor` with no
  open loop gives <<errv:unexpected endfor at I>>. If loops are still open at the end, <<errv:unclosed
  for at I>>, I being the tag of the most recently opened one.
A single "{" or "}" and a "}}" or "%}" outside a tag are ordinary text.

render(nodes, ctx) renders the nodes in order and joins the output. Raw gives its text. Subst looks
up the name (loop variables, innermost first, then ctx; missing gives <<errv:unknown variable
NAME>>), applies the filters left to right, and outputs the text of the final Word; if the final
value is Words, <<errv:not text: NAME>>. Filters: `upper`, `lower` (ASCII case) and `trim` (remove
leading and trailing spaces) need a Word, otherwise <<errv:filter F needs text>>; `len` gives a Word
holding the decimal length (characters of a Word, items of Words); `join` needs Words, otherwise
<<errv:filter join needs a list>>, and gives a Word of the items joined with ", "; any other filter
gives <<errv:unknown filter F>>. Each(X, Y, body) looks up Y the same way (missing gives
<<errv:unknown variable Y>>; a Word gives <<errv:not a list: Y>>) and renders body once per item, in
order, with X bound to Word(item). The first error in output order is returned; a body that is never
rendered reports nothing.

render_template(src, ctx) parses src completely, then renders it with ctx. Inputs are ASCII.""",
     [ex("Hi {{ name | upper }}! {% for l in langs %}[{{ l }}]{% endfor %} ({{ langs | len }})", _CTX,
         expected="Hi ADA! [Drics][Rust] (2)"),
      ex("a{{x|trim}}{% for i in xs %}{{i}}{% endfor %}", call="parse_template",
         expected=[("Raw", "a"), ("Subst", "x", ["trim"]), ("Each", "i", "xs", [("Subst", "i", [])])]),
      ex("{{ missing }}", {}, expected=Err("unknown variable missing")),
      ex("{{ name | shout }}", _CTX, expected=Err("unknown filter shout")),
      ex("{{ langs }}", _CTX), ex("{% for x in name %}{% endfor %}", _CTX), ex("{{ langs | upper }}", _CTX),
      ex("{{ name | join }}", _CTX), ex("ab {{ x", _CTX),
      ex("{{ x y }}", _CTX), ex("x {% endfor %}", _CTX),
      ex("{% for a in b %}{% for c in d %}x{% endfor %}", _CTX), ex("{% for a in b %}{% for c in d %}", _CTX),
      ex("{% if x %}", _CTX), ex("{{ nope }} {{ x", _CTX), ex("{{ nope }} {{ name | bad }}", _CTX),
      ex("{% for x in empty %}{{ nope }}{% endfor %}ok", _CTX),
      ex("{% for name in langs %}{{name}},{% endfor %}{{name}}", _CTX),
      ex("{%for a in langs%}{% for b in langs %}{{a|lower}}-{{ b | len }} {% endfor %}{%endfor%}", _CTX),
      ex("a } b }} {x} %} {", _CTX), ex("[{{ pad | trim | len }}][{{pad|upper}}][{{ empty | len }}]", _CTX),
      ex([("Raw", "x"), ("Subst", "n", ["len"]), ("Each", "i", "n", [("Raw", "!")])],
         {"n": ("Words", ["a", "b", "c"])}, call="render"),
      ex([("Each", "i", "n", [("Subst", "i", ["join"])])], {"n": ("Words", ["a"])}, call="render"),
      ex("{% for x in xs %}<{{ x | upper }}{{ sep }}>{% endfor %}", _TPL_BIG_CTX),
      ex("{% for a in ys %}{% for b in ys %}{{ a }}{{ b | len }}{% endfor %}|{% endfor %}", _TPL_BIG_CTX)],
     tier=2,
     types=["enum Node {\n    Raw(Str),\n    Subst(Str, List<Str>),\n    Each(Str, Str, List<Node>),\n}",
            "enum Val {\n    Word(Str),\n    Words(List<Str>),\n}"],
     variant_fields={"Raw": ["text"], "Subst": ["name", "filters"], "Each": ["item", "source", "body"],
                     "Word": ["text"], "Words": ["items"]},
     also=["fn parse_template(src: Str) -> Result<List<Node>, Str>",
           "fn render(nodes: List<Node>, ctx: Map<Str, Val>) -> Result<Str, Str>"],
     tags=["parsing", "interpreter", "recursive-enum", "result", "maps"]),

task("131-json-parse", "Parse and re-serialise JSON", "hard",
     "fn json_normalize(src: Str) -> Result<Str, Str>",
     """<<types>>Write three functions.

parse_json(src) parses one JSON value. Positions N in errors are 0-based character (code point)
indexes into src. Whitespace (space, tab, "\\n", "\\r") may appear before and after any value and
around `,` and `:`.
- `null`, `true`, `false` are read character by character: a wrong character gives <<errv:unexpected
  character at N>> at that character, the end of the text gives <<errv:unexpected end>>.
- A number is an optional `-` and decimal digits (at most 15) and gives JNum. Starting at index S:
  a `-` not followed by a digit gives <<errv:bad number at S>> (or <<errv:unexpected end>> at the end
  of the text); a leading 0 followed by another digit, or digits followed directly by `.`, `e` or `E`,
  gives <<errv:bad number at S>>. "-0" is 0.
- A string is in double quotes and gives JStr. Escapes: \\" \\\\ \\/ \\b \\f \\n \\r \\t and \\u followed by 4
  hex digits (either case), the code point itself. A backslash followed by anything else, a \\u with a
  non-hex character among its 4, or a \\u value from d800 to dfff gives <<errv:bad escape at B>>, B
  being the index of the backslash. A character below code 32 inside a string gives <<errv:control
  character at N>>. Other characters, non-ASCII included, are themselves. The end of the text inside
  a string gives <<errv:unexpected end>>.
- An array is `[` values separated by `,` `]` and gives JArr; an object is `{` members separated by
  `,` `}`, a member being a string key, `:` and a value, and gives JObj with the members in order. A
  key that already appeared in the same object gives <<errv:duplicate key K>> (K the decoded key) as
  soon as the key is read.
- Where a value, `,`, `]`, `}`, `:` or a key is expected and another character is found, the error is
  <<errv:unexpected character at N>>; if the text ends there, <<errv:unexpected end>>. A trailing
  comma is therefore an unexpected character.
- After the value only whitespace may follow, otherwise <<errv:trailing data at N>> at the first other
  character. An empty or blank text gives <<errv:unexpected end>>.
The first error met reading left to right is reported.

stringify(j) gives compact JSON with no spaces: null, true, false, the decimal number, "[a,b]" and
"{\\"k\\":v}" with members in order. Strings (keys too) are quoted with \\" for a double quote, \\\\ for a
backslash, \\n, \\r, \\t, \\b and \\f for those characters, \\u00 and two lowercase hex digits for any other
character below code 32, and every other character copied as it is (`/` is not escaped).

json_normalize(src) is stringify(parse_json(src)).""",
     [ex(' { "a" : [1, -20, true, null], "b": "x\\ny" } ', expected='{"a":[1,-20,true,null],"b":"x\\ny"}'),
      ex('[{"k": "v"}, []]', call="parse_json",
         expected=("JArr", [("JObj", [{"key": "k", "value": ("JStr", "v")}]), ("JArr", [])])),
      ex("[1, 2,]", expected=Err("unexpected character at 6")),
      ex(" \n "), ex("01"), ex("-"), ex("1.5"), ex("-0"), ex("trux"),
      ex("nulll"), ex('"abc'), ex('"a\\qb"'), ex('"\\u00e9\\u0041\\u20AC"'), ex('"\\ud800"'),
      ex('"\\u12'), ex('"a\tb"'), ex('{"a":1,"a":2}'), ex('{"a" 1}'), ex('{"a":1,}'),
      ex('["é", x]'), ex('"\\"\\\\\\/\\b\\f\\n\\r\\t\\u0001\\u001f"'),
      ex(("JObj", [{"key": 'q"', "value": ("JStr", "tab\there\\")}, {"key": "", "value": ("JArr", [])},
                   {"key": "n", "value": ("JArr", [("JNum", -5), ("JBool", False), ("JNull",)])}]), call="stringify"),
      ex(_JSON_BIG), ex(_JSON_DEEP), ex(_JSON_OBJ)],
     tier=2,
     types=["type Member {\n    key: Str\n    value: Json\n}",
            "enum Json {\n    JNull,\n    JBool(Bool),\n    JNum(Int),\n    JStr(Str),\n    JArr(List<Json>),\n"
            "    JObj(List<Member>),\n}"],
     variant_fields={"JBool": ["value"], "JNum": ["value"], "JStr": ["value"], "JArr": ["items"],
                     "JObj": ["members"]},
     also=["fn parse_json(src: Str) -> Result<Json, Str>", "fn stringify(j: Json) -> Str"],
     tags=["parsing", "recursive-enum", "records", "strings", "result"]),

task("132-calc-statements", "A line-numbered calculator language", "hard",
     "fn run_program(src: Str) -> Result<List<Int>, Str>",
     """<<types>>Write two functions.

parse_line(line) parses one line. Everything from the first `#` is a comment and is dropped. Tokens
are integers (runs of decimal digits, at most 15), names (a lowercase ASCII letter, then lowercase
letters, digits or `_`), the symbols + - * / % ( ) =, and spaces between them, which are ignored.
`let` and `print` are keywords, not names. A line is one of:
- nothing (no tokens): Blank;
- `let NAME = EXPR`: Define(name, expr);
- `print EXPR`: Show(expr);
- `NAME = EXPR`: Assign(name, expr).
EXPR uses + and - (lowest precedence), then * / %, all grouping to the left, then unary minus
(Neg, which may repeat: "--3"), then integers (Lit), names (Name) and parentheses. A binary operation
is Bin(op, left, right) with op the symbol as text. Anything else (another character, a missing
operand, an unclosed or extra parenthesis, tokens left over) gives <<errv:syntax error>>.

run_program(src) splits src into lines on "\\n" (numbered from 1) and parses every line first: the
first line that fails gives <<errv:line N: syntax error>> and nothing runs. Then the statements run
in order with an initially empty set of variables, and the result is the list of printed values:
- Define evaluates the expression, then fails with <<errv:line N: NAME already defined>> if the name
  exists, else creates it.
- Assign evaluates the expression, then fails with <<errv:line N: assignment to undefined NAME>> if
  the name does not exist, else updates it.
- Show evaluates the expression and appends the value.
Expressions evaluate the left operand before the right one. An unknown name gives <<errv:line N:
undefined NAME>>. `/` and `%` round toward zero (the remainder has the sign of the left operand), and
a zero right operand gives <<errv:line N: division by zero>>, checked after both operands are
evaluated. The first error stops the program. Inputs keep every value within -10^15 to 10^15.""",
     [ex("let x = 6\nlet y = x * (2 + 5)\nprint y - x\nx = x / 4\nprint x % 4 + -x", expected=[36, 0]),
      ex("let total = -a * 3 + b", call="parse_line",
         expected=("Define", "total", ("Bin", "+", ("Bin", "*", ("Neg", ("Name", "a")), ("Lit", 3)), ("Name", "b")))),
      ex("print 1\nprint 2 +\nprint 3", expected=Err("line 2: syntax error")),
      ex("print x"), ex("let a = 1\nlet a = 2"), ex("b = 1"), ex("let a = 0\nprint 5 / a"),
      ex("print -7 / 2\nprint -7 % 2\nprint 7 % -2\nprint 7 / -2"), ex("# hi\n\n  let x = 2 # two\nprint x*x"),
      ex("let = 3"), ex("let print = 1"), ex("x == 1"), ex("print 2 $ 3"),
      ex("print 1 2"), ex("let a = 1\nlet a = b"), ex("c = d"), ex("print --3 - -2\nprint -(2 + 3) * 2"),
      ex("", call="parse_line"), ex("  # just a comment", call="parse_line"),
      ex("print 8 - 3 - 2 * 2 % 3", call="parse_line"), ex("Print 1", call="parse_line"),
      ex("let x1_ = 5\nx1_ = x1_ * x1_\nprint x1_\nprint 9/2*2"),
      ex(_CALC_BIG), ex(_CALC_LONG), ex(_CALC_DEEP)],
     tier=2,
     types=["enum Expr {\n    Lit(Int),\n    Name(Str),\n    Neg(Expr),\n    Bin(Str, Expr, Expr),\n}",
            "enum Stmt {\n    Define(Str, Expr),\n    Assign(Str, Expr),\n    Show(Expr),\n    Blank,\n}"],
     variant_fields={"Lit": ["value"], "Name": ["name"], "Neg": ["inner"], "Bin": ["op", "left", "right"],
                     "Define": ["name", "expr"], "Assign": ["name", "expr"], "Show": ["expr"]},
     also=["fn parse_line(line: Str) -> Result<Stmt, Str>"],
     tags=["parsing", "interpreter", "recursive-enum", "result", "maps"]),

task("133-glob-match", "Glob patterns for paths", "hard",
     "fn glob_filter(pat: Str, paths: List<Str>) -> Result<List<Str>, Str>",
     """<<types>>Write three functions. Characters are Unicode code points and indexes count them from 0.

compile_glob(pat) turns a pattern into tokens, reading left to right:
- A run of two or more `*` is one Globstar; a single `*` is Star; `?` is AnyOne.
- `\\` followed by any character is Lit of that character; a `\\` at the end gives <<errv:trailing
  backslash>>.
- `[` starts a class at index I: an optional `!` right after it (negated), then the members up to the
  first `]` after that; with no such `]`, <<errv:unclosed class at I>>; with nothing between,
  <<errv:empty class at I>>. Members are read left to right: a character, `-` and a character form a
  range Span(lo, hi), any other character c is Span(c, c) (so a `-` first or last is itself). A range
  with lo after hi gives <<errv:bad range at J>>, J being the index of lo in pat. There are no escapes
  inside a class. The result is Class(negated, spans).
- Every other character is Lit of itself.
The first error met is reported.

match_tokens(toks, path) tells whether the tokens match the whole path. Lit matches that exact
character (also `/`). AnyOne matches any one character except `/`. Class matches one character
except `/` that lies in one of its spans (lo <= c <= hi by code point), or, when negated, in none of
them. Star matches any sequence of characters, possibly empty, that contains no `/`. Globstar matches
any sequence, `/` included. Patterns such as many Stars on long paths must still be fast (no
exponential backtracking).

glob_filter(pat, paths) compiles pat (errors as above) and returns the paths it matches, in their
order.""",
     [ex("src/*.drc", _PATHS, expected=["src/main.drc"]),
      ex("**/*.drc", _PATHS, expected=["src/main.drc", "src/lib/util.drc"]),
      ex("a?[!x-z]*\\*", call="compile_glob",
         expected=[("Lit", "a"), "AnyOne", ("Class", True, [{"lo": "x", "hi": "z"}]), "Star", ("Lit", "*")]),
      ex("x[z-a]", _PATHS, expected=Err("bad range at 2")),
      ex("[abc", []), ex("a[]", []), ex("[!]", []), ex("ab\\", []), ex("*[q", []),
      ex("a?b", ["a/b", "axb", "ab", "aéb"]), ex("x[!a]y", ["x/y", "xby", "xay"]), ex("*", ["a", "a/b", "", "/"]),
      ex("a***b", ["ab", "a/x/b", "a/b/"]), ex("[-a][a-][a-c-e]", ["--b", "aa-", "a-d", "-ae"]),
      ex("?.txt", ["é.txt", "ab.txt", "/.txt"]), ex("[à-ÿ]*", ["été", "ete", "ÿ"]),
      ex(["Star", ("Lit", "a")], "bba", call="match_tokens"), ex(["Globstar", ("Lit", "/")], "x/y", call="match_tokens"),
      ex("", ["", "a"]), ex("\\[x\\]\\\\", ["[x]\\", "x"]),
      ex("[]-]", ["]-]", "]", "-"]), ex("*/*", _PATHS),
      ex("*a*a*a*a*a*a*a*a*a*a*a*a*b", _GLOB_BIG_PATHS[:3]), ex("**a**a**a**a**a**a**a**a**b", _GLOB_BIG_PATHS[:3]),
      ex("dir1*/**/file?2*.[dm]*", _GLOB_BIG_PATHS)],
     tier=2,
     types=["type Span {\n    lo: Str\n    hi: Str\n}",
            "enum Tok {\n    Lit(Str),\n    AnyOne,\n    Star,\n    Globstar,\n    Class(Bool, List<Span>),\n}"],
     variant_fields={"Lit": ["ch"], "Class": ["negated", "spans"]},
     also=["fn compile_glob(pat: Str) -> Result<List<Tok>, Str>", "fn match_tokens(toks: List<Tok>, path: Str) -> Bool"],
     tags=["parsing", "dynamic-programming", "strings", "result"]),

task("134-record-query", "Query a list of records", "hard",
     "fn run_query(q: Str, rows: List<Emp>) -> Result<List<Str>, Str>",
     """<<types>>Write three functions.

parse_query(q) parses a query. Tokens, read left to right with spaces between them ignored: a string
in single quotes (any characters up to the next single quote; no escapes; a missing closing quote
gives <<errv:unclosed string>>, found before anything else is checked), a comma, an operator (one of
<= >= != < > =, the two-character ones taking precedence; a lone `!` is an operator token that is not
valid anywhere), or a word (a maximal run of characters other than space, single quote, comma, < > =
!). The grammar, every part optional but in this order:

    where COND    order by KEY, KEY, ...    limit N

COND is comparisons joined by `and` and `or`; `and` binds tighter, and both group to the left. A
comparison is FIELD OP VALUE: FIELD one of name, dept, age, salary; VALUE a word that is an integer
(an optional `-` and 1 to 15 digits), giving IntLit, or a quoted string, giving StrLit. A KEY is a
FIELD optionally followed by `asc` or `desc` (desc gives desc = <<true>>). N is 1 to 15 digits. The
result is Query(cond, order, limit), cond and limit <<none>> when absent.
Errors, for the first problem met reading left to right: a word where a FIELD is expected that is not
a field gives <<errv:unknown field X>>; once a comparison's value is read, a quoted value for age or
salary, or an integer for name or dept, gives <<errv:type mismatch for FIELD>>; anything else that
does not fit the grammar (including tokens left over) gives <<errv:syntax error>>.

row_matches(c, e) evaluates a condition on a record: Both is and, Either is or, and a comparison
compares the field with the value (numbers by value, text by code point order).

run_query(q, rows) parses q, keeps the rows that match the condition (all rows without one), sorts
them by the keys (the first key first, desc reversing that key's order; rows equal on every key keep
their input order), keeps the first N if there is a limit, and returns their names.""",
     [ex("where dept = 'eng' and age >= 30 order by salary desc", _ROWS, expected=["Cy", "Ann", "Di"]),
      ex("where age < 30 or name = 'Bo' and salary > 100 order by dept, age desc limit 2", call="parse_query",
         expected={"cond": ("Either", ("Cmp", "age", "<", ("IntLit", 30)),
                            ("Both", ("Cmp", "name", "=", ("StrLit", "Bo")), ("Cmp", "salary", ">", ("IntLit", 100)))),
                   "order": [{"field": "dept", "desc": False}, {"field": "age", "desc": True}], "limit": 2}),
      ex("where title = 'x'", _ROWS, expected=Err("unknown field title")),
      ex("", _ROWS), ex("where age = 'old'", _ROWS), ex("where name > 3", _ROWS), ex("where name = 'Al", _ROWS),
      ex("where nosuch = 'x", _ROWS), ex("order salary", _ROWS), ex("where age = 3 limit 2 order by age", _ROWS),
      ex("order by age,", _ROWS), ex("where age ! 3", _ROWS),
      ex("where foo = 1 and age = 'x'", _ROWS), ex("where age = 'x' and foo = 1", _ROWS), ex("limit 0", _ROWS),
      ex("order by name desc limit 3", _ROWS), ex("order by dept", _ROWS),
      ex("where name < 'D' or dept != 'eng' order by age, name", _ROWS),
      ex("where age>=40 or salary<=60", _ROWS), ex("where dept = 'hr' order by bogus", _ROWS),
      ex("where name = 'a b' or age = -5 limit 007", call="parse_query"),
      ex(("Cmp", "salary", ">=", ("IntLit", 100)), _ROWS[2], call="row_matches"),
      ex(("Either", ("Cmp", "dept", "=", ("StrLit", "ops")), ("Both", ("Cmp", "age", "<", ("IntLit", 0)),
                                                             ("Cmp", "name", "=", ("StrLit", "Ann")))),
         _ROWS[0], call="row_matches"),
      ex("order by dept, age desc, name", _ROWS_BIG), ex(_Q_BIG, _ROWS_BIG)],
     tier=2,
     types=["type Emp {\n    name: Str\n    dept: Str\n    age: Int\n    salary: Int\n}",
            "enum Operand {\n    IntLit(Int),\n    StrLit(Str),\n}",
            "enum Cond {\n    Cmp(Str, Str, Operand),\n    Both(Cond, Cond),\n    Either(Cond, Cond),\n}",
            "type SortKey {\n    field: Str\n    desc: Bool\n}",
            "type Query {\n    cond: Option<Cond>\n    order: List<SortKey>\n    limit: Option<Int>\n}"],
     variant_fields={"IntLit": ["value"], "StrLit": ["value"], "Cmp": ["field", "op", "operand"],
                     "Both": ["left", "right"], "Either": ["left", "right"]},
     also=["fn parse_query(q: Str) -> Result<Query, Str>", "fn row_matches(c: Cond, e: Emp) -> Bool"],
     tags=["parsing", "records", "sorting", "recursive-enum", "result"]),

task("135-unit-convert", "Add and convert quantities with units", "hard",
     "fn convert(src: Str) -> Result<Str, Str>",
     """<<types>>Write three functions.

unit_info(name) gives the unit with that name, or <<none>> for an unknown name. The units, with their
size in the smallest unit of their dimension: Length: mm 1, cm 10, m 1000, km 1000000; Mass: mg 1,
g 1000, kg 1000000; Time: s 1, min 60, h 3600, day 86400.

format_ratio(num, den) writes num / den as a fraction in lowest terms: "p" when it is a whole number,
otherwise "p/q" with q > 0, the sign (if negative) in front of p. 0 is "0". den is never 0.

convert(src) evaluates a text such as "3 km + 200 m in cm". It is split into words on spaces (runs of
spaces count as one; leading and trailing spaces are ignored). The form is a term, then any number
of `+` or `-` followed by a term, then `in` and a target unit, and nothing after it; a term is an
amount (1 to 9 decimal digits, no sign) followed by a unit. The result is the total converted to the
target unit, written as format_ratio of the value, a space and the target unit, for example "3/2 h".
Reading the words left to right, the first problem is reported: a unit word that is not a unit gives
<<errv:unknown unit X>>; a unit (the target included) whose dimension differs from the first unit's
gives <<errv:incompatible units A and B>>, A being the first unit and B this one; any other problem
(a missing or malformed amount, a missing unit, an operator other than `+`, `-` or `in`, a missing
`in` or target, words after the target) gives <<errv:syntax error>>. Inputs keep the total, in the
smallest unit, within -10^15 to 10^15.""",
     [ex("3 km + 200 m in cm", expected="320000 cm"), ex("90 min - 30 s in h", expected="179/120 h"),
      ex("kg", call="unit_info", expected={"dim": "Mass", "scale": 1000000}),
      ex("5 kg + 3 m in g", expected=Err("incompatible units kg and m")),
      ex("5 lb in kg"), ex("1 m in kg"), ex("3 km"), ex("3 km + in m"), ex("3 km in m extra"),
      ex("3 km * 2 m in m"), ex("-3 km in m"), ex("1.5 km in m"),
      ex("1 m - 2 km in m"), ex("1 s - 1 s in h"), ex("1 day in min"), ex("1 mg + 1 g in kg"),
      ex("3 lb + 2 kg in zz"), ex("3 kg + 2 zz in m"), ex("3 kg + 2 m in zz"), ex("  1  h   in  s "),
      ex(6, -4, call="format_ratio"), ex(-10, 5, call="format_ratio"),
      ex("lb", call="unit_info"), ex("min", call="unit_info"),
      ex(" + ".join(f"{i * 37 % 1000} {['mm', 'cm', 'm', 'km'][i % 4]}" for i in range(1, 400)) + " - 999999999 mm in km")],
     tier=2,
     types=["enum Dim {\n    Length,\n    Mass,\n    Time,\n}", "type UnitInfo {\n    dim: Dim\n    scale: Int\n}"],
     also=["fn unit_info(name: Str) -> Option<UnitInfo>", "fn format_ratio(num: Int, den: Int) -> Str"],
     tags=["parsing", "records", "enum", "arithmetic", "result"]),

task("136-infix-functions", "Infix expressions with functions via postfix", "hard",
     "fn calc(src: Str) -> Result<Int, Str>",
     """Write three functions.

to_rpn(src) parses an integer expression and returns it in postfix order (operands before their
operator, left to right). Tokens: integers (runs of decimal digits, at most 15), names (runs of
lowercase ASCII letters), + - * / ^ ( ) and `,`; spaces are ignored. Any other character gives
<<errv:bad character at N>> (N its 0-based index), and every character is checked before parsing
starts. Grammar, loosest first: + and - (binary, grouping left); * and / (grouping left); unary minus
(may repeat, binds looser than ^: "-2^2" is -(2^2)); ^ (grouping right: "2^3^2" is 2^(3^2), and its
right side may start with unary minus: "2^-1"); then integers, parentheses and calls
`name(arg, arg, ...)`. The functions and their argument counts: abs 1, max at least 1, min at least 1,
gcd 2, clamp 3. A name that is not a function gives <<errv:unknown function NAME>> as soon as it is
read; a call with the wrong number of arguments gives <<errv:wrong arity for NAME>> when its `)` is
read; any other problem (a name not followed by `(`, a missing operand or parenthesis, an empty text,
tokens left over) gives <<errv:syntax error>>. The first problem met reading left to right is
reported. Output tokens: an integer in plain decimal ("007" becomes "7"), the operator symbols, "neg"
for unary minus, and "name/k" for a call with k arguments.

eval_rpn(tokens) evaluates postfix tokens with a stack, left to right: an integer token (an optional
`-` and digits) is pushed; + - * / ^ pop b, then a, and push a op b; "neg" negates the top; "name/k"
(name a function above, k decimal digits) pops k values and pushes the function of them, in order:
abs, max, min, gcd (of the absolute values, gcd(0, 0) = 0) and clamp(x, lo, hi) = min(max(x, lo),
hi). Errors: too few values gives <<errv:stack underflow>>; a k not allowed for the function gives
<<errv:wrong arity for NAME>> (checked before popping); any other token gives <<errv:bad token T>>;
`/` rounds toward zero and a zero divisor gives <<errv:division by zero>>; `^` with a negative
exponent gives <<errv:negative exponent>> (0^0 is 1); any value pushed by + - * / ^ whose absolute
value exceeds 10^15, or such an integer token, gives <<errv:overflow>>. Exponents can be huge
("1^1000000000000"), so compute powers without one multiplication per unit of the exponent. At the
end the stack must hold exactly one value, else <<errv:stack has K values>>.

calc(src) is eval_rpn(to_rpn(src)).""",
     [ex("2 + 3 * max(1, 7 - 2, 4) ^ 2", expected=77),
      ex("-2^2 + abs(1 - 4)", call="to_rpn", expected=["2", "2", "^", "neg", "1", "4", "-", "abs/1", "+"]),
      ex("10 / (5 - 5)", expected=Err("division by zero")),
      ex("2 # 3"), ex("foo(1)"), ex("max()"), ex("abs 3"), ex("2 ^ 3 ^ 2"), ex("2 ^ -1"),
      ex("1 ^ 1000000000000 + (-1) ^ 999999999999"), ex("2 ^ 50"), ex("2^49 * 2 - 1"),
      ex("gcd(-12, 18) + clamp(15, 0, 10) + min(3, -4)"), ex("(1 + 2"),
      ex("foo(1 $"), ex("--3 * 2*-3"), ex("max(2, min(9, 4), 007)", call="to_rpn"),
      ex(["1", "+"], call="eval_rpn"), ex(["1", "2"], call="eval_rpn"),
      ex(["max/0"], call="eval_rpn"), ex(["3", "pow/2"], call="eval_rpn"), ex(["5", "neg", "-2", "*", "1", "2", "3", "clamp/3", "+"], call="eval_rpn"),
      ex(" + ".join(str(i) for i in range(3000))), ex("(" * 300 + "1" + " + 1)" * 300),
      ex("max(" + ", ".join(str(i * 7919 % 10007) for i in range(2000)) + ") - min(5, 3, 8)")],
     tier=2,
     also=["fn to_rpn(src: Str) -> Result<List<Str>, Str>", "fn eval_rpn(tokens: List<Str>) -> Result<Int, Str>"],
     tags=["parsing", "stack", "arithmetic", "result"]),

task("137-apply-patch", "Apply diff hunks to lines", "hard",
     "fn apply_patch(lines: List<Str>, patch: Str) -> Result<List<Str>, Str>",
     """<<types>>Write three functions.

parse_patch(patch) reads a patch. It is split on "\\n" into lines numbered from 1; if the text ends
with "\\n", the empty piece after it is not a line (so "" has no lines and no hunks). A line starting
with "@@" is a hunk header and must be exactly "@@ -A,B +C,D @@" with A, B, C, D runs of 1 to 9
decimal digits, else <<errv:line N: bad header>>; it starts Hunk(A, B, C, D, changes). Every other
line is a change of the current hunk: a first character " " gives Keep, "-" gives Drop, "+" gives
Insert, the text being the rest of the line; any other line (an empty one too) gives <<errv:line N:
bad change line>>, and a change line before the first header gives <<errv:line N: change outside
hunk>>. A hunk ends at the next line starting with "@@" or at the end; at that moment it is checked:
the number of Keep and Drop changes must be B and the number of Keep and Insert changes D, else
<<errv:hunk K: bad counts>> (K counts hunks from 1). The first problem met reading top to bottom is
reported.

apply_hunks(lines, hunks) applies the hunks in order (each hunk's counts match its changes). Hunk K
replaces the B lines starting at line A (lines numbered from 1; when B is 0, nothing is replaced and
the new lines go just before line A, so A may be one past the last line) with its Keep and Insert
texts in order. For each hunk, check in this order: A >= 1 and A + B - 1 <= the number of lines, else
<<errv:hunk K: out of range>>; A is not before the end of the previous hunk's block (A >= previous A
+ previous B), else <<errv:hunk K: overlaps previous hunk>>; C equals A plus the total of D - B over
the earlier hunks, else <<errv:hunk K: bad new start>>; the Keep and Drop texts, in order, equal
lines A, A+1, ..., else <<errv:hunk K: conflict at line L>> with L the first original line that
differs. The first failing hunk is reported.

apply_patch(lines, patch) parses the patch completely, then applies it.""",
     [ex(["a", "b", "c", "d", "e"], "@@ -2,2 +2,3 @@\n b\n-c\n+C\n+c2\n@@ -5,1 +6,1 @@\n-e\n+E\n",
         expected=["a", "b", "C", "c2", "d", "E"]),
      ex("@@ -1,1 +1,2 @@\n x\n+y\n", call="parse_patch",
         expected=[{"old_start": 1, "old_count": 1, "new_start": 1, "new_count": 2,
                    "changes": [("Keep", "x"), ("Insert", "y")]}]),
      ex(["a", "b", "c", "d", "e"], "@@ -3,1 +3,1 @@\n-x\n+y", expected=Err("hunk 1: conflict at line 3")),
      ex(["a"], "@@ -1,1 +1,1@@\n a"), ex(["a"], " a\n@@ -1,1 +1,1 @@"), ex(["a"], "@@ -1,1 +1,1 @@\n?x"),
      ex(["a"], "@@ -1,1 +1,1 @@\n\n a"), ex(["a"], "@@ -1,2 +1,1 @@\n a\n"), ex(["a"], "@@ -1,2 +1,2 @@\n a\n@@ -x"),
      ex(["a"], "@@ -1,1 +1,1 @@\n a\n\n"),
      ex(["a", "b", "c", "d", "e"], "@@ -5,2 +5,2 @@\n e\n f"), ex(["a", "b"], "@@ -0,0 +1,1 @@\n+z"),
      ex(["a", "b", "c", "d", "e"], "@@ -2,2 +2,2 @@\n b\n c\n@@ -3,1 +3,1 @@\n c"),
      ex(["a", "b", "c", "d", "e"], "@@ -2,1 +3,1 @@\n-x\n+y"),
      ex(["a", "b", "c"], "@@ -1,0 +1,1 @@\n+top\n@@ -4,0 +5,2 @@\n+x\n+y"),
      ex(["a", "b", "c", "d", "e"], "@@ -1,5 +1,0 @@\n-a\n-b\n-c\n-d\n-e"), ex(["a", "b"], ""), ex([], "@@ -1,0 +1,1 @@\n+only"),
      ex(["a", "b", "c"], "@@ -1,1 +1,1 @@\n-x\n+y\n@@ -9,1 +9,1 @@\n z"),
      ex(["x", " x", ""], "@@ -1,3 +1,3 @@\n-x\n+X\n  x\n \n@@ -4,0 +4,1 @@\n+ end "),
      ex(["p", "q", "r"], [{"old_start": 2, "old_count": 0, "new_start": 2, "new_count": 1, "changes": [("Insert", "n")]},
                           {"old_start": 2, "old_count": 1, "new_start": 3, "new_count": 0, "changes": [("Drop", "q")]}],
         call="apply_hunks"),
      ex(["p", "q", "r"], [{"old_start": 1, "old_count": 1, "new_start": 1, "new_count": 1, "changes": [("Keep", "p")]},
                           {"old_start": 1, "old_count": 1, "new_start": 1, "new_count": 1, "changes": [("Keep", "p")]}],
         call="apply_hunks"),
      ex([f"line {i}" for i in range(1, 4001)],
         "".join(f"@@ -{k * 10 + 1},2 +{k * 10 + 1 + k},3 @@\n-line {k * 10 + 1}\n+LINE {k * 10 + 1}\n line {k * 10 + 2}\n+added {k}\n"
                 for k in range(400))),
      ex([f"line {i}" for i in range(1, 4001)],
         "".join(f"@@ -{k * 10 + 1},1 +{k * 10 + 1},1 @@\n-line {k * 10 + 1 if k != 377 else 0}\n+new\n" for k in range(400)))],
     tier=2,
     types=["enum Change {\n    Keep(Str),\n    Drop(Str),\n    Insert(Str),\n}",
            "type Hunk {\n    old_start: Int\n    old_count: Int\n    new_start: Int\n    new_count: Int\n    changes: List<Change>\n}"],
     variant_fields={"Keep": ["text"], "Drop": ["text"], "Insert": ["text"]},
     also=["fn parse_patch(patch: Str) -> Result<List<Hunk>, Str>",
           "fn apply_hunks(lines: List<Str>, hunks: List<Hunk>) -> Result<List<Str>, Str>"],
     tags=["parsing", "records", "enum", "lists", "result"]),

task("138-date-arithmetic", "Calendar date arithmetic", "hard",
     "fn date_calc(expr: Str) -> Result<Str, Str>",
     """<<types>>Write five functions. Dates use the proleptic Gregorian calendar (a leap year is divisible by 4,
except years divisible by 100 that are not divisible by 400) and range from 0001-01-01 to 9999-12-31.

parse_date(s) reads "YYYY-MM-DD": exactly 10 characters, digits except `-` at positions 4 and 7, else
<<errv:bad format: S>>; then a year of 0 gives <<errv:bad year: S>>, a month outside 1 to 12
<<errv:bad month: S>>, and a day outside the month <<errv:bad day: S>> (S is the text as given).

add_days(d, n) is the date n days later (n may be negative). add_months(d, n) moves n months (n may
be negative) and, if the day does not exist in the new month, uses that month's last day (2024-01-31
plus 1 month is 2024-02-29). Both give <<errv:out of range>> if the result is outside the range.
days_between(a, b) is the number of days from a to b (negative when b is earlier).

date_calc(expr) evaluates a date expression. It is split into words on spaces (runs of spaces count
as one). The first word is a date; then any number of steps, each `+` or `-`, an amount (1 to 7
decimal digits) and a unit: day or days, week or weeks (7 days), month or months, year or years (12
months). Steps apply left to right, each to the result of the one before. Instead of a step, the
last item may be `-` followed by a date, and then the result is "N days", N being the number of days
from that date to the date computed so far (so "2024-03-01 - 2024-02-01" is "29 days"); otherwise
the result is the final date written "YYYY-MM-DD" with leading zeros. After a `-`, a word made only of
digits is an amount and any other word is read as a date.
Errors, for the first problem met reading left to right: the errors of parse_date for a date word;
<<errv:bad unit X>> for a unit word that is not a unit; <<errv:out of range>> for a step that leaves
the range; <<errv:syntax error>> for anything else (an empty text, an operator that is not `+` or `-`,
a missing amount or unit, an amount of more than 7 digits, a date after `+`, any word after a
subtracted date, checked after that date is read).""",
     [ex("2024-01-31 + 1 month", expected="2024-02-29"), ex("2024-03-01 - 2023-03-01", expected="366 days"),
      ex({"year": 2023, "month": 1, "day": 31}, 1, call="add_months", expected={"year": 2023, "month": 2, "day": 28}),
      ex("2023-02-29 + 1 day", expected=Err("bad day: 2023-02-29")),
      ex("2024-1-05", call="parse_date"), ex("0000-01-01", call="parse_date"), ex("2024-13-01", call="parse_date"),
      ex("1900-02-29", call="parse_date"), ex("2000-02-29 + 1 year + 4 years"),
      ex("2024-01-31 + 1 month + 1 month"),
      ex("2024-01-31 + 2 months - 1 week"), ex("9999-12-31 + 1 day"),
      ex("9999-12-15 + 1 month"), ex("2024-01-01 +"),
      ex("2024-01-01 + 1 fortnight"), ex("2024-01-01 - 2024-01-02 + 1 day"), 
      ex("2024-01-01 - 2024-01-31"), ex("2024-02-30 + 1 fortnight"),
      ex("2024-01-01 + 1 fortnight - 2024-13-01"), ex("2024-01-01 - 2024-13-01 + 5 days"), 
      ex("0001-01-01 + 3652058 days"),
      ex({"year": 1, "month": 1, "day": 1}, {"year": 9999, "month": 12, "day": 31}, call="days_between"),
      ex({"year": 2024, "month": 2, "day": 28}, -366, call="add_days"),
      ex("1970-01-01 + 1000000 days - 1 month + 9999999 days"), ex("1600-02-29 + 400 years - 146097 days")],
     tier=2,
     types=["type Date {\n    year: Int\n    month: Int\n    day: Int\n}"],
     also=["fn parse_date(s: Str) -> Result<Date, Str>", "fn add_days(d: Date, n: Int) -> Result<Date, Str>",
           "fn add_months(d: Date, n: Int) -> Result<Date, Str>", "fn days_between(a: Date, b: Date) -> Int"],
     tags=["parsing", "records", "calendar", "result"]),

task("139-bank-ledger", "A bank ledger with overdraft limits", "hard",
     "fn run_ledger(ops: List<Str>) -> Report",
     """<<types>>Write three functions. Money is in integer cents.

parse_amount(s) reads an amount: 1 to 9 decimal digits, optionally followed by `.` and exactly 2
digits, giving cents ("12" is 1200, "0.07" is 7). Anything else gives <<errv:bad amount S>>.

apply_op(bank, op) applies one operation to the accounts (a map from name to Account) and returns
the new map; on an error the caller's map is unchanged. op is split into words on spaces (runs of
spaces count as one). The operations:
- `open NAME LIMIT`: a new account with balance 0 and overdraft limit LIMIT (an amount, 0 allowed);
- `deposit NAME AMOUNT`, `withdraw NAME AMOUNT`;
- `transfer FROM TO AMOUNT`: withdraw from FROM and deposit to TO;
- `close NAME`: remove the account; its balance must be 0.
A withdrawal (also the one in a transfer) may take the balance down to minus the limit, not below.
Checks, in this order: an unknown verb or a wrong number of words gives <<errv:bad command>>; then
the amount must parse (else <<errv:bad amount S>>) and, except for open, must not be 0 (else
<<errv:bad amount S>>); then `open` of an existing name gives <<errv:account exists NAME>>, and the
other operations need their accounts, FROM before TO (else <<errv:unknown account NAME>>); a transfer
to the same account gives <<errv:same account>>; a withdrawal below the limit gives
<<errv:insufficient funds NAME>>; closing an account whose balance is not 0 gives <<errv:balance not
zero NAME>>. A closed name can be opened again as a new account.

run_ledger(ops) starts with no accounts and applies the operations in order. results has one entry
per operation: "ok", or "error: " followed by the message (a failed operation changes nothing).
balances has "NAME BALANCE" for every open account at the end, sorted by name (code point order),
BALANCE being the cents written with a `-` when negative, the whole units, `.` and two digits
("-40.50", "0.00", "12.05").""",
     [ex(["open ann 50.00", "open bob 0", "deposit ann 20", "transfer ann bob 60.50", "withdraw bob 61", "close ann"],
         expected={"results": ["ok", "ok", "ok", "ok", "error: insufficient funds bob", "error: balance not zero ann"],
                   "balances": ["ann -40.50", "bob 60.50"]}),
      ex("12.5", call="parse_amount", expected=Err("bad amount 12.5")),
      ex({}, "deposit zed 5", call="apply_op", expected=Err("unknown account zed")),
      ex("0.07", call="parse_amount"), ex("100", call="parse_amount"), ex("1.", call="parse_amount"),
      ex(".50", call="parse_amount"), ex("-1", call="parse_amount"), ex("1234567890", call="parse_amount"),
      ex("999999999.99", call="parse_amount"),
      ex(["", "pay ann 5", "open ann", "close ann now", "open ann 1.234", "deposit ann 0.00", "open ann 0", "open ann 5",
          "deposit ann 0", "withdraw ann 0.01", "close ann", "close ann", "deposit ann 1"]),
      ex(["open a 10", "open b 0", "transfer x y 0", "transfer a a 5", "transfer a nobody 5", "transfer nobody a 1",
          "transfer nobody a 1x", "withdraw a 10", "withdraw a 0.01", "deposit  a   10.00 ", "close a", "open a 1", "deposit a 2",
          "transfer a b 3.00", "transfer a b 0.01"]),
      ex({"x": {"balance": 500, "limit": 0}, "y": {"balance": -200, "limit": 300}}, "transfer x y 5.00", call="apply_op"),
      ex({"x": {"balance": 500, "limit": 0}}, "withdraw x 5.01", call="apply_op"),
      ex({"x": {"balance": 0, "limit": 0}}, "close x", call="apply_op"), ex([]),
      ex(["open Zed 0", "open amy 0", "open Amy 0", "open _x 0", "deposit amy 0.05", "withdraw Zed 0.05"]),
      ex(
         [f"open u{i} {i}.00" for i in range(60)] +
         [(lambda r: [f"deposit u{r[0] % 60} {r[1] % 500}.{r[2] % 100:02d}", f"withdraw u{r[0] % 60} {r[1] % 90}",
                      f"transfer u{r[0] % 60} u{r[2] % 60} {r[1] % 70}.5{r[0] % 10}", f"close u{r[1] % 60}",
                      f"open u{r[2] % 60} {r[0] % 9}"][r[0] % 5])(_lcg(k + 1, 3, 100000)) for k in range(2500)])],
     tier=2,
     types=["type Account {\n    balance: Int\n    limit: Int\n}", "type Report {\n    results: List<Str>\n    balances: List<Str>\n}"],
     also=["fn parse_amount(s: Str) -> Result<Int, Str>",
           "fn apply_op(bank: Map<Str, Account>, op: Str) -> Result<Map<Str, Account>, Str>"],
     tags=["simulation", "records", "maps", "result", "money"]),

task("140-spreadsheet-eval", "Evaluate a spreadsheet with formulas", "hard",
     "fn eval_sheet(cells: Map<Str, Str>) -> Map<Str, Str>",
     """<<types>>Write three functions. A cell name is a column letter A to Z and a row number 1 to 99 without
leading zeros, such as "B7" or "Z99".

parse_formula(src) parses the text of a formula (after its `=`). Tokens: + - * / ( ) `:`, runs of
uppercase letters and digits (a cell name, the word SUM, or an integer of 1 to 15 digits), and spaces,
which are ignored. Grammar: + and - (grouping left), then * and / (grouping left), then unary minus
(Neg), then integers (Num), cell names (Ref), `SUM(X:Y)` with two cell names (Sum(X, Y)) and
parentheses; a binary operation is Bin(op, left, right). Anything else gives <<errv:syntax error>>.

refs_of(f) lists the cells f uses: every Ref, and every cell of each Sum's rectangle (its corners may
be given in any order: "SUM(B2:A1)" covers A1, A2, B1, B2), without repeats, sorted by column and
then by row number ("A2" before "A10" before "B1").

eval_sheet(cells) gives the display text of every cell in cells (whose keys are valid cell names):
- A content starting with `=` is a formula, parsed from the rest; a parse error shows "#PARSE".
  Any other content must be an integer (an optional `-` and 1 to 15 digits) and shows its value in
  plain decimal ("007" shows "7", "-0" shows "0"), otherwise "#PARSE".
- A cell that is on a cycle of references, or that refers directly or through other cells to a cell
  on a cycle, shows "#CYCLE". A cell missing from cells has the value 0 and refers to nothing.
- Every other formula is evaluated: the left operand before the right one, a Sum adding its cells in
  refs_of order. Using a cell that shows an error makes the formula show that same error, the first
  one met; `/` rounds toward zero and a zero divisor (checked after both operands) shows "#DIV0".
Inputs keep every value within -10^15 to 10^15. Chains of references can be long.""",
     [ex({"A1": "5", "A2": "=A1 * 2", "B1": "=SUM(A1:A2) - C9", "C1": "=A1 / (A2 - 10)"},
         expected={"A1": "5", "A2": "10", "B1": "15", "C1": "#DIV0"}),
      ex("-A1 + SUM(B2:A1) * 3", call="parse_formula",
         expected=("Bin", "+", ("Neg", ("Ref", "A1")), ("Bin", "*", ("Sum", "B2", "A1"), ("Num", 3)))),
      ex({"A1": "=B1", "B1": "=A1 + 1", "C1": "=A1", "D1": "7"},
         expected={"A1": "#CYCLE", "B1": "#CYCLE", "C1": "#CYCLE", "D1": "7"}),
      ex(("Bin", "+", ("Sum", "B2", "A1"), ("Bin", "*", ("Ref", "A10"), ("Ref", "A2"))), call="refs_of"),
      ex({"A1": "abc", "A2": "=1 +", "A3": "=A0", "A4": "=Z100", "A5": "=SUM(A1)", "A6": "=sum(A1:A2)", "A7": "1.5",
          "A8": "=AA1", "A9": "=A01", "B1": "=A1 + 1", "B2": "-", "B3": "", "B4": "= 2 * (3 + 4) "}),
      ex({"A1": "=Q5 + 1", "B1": "=B1", "C1": "=SUM(C1:D2)", "D1": "=-7 / 2", "D2": "=0 - 7 / 2 * 2", "E1": "007", "E2": "-0"}),
      ex({"A1": "=1 / 0", "A2": "abc", "B1": "=A1 + A2", "B2": "=A2 + A1", "B3": "=SUM(A1:A2)", "C1": "=1/0 + D1",
          "D1": "=D1", "C2": "=B1 * 0 + C3", "C3": "5"}),
      ex({"A1": "=A2", "A2": "=A3", "A3": "=A1", "B1": "=A1 / 0", "B2": "=B3 / B3", "B3": "=0 * B2"}),
      ex("", call="parse_formula"), ex("SUM(A1:B2", call="parse_formula"), ex("A1 A2", call="parse_formula"),
      ex("2 $ 3", call="parse_formula"), ex("--(1 - 2) / SUM( Z99 : A1 )", call="parse_formula"),
      ex(("Neg", ("Num", 4)), call="refs_of"),
      ex({f"{chr(65 + c)}{r}": ("1" if (c, r) == (0, 1) else f"={chr(65 + (c if r > 1 else c - 1))}{r - 1 if r > 1 else 99} + 1")
          for c in range(26) for r in range(1, 31) if c * 30 + r <= 780}),
      ex(dict([(f"{chr(65 + c)}{r}", str((c * 7 + r * 3) % 50 - 20)) for c in range(26) for r in range(1, 51)]
              + [("Z99", "=SUM(A1:Z50) + SUM(Z50:A1)"), ("Y99", "=Z99 / (A1 - A1)"), ("X99", "=SUM(A51:Z98)")])),
      ex(dict([(f"M{r}", f"=M{r + 1} + 1") for r in range(1, 99)] + [("M99", "=M1"), ("N1", "=M50"), ("N2", "4")]))],
     tier=2,
     types=["enum Formula {\n    Num(Int),\n    Ref(Str),\n    Sum(Str, Str),\n    Neg(Formula),\n    Bin(Str, Formula, Formula),\n}"],
     variant_fields={"Num": ["value"], "Ref": ["cell"], "Sum": ["first", "last"], "Neg": ["inner"], "Bin": ["op", "left", "right"]},
     also=["fn parse_formula(src: Str) -> Result<Formula, Str>", "fn refs_of(f: Formula) -> List<Str>"],
     tags=["parsing", "graphs", "topological-sort", "recursive-enum", "maps"]),

task("141-cart-pricing", "Price a shopping cart with coupons and tax", "hard",
     "fn price_cart(catalog: List<Product>, cart: List<Str>, coupons: List<Coupon>, codes: List<Str>, rates: Map<Str, Int>) -> Result<Receipt, Str>",
     """<<types>>Write three functions. Money is in integer cents.

format_cents(c) writes cents as an optional `-`, the whole units, `.` and two digits: 1999 is
"19.99", -5 is "-0.05", 0 is "0.00".

parse_cart(catalog, cart) reads the cart lines (numbered from 1). Each line must be exactly two words
(separated by one or more spaces): a SKU and a quantity of 1 to 4 decimal digits that is not 0, else
<<errv:line N: bad line>>; a SKU that is not in the catalog gives <<errv:line N: unknown sku X>>. The
first bad line is reported. The result maps each SKU to its total quantity (a SKU may appear on
several lines).

price_cart(catalog, cart, coupons, codes, rates) prices the cart:
1. Read the cart as parse_cart does (its errors come first). The subtotal is the sum over SKUs of
   price * quantity.
2. Apply the coupon codes in order. A code not among coupons gives <<errv:unknown coupon X>>; a code
   used earlier in codes gives <<errv:duplicate coupon X>>; an AmountOff whose min_subtotal is above
   the subtotal gives <<errv:coupon X needs a subtotal of M>> (M written by format_cents). The checks
   run in that order, code by code. If coupons holds a code twice, the first one counts.
3. For each SKU, in the order of its first cart line: amount = price * quantity; the line discount is
   amount * p / 100 rounded down, p being the largest percent of the applied PercentOff coupons whose
   category is the product's category or "" (all categories), or 0 if none applies (percentages do not
   add up). The line tax is (amount - line discount) * rate / 10000 rounded half up (rounded down after
   adding 5000 before the division), rate being rates[category] in basis points, or 0 if absent. The
   receipt line is "SKU xQTY AMOUNT", followed by " (-DISCOUNT)" when the line discount is above 0,
   with amounts written by format_cents, for example "A1 x6 15.00 (-1.50)".
4. The applied AmountOff amounts are added together and capped at the subtotal minus the line
   discounts; they do not change the tax.
5. discount is the line discounts plus the capped amount; tax is the sum of the line taxes; total is
   subtotal - discount + tax.
Prices, quantities and rates are not negative; percents are 1 to 100.""",
     [ex(_CAT := [{"sku": "A1", "price": 250, "category": "food"}, {"sku": "B2", "price": 1999, "category": "tech"},
                  {"sku": "C3", "price": 500, "category": "book"}, {"sku": "D4", "price": 5, "category": "toy"}],
         ["A1 4", "B2 1", "A1 2"], _CPN := [{"code": "FOOD10", "deal": ("PercentOff", 10, "food")},
                                           {"code": "ALL5", "deal": ("PercentOff", 5, "")},
                                           {"code": "TENOFF", "deal": ("AmountOff", 1000, 5000)},
                                           {"code": "BIG", "deal": ("AmountOff", 100000, 0)},
                                           {"code": "ALL5", "deal": ("PercentOff", 50, "")}],
         ["FOOD10", "ALL5"], _RATES := {"food": 700, "tech": 2000, "toy": 1000},
         expected={"lines": ["A1 x6 15.00 (-1.50)", "B2 x1 19.99 (-0.99)"], "subtotal": 3499, "discount": 249, "tax": 475,
                   "total": 3725}),
      ex(-5, call="format_cents", expected="-0.05"),
      ex(_CAT, ["C3 2", "A1 1", "C3  3"], call="parse_cart", expected={"C3": 5, "A1": 1}),
      ex(_CAT, ["A1 1", "A1"], _CPN, [], _RATES, expected=Err("line 2: bad line")),
      ex(_CAT, ["A1 0"], _CPN, [], _RATES), ex(_CAT, ["ZZ 1", "A1 x"], _CPN, [], _RATES), ex(_CAT, ["A1 12345"], _CPN, [], _RATES),
      ex(_CAT, ["A1 1 2"], _CPN, ["NOPE"], _RATES), ex(_CAT, ["A1 1"], _CPN, ["NOPE", "FOOD10"], _RATES),
      ex(_CAT, ["A1 1"], _CPN, ["FOOD10", "BIG", "FOOD10"], _RATES), ex(_CAT, ["B2 2"], _CPN, ["TENOFF"], _RATES),
      ex(_CAT, ["B2 3"], _CPN, ["TENOFF", "ALL5"], _RATES), ex(_CAT, ["A1 3", "C3 1"], _CPN, ["BIG", "FOOD10"], _RATES),
      ex(_CAT, [], _CPN, [], _RATES), ex(_CAT, [], _CPN, ["TENOFF"], _RATES), ex(_CAT, [], _CPN, ["BIG"], _RATES),
      ex(_CAT, ["D4 1", "D4 2", "C3 1"], _CPN, [], _RATES), ex(_CAT, ["D4 3", "A1 1"], _CPN, ["ALL5", "TENOFF"], {}),
      ex(123456, call="format_cents"), ex(0, call="format_cents"), ex(-100, call="format_cents"),
      ex(_CAT, [], call="parse_cart"),
      ex([{"sku": f"S{i}", "price": 100 + i * 37 % 900, "category": ["a", "b", "c", "d"][i % 4]} for i in range(300)],
         [f"S{(k * 7919) % 300} {1 + k % 9}" for k in range(2000)],
         [{"code": "A20", "deal": ("PercentOff", 20, "a")}, {"code": "ALL3", "deal": ("PercentOff", 3, "")},
          {"code": "OFF", "deal": ("AmountOff", 12345, 100000)}],
         ["ALL3", "OFF", "A20"], {"a": 825, "b": 1300, "c": 0})],
     tier=2,
     types=["type Product {\n    sku: Str\n    price: Int\n    category: Str\n}",
            "enum Deal {\n    PercentOff(Int, Str),\n    AmountOff(Int, Int),\n}",
            "type Coupon {\n    code: Str\n    deal: Deal\n}",
            "type Receipt {\n    lines: List<Str>\n    subtotal: Int\n    discount: Int\n    tax: Int\n    total: Int\n}"],
     variant_fields={"PercentOff": ["percent", "category"], "AmountOff": ["amount", "min_subtotal"]},
     also=["fn format_cents(c: Int) -> Str", "fn parse_cart(catalog: List<Product>, cart: List<Str>) -> Result<Map<Str, Int>, Str>"],
     tags=["records", "enum", "maps", "money", "result"]),
]
