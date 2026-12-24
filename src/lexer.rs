//! Turns source text into tokens.

use crate::diag::{Diag, Edit};

#[derive(Debug, Clone, PartialEq)]
pub enum StrPart {
    Lit(String),
    /// Source of an interpolated `{expr}` and the byte offset where it starts.
    Code(String, usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64),
    Float(f64),
    Str(Vec<StrPart>),
    Ident(String),
    /// A typed hole `?name`: a `?` directly followed by a name (E031).
    Hole(String),
    // Keywords
    Fn,
    Let,
    Mut,
    If,
    Else,
    While,
    For,
    In,
    Return,
    True,
    False,
    Type,
    Test,
    Expect,
    Requires,
    Ensures,
    Uses,
    Match,
    And,
    Or,
    Not,
    Enum,
    Break,
    Continue,
    Import,
    Pub,
    // Punctuation
    Pipe,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semi,
    Dot,
    Arrow,
    FatArrow,
    Question,
    Plus,
    Minus,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    Star,
    Slash,
    Percent,
    Eq,
    EqEq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Eof,
}

impl Tok {
    pub fn describe(&self) -> String {
        match self {
            Tok::Int(n) => format!("number `{n}`"),
            Tok::Float(n) => format!("number `{n}`"),
            Tok::Str(_) => "a string".into(),
            Tok::Ident(s) => format!("`{s}`"),
            Tok::Hole(s) => format!("the hole `?{s}`"),
            Tok::Eof => "end of file".into(),
            other => format!("`{}`", other.symbol()),
        }
    }

    fn symbol(&self) -> &'static str {
        match self {
            Tok::Fn => "fn",
            Tok::Let => "let",
            Tok::Mut => "mut",
            Tok::If => "if",
            Tok::Else => "else",
            Tok::While => "while",
            Tok::For => "for",
            Tok::In => "in",
            Tok::Return => "return",
            Tok::True => "true",
            Tok::False => "false",
            Tok::Type => "type",
            Tok::Test => "test",
            Tok::Expect => "expect",
            Tok::Requires => "requires",
            Tok::Ensures => "ensures",
            Tok::Uses => "uses",
            Tok::Match => "match",
            Tok::And => "and",
            Tok::Or => "or",
            Tok::Not => "not",
            Tok::Enum => "enum",
            Tok::Break => "break",
            Tok::Continue => "continue",
            Tok::Import => "import",
            Tok::Pub => "pub",
            Tok::Pipe => "|",
            Tok::LParen => "(",
            Tok::RParen => ")",
            Tok::LBrace => "{",
            Tok::RBrace => "}",
            Tok::LBracket => "[",
            Tok::RBracket => "]",
            Tok::Comma => ",",
            Tok::Colon => ":",
            Tok::Semi => ";",
            Tok::Dot => ".",
            Tok::Arrow => "->",
            Tok::FatArrow => "=>",
            Tok::Question => "?",
            Tok::Plus => "+",
            Tok::PlusEq => "+=",
            Tok::MinusEq => "-=",
            Tok::StarEq => "*=",
            Tok::SlashEq => "/=",
            Tok::Minus => "-",
            Tok::Star => "*",
            Tok::Slash => "/",
            Tok::Percent => "%",
            Tok::Eq => "=",
            Tok::EqEq => "==",
            Tok::Ne => "!=",
            Tok::Lt => "<",
            Tok::Le => "<=",
            Tok::Gt => ">",
            Tok::Ge => ">=",
            _ => "?",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub start: usize,
    pub end: usize,
}

/// True for a keyword, such as `fn` or `import`.
pub fn is_keyword(s: &str) -> bool {
    keyword(s).is_some()
}

fn keyword(s: &str) -> Option<Tok> {
    Some(match s {
        "fn" => Tok::Fn,
        "let" => Tok::Let,
        "mut" => Tok::Mut,
        "if" => Tok::If,
        "else" => Tok::Else,
        "while" => Tok::While,
        "for" => Tok::For,
        "in" => Tok::In,
        "return" => Tok::Return,
        "true" => Tok::True,
        "false" => Tok::False,
        "type" => Tok::Type,
        "test" => Tok::Test,
        "expect" => Tok::Expect,
        "requires" => Tok::Requires,
        "ensures" => Tok::Ensures,
        "uses" => Tok::Uses,
        "match" => Tok::Match,
        "and" => Tok::And,
        "or" => Tok::Or,
        "not" => Tok::Not,
        "enum" => Tok::Enum,
        "break" => Tok::Break,
        "continue" => Tok::Continue,
        "import" => Tok::Import,
        "pub" => Tok::Pub,
        _ => return None,
    })
}

/// The edit that replaces the two-character operator at `cs[i]` with `word`, with
/// spaces added where the operator touched its operands (`a&&b` to `a and b`).
fn word_edit(cs: &[(usize, char)], i: usize, base: usize, word: &str) -> Edit {
    let before = i.checked_sub(1).map(|k| cs[k].1);
    let after = cs.get(i + 2).map(|c| c.1);
    let pad = |c: Option<char>| {
        if c.is_some_and(|c| !c.is_whitespace()) {
            " "
        } else {
            ""
        }
    };
    let start = base + cs[i].0;
    Edit::replace(
        start,
        start + 2,
        format!("{}{word}{}", pad(before), pad(after)),
    )
}

/// The edit that turns the `!` at `cs[i]` into `not`, with a space after it unless
/// one is there, and one before it if it follows a name (`a=!b` becomes `a=not b`).
fn not_edit(cs: &[(usize, char)], i: usize, base: usize) -> Edit {
    let before = i.checked_sub(1).map(|k| cs[k].1);
    let after = cs.get(i + 1).map(|c| c.1);
    let pre = if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
        " "
    } else {
        ""
    };
    let post = if after.is_some_and(|c| c.is_whitespace()) {
        ""
    } else {
        " "
    };
    let start = base + cs[i].0;
    Edit::replace(start, start + 1, format!("{pre}not{post}"))
}

/// From the `"` at `cs[i]`, inside a `${...}`: the index just past the `"` that closes this
/// nested string literal, or `None` if its text reaches the end of a line (or of the file)
/// first, where the `"` is taken to end the outer string instead, and its `${` is unclosed
/// (L002). The nested string may hold escapes and interpolations of its own, with strings
/// in them, to any depth: the scan keeps a stack, so it never recurses, and the parser limits
/// how deep the expressions go (P012). Since 0.9.15, when L004 was retired.
fn skip_nested_str(cs: &[(usize, char)], mut i: usize) -> Option<usize> {
    /// In a string's text, or in the code of a `${` with this many `{` open.
    enum Mode {
        Text,
        Code(usize),
    }
    let mut stack = vec![Mode::Text];
    i += 1;
    while let Some(top) = stack.last_mut() {
        let c = cs.get(i)?.1;
        match top {
            Mode::Text => match c {
                '\n' => return None,
                '"' => {
                    stack.pop();
                    i += 1;
                }
                '\\' => i += 2,
                '$' if cs.get(i + 1).is_some_and(|n| n.1 == '{') => {
                    stack.push(Mode::Code(1));
                    i += 2;
                }
                _ => i += 1,
            },
            Mode::Code(open) => {
                match c {
                    '{' => *open += 1,
                    '}' => {
                        *open -= 1;
                        if *open == 0 {
                            stack.pop();
                        }
                    }
                    '"' => stack.push(Mode::Text),
                    _ => {}
                }
                i += 1;
            }
        }
    }
    // Each pop is followed by a step past a char read with `get`, so i <= cs.len() here.
    Some(i)
}

/// Lex `src`. `base` is added to every offset, so that code inside string
/// interpolations reports positions in the whole file.
///
/// Indexing: `cs` is indexed by char, and every `cs[k]` and `cs[a..b]` here is in range:
/// each `cs[k]` is guarded by `k < cs.len()` (or uses `get`), and each slice is noted
/// where it is taken. Offsets into `src` (`off`, `start`, `at(i)`) are bytes and are
/// only reported, never used to index `cs` (0.9.18).
pub fn lex(src: &str, base: usize) -> Result<Vec<Token>, Diag> {
    let cs: Vec<(usize, char)> = src.char_indices().collect();
    let at = |i: usize| -> usize { if i < cs.len() { cs[i].0 } else { src.len() } };
    let mut i = 0;
    let mut out = Vec::new();

    while i < cs.len() {
        let (off, c) = cs[i];
        let next = if i + 1 < cs.len() { cs[i + 1].1 } else { '\0' };

        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && next == '/' {
            while i < cs.len() && cs[i].1 != '\n' {
                i += 1;
            }
            continue;
        }

        let start = off;

        // `?name`, with no space after the `?`, is a typed hole. A `?` with anything
        // else after it is the `?` operator.
        if c == '?' && (next.is_alphabetic() || next == '_') {
            let mut s = String::new();
            i += 1;
            while i < cs.len() && (cs[i].1.is_alphanumeric() || cs[i].1 == '_') {
                s.push(cs[i].1);
                i += 1;
            }
            out.push(Token {
                tok: Tok::Hole(s),
                start: base + start,
                end: base + at(i),
            });
            continue;
        }

        if c.is_ascii_digit() {
            // `start` is a byte offset into `src`; `first` is the index into `cs`, which
            // counts chars. Slicing `cs` with `start` panicked after any multi-byte char
            // (0.9.15 to 0.9.17, the crash fuzzer's lexer.rs:368).
            let first = i;
            let mut s = String::new();
            let mut is_float = false;
            while i < cs.len() && (cs[i].1.is_ascii_digit() || cs[i].1 == '_') {
                if cs[i].1 != '_' {
                    s.push(cs[i].1);
                }
                i += 1;
            }
            if i + 1 < cs.len() && cs[i].1 == '.' && cs[i + 1].1.is_ascii_digit() {
                is_float = true;
                s.push('.');
                i += 1;
                while i < cs.len() && (cs[i].1.is_ascii_digit() || cs[i].1 == '_') {
                    if cs[i].1 != '_' {
                        s.push(cs[i].1);
                    }
                    i += 1;
                }
            }
            // `2.5e3`: Drics has no exponent form; say so here, rather than let the parser
            // trip over the name `e3` (programs/DOGFOOD.md, F10).
            if i < cs.len() && matches!(cs[i].1, 'e' | 'E') {
                let mut j = i + 1;
                if j < cs.len() && matches!(cs[j].1, '+' | '-') {
                    j += 1;
                }
                if j < cs.len() && cs[j].1.is_ascii_digit() {
                    let mut lit = s.clone();
                    lit.push('e');
                    // In range: i + 1 <= j <= cs.len() by the guards above.
                    lit.extend(cs[i + 1..j].iter().map(|&(_, ch)| ch));
                    while j < cs.len() && (cs[j].1.is_ascii_digit() || cs[j].1 == '_') {
                        if cs[j].1 != '_' {
                            lit.push(cs[j].1);
                        }
                        j += 1;
                    }
                    // In range: first <= i < j <= cs.len().
                    let written: String = cs[first..j].iter().map(|&(_, ch)| ch).collect();
                    let mut d = Diag::error(
                        "L009",
                        format!("exponents are not supported in Float literals: `{written}`"),
                        base + start,
                    );
                    d = match lit.parse::<f64>() {
                        Ok(v) if v.is_finite() => {
                            let mut t = format!("{v}");
                            if !t.contains('.') {
                                t.push_str(".0");
                            }
                            if t.len() <= 40 {
                                d.with_fix(format!("write {t}"))
                            } else {
                                d.with_fix("write the number out in full, without `e`")
                            }
                        }
                        _ => d.with_note("the value does not fit in a Float"),
                    };
                    return Err(d);
                }
            }
            let tok = if is_float {
                Tok::Float(s.parse().expect("valid float literal"))
            } else {
                match s.parse::<i64>() {
                    Ok(n) => Tok::Int(n),
                    Err(_) => {
                        return Err(Diag::error(
                            "L001",
                            format!("integer literal `{s}` does not fit in Int (64-bit signed)"),
                            base + start,
                        ));
                    }
                }
            };
            out.push(Token {
                tok,
                start: base + start,
                end: base + at(i),
            });
            continue;
        }

        if c.is_alphabetic() || c == '_' {
            let mut s = String::new();
            while i < cs.len() && (cs[i].1.is_alphanumeric() || cs[i].1 == '_') {
                s.push(cs[i].1);
                i += 1;
            }
            let tok = keyword(&s).unwrap_or(Tok::Ident(s));
            out.push(Token {
                tok,
                start: base + start,
                end: base + at(i),
            });
            continue;
        }

        if c == '"' {
            i += 1;
            let mut parts = Vec::new();
            let mut lit = String::new();
            loop {
                if i >= cs.len() {
                    return Err(Diag::error("L002", "unterminated string", base + start)
                        .with_fix("add a closing `\"`"));
                }
                let ch = cs[i].1;
                match ch {
                    '"' => {
                        i += 1;
                        break;
                    }
                    '\\' => {
                        let e = if i + 1 < cs.len() { cs[i + 1].1 } else { '\0' };
                        let r = match e {
                            'n' => '\n',
                            // Since 0.9.9 (programs/DOGFOOD.md, F11; approved December 23, 2026).
                            'r' => '\r',
                            't' => '\t',
                            '"' => '"',
                            '\\' => '\\',
                            '{' => '{',
                            '}' => '}',
                            '$' => '$',
                            _ => {
                                return Err(Diag::error(
                                    "L003",
                                    format!("unknown escape `\\{e}`"),
                                    base + cs[i].0,
                                )
                                .with_fix("valid escapes are \\n \\r \\t \\\" \\\\ \\$ \\{ \\}"));
                            }
                        };
                        lit.push(r);
                        i += 2;
                    }
                    '$' if i + 1 < cs.len() && cs[i + 1].1 == '{' => {
                        i += 1; // `$`; the `{` is consumed below
                        if !lit.is_empty() {
                            parts.push(StrPart::Lit(std::mem::take(&mut lit)));
                        }
                        let open = cs[i].0;
                        i += 1;
                        let code_start = at(i);
                        let mut depth = 1;
                        let mut code = String::new();
                        while i < cs.len() {
                            let d = cs[i].1;
                            if d == '{' {
                                depth += 1;
                            } else if d == '}' {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            } else if d == '"' {
                                // A string inside `${...}` (since 0.9.15; L004 is retired), or
                                // the end of a string whose `${` was never closed: it is a
                                // nested string when it closes before the end of its line.
                                match skip_nested_str(&cs, i) {
                                    Some(j) => {
                                        // In range: skip_nested_str returns
                                        // i < j <= cs.len().
                                        code.extend(cs[i..j].iter().map(|c| c.1));
                                        i = j;
                                        continue;
                                    }
                                    None => break,
                                }
                            }
                            code.push(d);
                            i += 1;
                        }
                        if i >= cs.len() || depth > 0 {
                            return Err(Diag::error(
                                "L002",
                                "unterminated `${` in string",
                                base + open,
                            )
                            .with_fix("close it with `}`, or write `\\${` for a literal `${`"));
                        }
                        i += 1;
                        if code.trim().is_empty() {
                            return Err(Diag::error("L005", "empty `${}` in string", base + open)
                                .with_fix("put an expression inside, as in `${total}`"));
                        }
                        parts.push(StrPart::Code(code, base + code_start));
                    }
                    _ => {
                        lit.push(ch);
                        i += 1;
                    }
                }
            }
            if !lit.is_empty() || parts.is_empty() {
                parts.push(StrPart::Lit(lit));
            }
            out.push(Token {
                tok: Tok::Str(parts),
                start: base + start,
                end: base + at(i),
            });
            continue;
        }

        let two = |t: Tok| (t, 2usize);
        let one = |t: Tok| (t, 1usize);
        let (tok, len) = match (c, next) {
            ('-', '>') => two(Tok::Arrow),
            ('=', '>') => two(Tok::FatArrow),
            ('=', '=') => two(Tok::EqEq),
            ('!', '=') => two(Tok::Ne),
            ('<', '=') => two(Tok::Le),
            ('>', '=') => two(Tok::Ge),
            ('&', '&') => {
                return Err(
                    Diag::error("L007", "Drics uses `and`, not `&&`", base + start)
                        .with_fix("replace `&&` with `and`")
                        .with_edit("and-operator", vec![word_edit(&cs, i, base, "and")]),
                );
            }
            ('|', '|') => {
                return Err(
                    Diag::error("L007", "Drics uses `or`, not `||`", base + start)
                        .with_fix("replace `||` with `or`")
                        .with_edit("or-operator", vec![word_edit(&cs, i, base, "or")]),
                );
            }
            ('!', _) => {
                return Err(
                    Diag::error("L007", "Drics uses `not`, not `!`", base + start)
                        .with_fix("replace `!x` with `not x`")
                        .with_edit("not-operator", vec![not_edit(&cs, i, base)]),
                );
            }
            ('|', _) => one(Tok::Pipe),
            ('(', _) => one(Tok::LParen),
            (')', _) => one(Tok::RParen),
            ('{', _) => one(Tok::LBrace),
            ('}', _) => one(Tok::RBrace),
            ('[', _) => one(Tok::LBracket),
            (']', _) => one(Tok::RBracket),
            (',', _) => one(Tok::Comma),
            (':', _) => one(Tok::Colon),
            (';', _) => one(Tok::Semi),
            ('.', _) => one(Tok::Dot),
            ('?', _) => one(Tok::Question),
            ('+', '=') => two(Tok::PlusEq),
            ('-', '=') => two(Tok::MinusEq),
            ('*', '=') => two(Tok::StarEq),
            ('/', '=') => two(Tok::SlashEq),
            ('+', _) => one(Tok::Plus),
            ('-', _) => one(Tok::Minus),
            ('*', _) => one(Tok::Star),
            ('/', _) => one(Tok::Slash),
            ('%', _) => one(Tok::Percent),
            ('=', _) => one(Tok::Eq),
            ('<', _) => one(Tok::Lt),
            ('>', _) => one(Tok::Gt),
            _ => {
                return Err(Diag::error(
                    "L008",
                    format!("unexpected character `{c}`"),
                    base + start,
                ));
            }
        };
        i += len;
        out.push(Token {
            tok,
            start: base + start,
            end: base + at(i),
        });
    }

    out.push(Token {
        tok: Tok::Eof,
        start: base + src.len(),
        end: base + src.len(),
    });
    Ok(out)
}
