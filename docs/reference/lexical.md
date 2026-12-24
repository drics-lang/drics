# 1. Lexical structure

*The Drics Reference, v0.2, with [lex.ident.underscore] and [lex.punct] revised and [lex.hole] added
for v0.8, and [lex.source], [lex.keyword], [lex.keyword.not-reserved], [lex.keyword.predeclared],
[lex.punct] and [lex.punct.rejected] revised for 0.9.x, checked against `target/release/drics` 0.9.3.
Ground truth: `src/lexer.rs`, and `nl_before`, `bracketed` and
`statements` in `src/parser.rs` for line breaks.*

## 1.1 Source text

[lex.source]
A Drics source file is UTF-8 text. Since 0.9.0, one file is one module, and a program is an entry
file with every module it imports ([mod.file]); a file with no `import` and no `drics.toml` above it is
a program of one module, as before.

[lex.whitespace]
Any Unicode whitespace character separates tokens and is otherwise ignored by the lexer, which emits no
newline token. The parser looks at line breaks between tokens in exactly the places listed in
[lex.newline] and [stmt.return].

[lex.newline]
Outside brackets ([lex.newline.brackets]), a `-`, `(` or `[` that is the first token after a line break
does not continue the expression before it: it is not a binary minus, a call or an index, so the
expression ends and the token begins the next statement (or, in a `match`, the next arm). `let b = a`
followed by a line `-1` is two statements. This is checked at a binary `-`, at a call `(` after a name
or any other expression, and at an index `[`.

```drics
fn main() uses Io {
    let a = 5
    let b = a
    -1 // warning: W004
    let xs = [10, 20]
    print(xs[1])
    print(b)
}
```

`let b = a` and `-1` are two statements (W004: the `-1` is thrown away), and inside `(...)` the
`[1]` on its own line is the index `xs[1]`, so the program prints `20` and then `5`.

[lex.newline.brackets]
Inside `(...)` (call arguments, parenthesized expressions), `[...]` (list literals, index expressions)
and struct literals `Name { ... }`, line breaks are ignored. A block `{ ... }` or the arms of a `match`
inside them restore [lex.newline] for their own statements, so a function literal's body in a call
argument follows the line rule.

[lex.whitespace.continuation]
Every other token continues the expression across a line break. A line that starts with `.`, `?`, `+`,
`*`, `/`, `%`, a comparison, `and` or `or` continues the line before it: `let n = a` followed by a line
`.len()` is `a.len()`, and `let m = 1` followed by a line `+ 2` is `1 + 2`. A line break never ends an
expression that cannot end there, such as one ending in a binary operator or a comma.

## 1.2 Comments

[lex.comment]
`//` starts a comment that runs to the end of the line. There are no block comments and no doc comments.

## 1.3 Identifiers

[lex.ident]
An identifier starts with a Unicode alphabetic character or `_`, and continues with Unicode
alphanumeric characters or `_`. Identifiers are case-sensitive. `café` and `_x` are identifiers.

```drics
fn main() uses Io {
    let café = 4
    let _x = 5
    let Café = 6
    print(café + _x + Café) // output: 15
}
```

[lex.ident.case]
The case of the first character matters in three places: `Name {` starts a struct literal only when
`Name` starts with an uppercase letter ([expr.struct]); in a pattern, a name that starts with an
uppercase letter is a variant pattern and any other name is a binding ([expr.match.pattern]); and in a
`uses` list, a name that starts with a lowercase letter is an effect variable ([effects.var]).

[lex.ident.underscore]
`_` on its own is an ordinary identifier token. In a pattern it is the wildcard, and after `let` it is
a name (`let _ = 3` binds a variable named `_`). Since v0.8, `_` where an expression is expected is a
typed hole ([expr.hole]), not a use of that variable.

## 1.4 Keywords

[lex.keyword]
These 26 words are keywords and cannot be used as identifiers:
`and`, `break`, `continue`, `else`, `ensures`, `enum`, `expect`, `false`, `fn`, `for`, `if`, `import`,
`in`, `let`, `match`, `mut`, `not`, `or`, `pub`, `requires`, `return`, `test`, `true`, `type`, `uses`,
`while`. `import` and `pub` are keywords since 0.9.0 ([mod.import], [mod.pub]).

```drics
fn main() {
    let fn = 2 // error: P001
}
```

[lex.keyword.not-reserved]
`loop` and `const` are not keywords; they lex as identifiers (`loop` gets P009). `as` is an identifier
too, special only right after the module path of an `import` line ([mod.import.name]), so `as` can
still name a variable. `Fn` is an
identifier that names function types ([types.fn]) and cannot be the name of a declared type
([types.record.redefine]).

```drics
fn main() uses Io {
    let loop = 1
    let as = 2
    let const = 3
    print(loop + as + const) // output: 6
}
```

[lex.keyword.predeclared]
`Ok`, `Err`, `Some`, `Map`, `Heap`, `big` and `from_code` are built-in functions ([builtins.ctor],
[builtins.fn.map], [builtins.fn.heap], [builtins.fn.big], [builtins.fn.from_code]), and so are the
other names of 7.2; since 0.9.2 a user function may shadow any of them except the constructors `Ok`,
`Err`, `Some`, `Map` and `Heap` ([fn.decl.unique]). `None` is a built-in value ([expr.none]), `result` names the return value in
`ensures` and cannot be declared ([fn.ensures.result], [stmt.result-reserved]), and `main` is the entry
point ([fn.main]). They are identifiers, not keywords.

## 1.5 Literals

[lex.int]
An integer literal is a sequence of ASCII digits and `_`, starting with a digit. Underscores are
ignored (`1_000_000` is one million; `1__0` and `1_` are also accepted). There are no hexadecimal,
octal, binary or exponent forms, and no suffixes.

[lex.int.range]
An integer literal must fit in a 64-bit signed integer. A literal greater than 9223372036854775807 is
error L001. A literal is never negative; `-5` is the negation operator applied to `5`
([expr.unary.neg]), so the minimum Int, -9223372036854775808, cannot be written as a literal
(write `-9223372036854775807 - 1`).

```drics
fn main() uses Io {
    print(-9223372036854775807 - 1) // output: -9223372036854775808
    print(1__0 + 1_)                // output: 11
}
```

```drics
fn main() {
    let big = 9223372036854775808 // error: L001
}
```

[lex.float]
A float literal is an integer part, a `.`, and at least one digit, each part allowing `_`, as in
`3.14` or `1_000.5`. `1.` and `.5` are not float literals, and there is no exponent: since 0.9.9, a
number followed directly by `e` or `E`, an optional sign and a digit (`1.5e3`, `1e-3`) is error L009,
whose fix writes the value without the exponent (`write 1500.0`); before, `1.5e3` lexed as `1.5`
followed by the identifier `e3`. `2.abs()` lexes as `2`, `.`, `abs`.

```drics
fn main() uses Io {
    print(1_000.5 + 0.25) // output: 1000.75
}
```

```drics
fn main() {
    let k = 1.5e3 // error: L009
}
```

[lex.bool]
`true` and `false` are the Bool literals.

```drics
fn main() uses Io {
    print(true and not false) // output: true
}
```

[lex.unit]
`()` is the `Unit` value, written as the empty tuple (since 0.3; until then `()` was P001). Unit
values also come from expressions that produce no value ([types.unit]).

```drics
fn main() uses Io {
    let x: Unit = ()
    print(x == ()) // output: true
    print(x)       // output: ()
}
```

## 1.6 String literals

[lex.str]
A string literal is delimited by `"`. It may span lines; the newline characters become part of the
string. A string with no closing `"` before the end of the file is error L002.

[lex.str.escape]
The escapes are `\n` (newline), `\r` (carriage return, U+000D; since 0.9.9), `\t` (tab), `\"`, `\\`,
`\$`, `\{` and `\}`. Any other character after `\` is error L003, whose fix lists these escapes. `\$` gives `$` and is needed only to write `${` as text; `\{` and `\}` are
kept from v0.2 and give `{` and `}`.

```drics
fn main() uses Io {
    print("a\$\{\}\\\"b") // output: a${}\"b
}
```

```drics
fn main() {
    let s = "a\qb" // error: L003
}
```

[lex.str.interp]
`${` in a string starts an interpolation: the text up to the matching `}` is parsed as an expression
([expr.str.interp]). Nested `{` and `}` inside the interpolation are counted, so `"${ {1} }"` is valid.
(Changed in v0.3: v0.2 used `{expr}`.)

[lex.str.brace]
A `{` or `}` that is not part of `${...}` is an ordinary character, as is a `$` not followed by `{`:
`"{[()]}"` and `"$5"` need no escapes. (Changed in v0.3: v0.2 made a lone `}` error L006, which is
now retired and never reported.)

[lex.str.interp.nested]
Since 0.9.15 an interpolation may contain string literals, which may hold escapes, `{` and `}`, and
interpolations of their own, to any depth (the expressions are limited to 1000 levels, P012,
[syntax.nesting]). Inside the interpolation a `"` starts such a nested string, which must end, with
its own `"`, before the end of its line (write `\n` for a newline in it). Until 0.9.14 a string
literal there was error L004, which is retired and never reported, and the code is not reused.

```drics
fn f(s: Str) -> Str {
    s
}

fn main() uses Io {
    let xs = ["a", "b"]
    print("${"x"}")                         // output: x
    print("${xs.join(", ")}")               // output: a, b
    print("${f("}")} ${f("in ${f("a")}")}") // output: } in a
}
```

[lex.str.interp.unterminated]
If an interpolation is not closed before the end of the file, or before a `"` that ends the string,
the error is L002 ("unterminated `${` in string"): `"${1"` reports L002. A `"` inside the
interpolation starts a nested string only when that string closes on the same line
([lex.str.interp.nested]); otherwise it ends the outer string, and its `${` is unclosed (L002). (Fixed
in v0.3: see [errata](index.md#errata), E5; nested strings since 0.9.15.)

[lex.str.interp.empty]
An interpolation that is empty or only whitespace, such as `"${}"`, is error L005.

[lex.str.old-interp]
When a string's text contains `{name}`, or `{name.field}` and so on, where `name` is a variable in
scope and there is no `$` before the `{`, the checker gives warning W005: the `$` was probably
forgotten. The text is still kept as it is.

## 1.7 Operators and punctuation

[lex.punct]
The tokens are `(` `)` `{` `}` `[` `]` `,` `:` `;` `.` `->` `=>` `?` `+` `-` `*` `/` `%` `=` `==`
`!=` `<` `<=` `>` `>=`, `|` (for `|` patterns, since 0.4), `+=` `-=` `*=` `/=` (compound assignment,
[stmt.assign.compound]), and, since v0.8, the hole token `?name` ([lex.hole]). Two-character tokens are
matched before one-character tokens.

[lex.hole]
Since v0.8, a `?` immediately followed by a letter or `_` starts a **hole token**: the `?` and the
longest run of letters, digits and `_` after it form one token `?name`, with no space allowed between
them. The name is for the writer's own reference and need not be declared anywhere. Any other `?`,
including one followed by a space, `.`, `)` or a line break, is the `?` operator ([expr.try]), so
`parse(s)?` and `x?.len()` are unchanged. The rule does not look at the token before the `?`:
`let x = f()?name` is the statement `let x = f()` followed by the hole statement `?name`
([stmt.separator]), not `f()?` followed by `name`. A line that starts with a `?` followed by a space
still continues the line above ([lex.whitespace.continuation]); a line that starts with `?name` is a
new statement, a hole.

```drics
fn f(o: Option<Int>) -> Option<Int> {
    let x = o? // the `?` operator
    Some(x + 1)
}

fn main() uses Io {
    print(f(Some(1))) // output: Some(2)
}
```

[lex.punct.rejected]
`&&`, `||` and `!` (when not followed by `=`) are error L007, each with a fix and a machine-applicable
edit: `&&` becomes `and` (edit `and-operator`), `||` becomes `or` (`or-operator`), and, since 0.9.0,
`!x` becomes `not x` (`not-operator`; the fix is "replace `!x` with `not x`", and the edit adds a space
before `not` after a letter, digit or `_`, and after it unless whitespace follows), so
`expect !bal("")` becomes `expect not bal("")` ([expr.logic], [diag.edit.ids]). Lexing stops at the
first L007, so `drics fix` fixes one per round ([tool.fix.rounds]).

```drics
fn both(a: Bool, b: Bool) -> Bool {
    a && b // error: L007
}
```

[lex.punct.unknown]
Any other character outside a string or comment, such as `&`, `$`, `@` or `#`, is error L008. (`|` is
a token since 0.4, for `|` patterns ([lex.punct]); where an expression is expected it is P001.)

```drics
fn main() {
    let a = 1 & 2 // error: L008
}
```

[lex.error.first]
Lexing stops at the first error, so a file reports at most one L-code, and no parse or check
diagnostics are reported after it.

```drics
fn main() {
    let a = 1 & 2 // error: L008
    let b = 3 @ 4
    let c: Int = "s"
}
```
