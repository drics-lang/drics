//! Recursive-descent parser: tokens to syntax tree.

use crate::ast::*;
use crate::diag::{Diag, Edit};
use crate::lexer::{StrPart, Tok, Token, lex};

pub fn parse_program(src: &str) -> Result<Program, Diag> {
    parse_with_parens(src).map(|(prog, _)| prog)
}

/// Parses a program, and also returns where the source has parentheses around an
/// expression: the `(at, end)` of each parenthesized expression, once for each pair.
/// The syntax tree does not keep them; `drics fmt` does.
pub fn parse_with_parens(src: &str) -> Result<(Program, Vec<(usize, usize)>), Diag> {
    parse_part(src, 0, src.len())
}

/// Parses the file at `start..end` of `all`, the text of every file of a program in
/// one offset space (RFC 0009, `diag::SourceFile::multi`). Offsets are in `all`.
pub fn parse_file_at(all: &str, start: usize, end: usize) -> Result<Program, Diag> {
    parse_part(all, start, end).map(|(prog, _)| prog)
}

/// `parse_with_parens` for a module of the standard library, where `intrinsic fn` is allowed
/// (`fmt::format_std_source`).
pub fn parse_std_with_parens(src: &str) -> Result<(Program, Vec<(usize, usize)>), Diag> {
    parse_part_in(src, 0, src.len(), true)
}

/// `parse_file_at` for a module of the standard library, the only place where
/// `intrinsic fn` is allowed (RFC 0011, 2.3).
pub fn parse_std_at(all: &str, start: usize, end: usize) -> Result<Program, Diag> {
    parse_part_in(all, start, end, true).map(|(prog, _)| prog)
}

fn parse_part(src: &str, start: usize, end: usize) -> Result<(Program, Vec<(usize, usize)>), Diag> {
    parse_part_in(src, start, end, false)
}

fn parse_part_in(
    src: &str,
    start: usize,
    end: usize,
    std_lib: bool,
) -> Result<(Program, Vec<(usize, usize)>), Diag> {
    let toks = lex(&src[start..end], start)?;
    let mut p = Parser {
        toks,
        pos: 0,
        src,
        no_struct: false,
        in_parens: false,
        parens: vec![],
        std_lib,
        depth: 0,
    };
    let prog = p.program()?;
    Ok((prog, p.parens))
}

struct Parser<'a> {
    toks: Vec<Token>,
    pos: usize,
    src: &'a str,
    /// True where `Name {` must not start a struct literal, such as in an
    /// `if` condition, where the `{` starts the block instead.
    no_struct: bool,
    /// True inside `(...)` and `[...]`, where line breaks do not end anything.
    in_parens: bool,
    /// The `(at, end)` of every parenthesized expression, for `drics fmt`.
    parens: Vec<(usize, usize)>,
    /// True for a module of the standard library, where `intrinsic fn` is allowed.
    std_lib: bool,
    /// How deep the syntax tree is here: expressions, blocks, types and patterns, and the
    /// operands of a chain such as `1 + 1 + ...`, which make a tree as deep as they are
    /// many. Past MAX_NESTING the parse stops with P012, so that no pass recurses deeper.
    depth: usize,
}

type PResult<T> = Result<T, Diag>;

/// The deepest syntax tree the parser makes (P012). Every later pass (the checker, the
/// formatter, both engines, `drics build`) recurses on the tree, and `drics` runs them on a
/// stack large enough for this depth (`src/main.rs`); 0.9.14 overflowed the stack and
/// aborted at about 3,000 nested parentheses.
pub const MAX_NESTING: usize = 1000;

impl<'a> Parser<'a> {
    /// One level deeper, or P012 past MAX_NESTING. The caller undoes it with `leave`; an
    /// error ends the parse, so the paths that return one need not.
    fn enter(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(Diag::error(
                "P012",
                format!("the code nests more than {MAX_NESTING} levels deep here"),
                self.here(),
            )
            .with_fix(
                "give the inner parts names with `let`, or move them into functions; a long chain such as `a + b + ...` counts one level for each operand: add up a list instead",
            ));
        }
        Ok(())
    }

    fn leave(&mut self, n: usize) {
        self.depth -= n;
    }

    /// Runs `f` one level deeper.
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        self.enter()?;
        let r = f(self)?;
        self.leave(1);
        Ok(r)
    }

    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn here(&self) -> usize {
        self.toks[self.pos].start
    }

    fn prev_end(&self) -> usize {
        if self.pos == 0 {
            0
        } else {
            self.toks[self.pos - 1].end
        }
    }

    /// True when a line break separates the current token from the one before it.
    /// A `-`, `(` or `[` that starts a line begins a new statement instead of
    /// continuing the previous one, so `let b = a` followed by `-1` is two lines.
    fn nl_before(&self) -> bool {
        !self.in_parens && self.pos > 0 && {
            let (a, b) = (self.toks[self.pos - 1].end, self.toks[self.pos].start);
            a <= b && self.src.get(a..b).is_some_and(|gap| gap.contains('\n'))
        }
    }

    fn peek_at(&self, n: usize) -> &Tok {
        &self.toks[(self.pos + n).min(self.toks.len() - 1)].tok
    }

    fn advance(&mut self) -> Token {
        let t = self.toks[self.pos].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek() == t {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, t: Tok, what: &str) -> PResult<Token> {
        if *self.peek() == t {
            Ok(self.advance())
        } else {
            Err(self.unexpected(what))
        }
    }

    fn unexpected(&self, what: &str) -> Diag {
        Diag::error(
            "P001",
            format!("expected {what}, found {}", self.peek().describe()),
            self.here(),
        )
    }

    fn ident(&mut self, what: &str) -> PResult<(String, usize)> {
        match self.peek().clone() {
            Tok::Ident(s) => {
                let at = self.here();
                self.advance();
                Ok((s, at))
            }
            _ => Err(self.unexpected(what)),
        }
    }

    /// Parses inside `(...)`, `[...]` or a struct literal: struct literals are
    /// allowed and line breaks do not end anything.
    fn bracketed<T>(&mut self, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        let saved = self.in_parens;
        self.in_parens = true;
        let r = self.with_struct(true, f);
        self.in_parens = saved;
        r
    }

    /// Parses the statements of a block or the arms of a `match`, where a line
    /// break can end a statement.
    fn statements<T>(&mut self, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        let saved = self.in_parens;
        self.in_parens = false;
        let r = self.with_struct(true, f);
        self.in_parens = saved;
        r
    }

    fn with_struct<T>(
        &mut self,
        allowed: bool,
        f: impl FnOnce(&mut Self) -> PResult<T>,
    ) -> PResult<T> {
        let saved = self.no_struct;
        self.no_struct = !allowed;
        let r = f(self);
        self.no_struct = saved;
        r
    }

    // ---------- items ----------

    fn program(&mut self) -> PResult<Program> {
        let mut prog = Program::default();
        // Where the first declaration starts: an `import` after it is E604.
        let mut first_decl: Option<Span> = None;
        loop {
            let here = self.here();
            if !matches!(self.peek(), Tok::Import | Tok::Eof) && first_decl.is_none() {
                first_decl = Some(here);
            }
            match self.peek() {
                Tok::Import => {
                    let imp = self.import()?;
                    if let Some(decl) = first_decl {
                        return Err(self.misplaced_import(&imp, decl, &prog.imports));
                    }
                    prog.imports.push(imp);
                }
                Tok::Pub => {
                    self.advance();
                    match self.peek() {
                        Tok::Fn => {
                            let mut f = self.fn_decl()?;
                            if f.name == "main" {
                                return Err(self.no_pub(here, "`main`"));
                            }
                            f.is_pub = true;
                            prog.fns.push(f);
                        }
                        Tok::Type => {
                            let mut t = self.type_decl()?;
                            t.is_pub = true;
                            prog.types.push(t);
                        }
                        Tok::Enum => {
                            let mut e = self.enum_decl()?;
                            e.is_pub = true;
                            prog.enums.push(e);
                        }
                        Tok::Test => return Err(self.no_pub(here, "a test")),
                        _ => return Err(self.unexpected("`fn`, `type` or `enum` after `pub`")),
                    }
                }
                Tok::Fn => prog.fns.push(self.fn_decl()?),
                Tok::Type => prog.types.push(self.type_decl()?),
                Tok::Enum => prog.enums.push(self.enum_decl()?),
                Tok::Test => prog.tests.push(self.test_decl()?),
                Tok::Eof => break,
                Tok::Let => {
                    return Err(Diag::error("P002", "`let` is not allowed at the top level: Drics has no global variables", self.here())
                        .with_fix("move the `let` into a function, or turn the value into a function with no parameters"));
                }
                Tok::Ident(w) if w == "intrinsic" && *self.peek_at(1) == Tok::Fn => {
                    let at = self.here();
                    if !self.std_lib {
                        return Err(Diag::error(
                            "E701",
                            "`intrinsic` can only be used in the standard library",
                            at,
                        )
                        .with_fix("remove it, and call the standard function that wraps it"));
                    }
                    self.advance();
                    let mut f = self.fn_signature()?;
                    f.at = at;
                    prog.intrinsics.push(f);
                }
                Tok::Ident(w) if w == "from" => {
                    return Err(self.unexpected("`fn`, `type`, `enum` or `test`").with_fix(
                        "Drics has no `from ... import ...`: write `import pricing`, and use `pricing.name`",
                    ));
                }
                _ => return Err(self.unexpected("`fn`, `type`, `enum` or `test`")),
            }
        }
        Ok(prog)
    }

    /// `import a.b.c` or `import a.b.c as name`, on one line (RFC 0009).
    fn import(&mut self) -> PResult<Import> {
        let at = self.here();
        self.advance();
        let mut path = vec![self.ident("a module name, such as `cart`")?.0];
        while *self.peek() == Tok::Dot && !self.nl_before() {
            self.advance();
            path.push(self.ident("a module name after `.`")?.0);
        }
        let mut alias = None;
        if matches!(self.peek(), Tok::Ident(a) if a == "as") && !self.nl_before() {
            self.advance();
            alias = Some(self.ident("a name after `as`")?.0);
        }
        Ok(Import {
            path,
            alias,
            at,
            end: self.prev_end(),
        })
    }

    /// E604, with the edit that moves the line up: after the last import before it,
    /// or to the line of the first declaration.
    fn misplaced_import(&self, imp: &Import, decl: Span, before: &[Import]) -> Diag {
        let line_start = |at: usize| self.src[..at].rfind('\n').map_or(0, |i| i + 1);
        let line_end = |at: usize| {
            self.src[at..]
                .find('\n')
                .map_or(self.src.len(), |i| at + i + 1)
        };
        let (from, to) = (line_start(imp.at), line_end(imp.end));
        let mut line = self.src[from..to].to_string();
        if !line.ends_with('\n') {
            line.push('\n');
        }
        let only_import =
            self.src[from..imp.at].trim().is_empty() && self.src[imp.end..to].trim().is_empty();
        let dest = match before.last() {
            Some(last) => line_end(last.end),
            None => line_start(decl),
        };
        let d = Diag::error(
            "E604",
            "`import` must come before the first declaration",
            imp.at,
        )
        .with_fix(format!(
            "move `import {}` to the top of the file",
            imp.dotted()
        ));
        if only_import && dest <= from {
            d.with_edit(
                "move-import",
                vec![Edit::insert(dest, line), Edit::replace(from, to, "")],
            )
        } else {
            d
        }
    }

    /// E614: `pub` on a test or on `main`, with the edit that removes it.
    fn no_pub(&self, pub_at: Span, what: &str) -> Diag {
        let mut end = pub_at + "pub".len();
        while self.src[end..].starts_with([' ', '\t']) {
            end += 1;
        }
        Diag::error("E614", format!("`pub` cannot be used on {what}"), pub_at)
            .with_note("a test is never visible outside its module, and `main` cannot be imported")
            .with_fix("remove `pub`")
            .with_edit("remove-pub", vec![Edit::replace(pub_at, end, "")])
    }

    fn type_ref(&mut self) -> PResult<TypeRef> {
        self.nested(|p| p.type_inner())
    }

    fn type_inner(&mut self) -> PResult<TypeRef> {
        if *self.peek() == Tok::LParen {
            let at = self.here();
            self.advance();
            let t = self.type_ref()?;
            if *self.peek() != Tok::Comma {
                self.expect(Tok::RParen, "`)` to close the type")?;
                return Ok(t);
            }
            // `(A, B)`: a tuple type.
            let mut args = vec![t];
            while self.eat(&Tok::Comma) {
                if *self.peek() == Tok::RParen {
                    break;
                }
                args.push(self.type_ref()?);
            }
            self.expect(Tok::RParen, "`)` to close the tuple type")?;
            return Ok(TypeRef {
                name: "Tuple".into(),
                args,
                uses: vec![],
                at,
            });
        }
        let (mut name, at) = self.ident("a type name")?;
        // `cart.Item`: a type of another module (RFC 0009).
        while *self.peek() == Tok::Dot && matches!(self.peek_at(1), Tok::Ident(_)) {
            self.advance();
            name.push('.');
            name.push_str(&self.ident("a type name")?.0);
        }
        if name == "Fn" && *self.peek() == Tok::LParen {
            self.advance();
            let mut args = vec![];
            while *self.peek() != Tok::RParen {
                args.push(self.type_ref()?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(Tok::RParen, "`)` to close the parameter types")?;
            let ret = if self.eat(&Tok::Arrow) {
                self.type_ref()?
            } else {
                TypeRef {
                    name: "Unit".into(),
                    args: vec![],
                    uses: vec![],
                    at,
                }
            };
            args.push(ret);
            let mut uses = vec![];
            if self.eat(&Tok::Uses) {
                loop {
                    uses.push(self.ident("an effect name, such as `Io`")?.0);
                    // `f: Fn(Int) uses e, x: Int`: the comma ends the type when a
                    // parameter or field (`name:`) follows it.
                    let next_is_name =
                        matches!(self.peek_at(1), Tok::Ident(_)) && *self.peek_at(2) != Tok::Colon;
                    if *self.peek() == Tok::Comma && next_is_name {
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
            return Ok(TypeRef {
                name,
                args,
                uses,
                at,
            });
        }
        let mut args = vec![];
        if self.eat(&Tok::Lt) {
            loop {
                args.push(self.type_ref()?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(Tok::Gt, "`>` to close the type arguments")?;
        }
        Ok(TypeRef {
            name,
            args,
            uses: vec![],
            at,
        })
    }

    /// `<T, K: Key, V: Eq + Ord>` after a function, record or enum name, or nothing.
    fn type_params(&mut self) -> PResult<Vec<TypeParam>> {
        let mut out = vec![];
        if !self.eat(&Tok::Lt) {
            return Ok(out);
        }
        while *self.peek() != Tok::Gt {
            let (name, at) = self.ident("a type parameter, such as `T`")?;
            if !name.starts_with(|c: char| c.is_uppercase()) {
                return Err(Diag::error(
                    "P001",
                    format!("expected a type parameter, found `{name}`: type parameters start with an uppercase letter"),
                    at,
                )
                .with_fix("write it like `<T>` or `<T: Ord>`"));
            }
            let mut bounds = vec![];
            if self.eat(&Tok::Colon) {
                loop {
                    bounds.push(self.ident("a bound: `Eq`, `Ord` or `Key`")?);
                    if !self.eat(&Tok::Plus) {
                        break;
                    }
                }
            }
            out.push(TypeParam { name, bounds, at });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::Gt, "`>` to close the type parameters")?;
        Ok(out)
    }

    fn uses_clause(&mut self) -> PResult<Vec<(String, Span)>> {
        let mut uses = vec![];
        if self.eat(&Tok::Uses) {
            loop {
                uses.push(self.ident("an effect name, such as `Io`")?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
        }
        Ok(uses)
    }

    fn type_decl(&mut self) -> PResult<TypeDecl> {
        let at = self.here();
        self.advance();
        let (name, _) = self.ident("the type's name")?;
        let type_params = self.type_params()?;
        self.expect(Tok::LBrace, "`{`")?;
        let mut fields = vec![];
        while *self.peek() != Tok::RBrace {
            let (fname, _) = self.ident("a field name")?;
            self.expect(Tok::Colon, "`:` after the field name")?;
            fields.push((fname, self.type_ref()?));
            self.eat(&Tok::Comma);
        }
        self.advance();
        Ok(TypeDecl {
            is_pub: false,
            name,
            type_params,
            fields,
            at,
        })
    }

    fn enum_decl(&mut self) -> PResult<EnumDecl> {
        let at = self.here();
        self.advance();
        let (name, _) = self.ident("the enum's name")?;
        let type_params = self.type_params()?;
        self.expect(Tok::LBrace, "`{`")?;
        let mut variants = vec![];
        while *self.peek() != Tok::RBrace {
            let (vname, vat) = self.ident("a variant name")?;
            let mut fields = vec![];
            if self.eat(&Tok::LParen) {
                while *self.peek() != Tok::RParen {
                    fields.push(self.type_ref()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RParen, "`)` to close the variant's fields")?;
            }
            variants.push(Variant {
                name: vname,
                fields,
                at: vat,
            });
            if !self.eat(&Tok::Comma) {
                // Another variant without a comma, as record fields may be written
                // (programs/DOGFOOD.md, F12).
                if matches!(self.peek(), Tok::Ident(_)) {
                    let text = crate::ast::one_line(&self.src[vat..self.prev_end()]);
                    return Err(self
                        .unexpected("`,` or `}` after the variant")
                        .with_fix(format!("add `,` after `{text}`")));
                }
                break;
            }
        }
        self.expect(Tok::RBrace, "`}` to close the enum")?;
        Ok(EnumDecl {
            is_pub: false,
            name,
            type_params,
            variants,
            at,
        })
    }

    fn fn_decl(&mut self) -> PResult<FnDecl> {
        let mut f = self.fn_signature()?;
        f.body = self.block()?;
        Ok(f)
    }

    /// A function's name, type parameters, parameters, result, `uses` and contracts: all
    /// but its body, which is left empty.
    fn fn_signature(&mut self) -> PResult<FnDecl> {
        let at = self.here();
        self.advance();
        let (name, _) = self.ident("the function's name")?;
        let type_params = self.type_params()?;
        self.expect(Tok::LParen, "`(`")?;
        let mut params = vec![];
        while *self.peek() != Tok::RParen {
            let (pname, pat) = self.ident("a parameter name")?;
            if *self.peek() != Tok::Colon {
                return Err(
                    Diag::error("P003", format!("parameter `{pname}` needs a type"), pat)
                        .with_fix(format!("write `{pname}: Int` (or whatever its type is)")),
                );
            }
            self.advance();
            params.push(Param {
                name: pname,
                ty: self.type_ref()?,
                at: pat,
            });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen, "`)`")?;
        let ret = if self.eat(&Tok::Arrow) {
            Some(self.type_ref()?)
        } else {
            None
        };
        let uses_at = self.prev_end();
        let uses = self.uses_clause()?;
        let mut requires = vec![];
        let mut ensures = vec![];
        loop {
            match self.peek() {
                Tok::Requires => {
                    self.advance();
                    requires.push(self.contract()?);
                }
                Tok::Ensures => {
                    self.advance();
                    ensures.push(self.contract()?);
                }
                _ => break,
            }
        }
        Ok(FnDecl {
            is_pub: false,
            name,
            type_params,
            params,
            ret,
            uses,
            requires,
            ensures,
            body: vec![],
            at,
            uses_at,
            intrinsic: false,
        })
    }

    fn contract(&mut self) -> PResult<Contract> {
        let start = self.here();
        let expr = self.with_struct(false, |p| p.expr())?;
        let text = crate::ast::one_line(&self.src[start..self.prev_end()]);
        Ok(Contract { expr, text })
    }

    fn test_decl(&mut self) -> PResult<TestDecl> {
        let at = self.here();
        self.advance();
        let name = match self.peek().clone() {
            Tok::Str(parts) => {
                self.advance();
                match parts.as_slice() {
                    [StrPart::Lit(s)] => s.clone(),
                    _ => {
                        return Err(Diag::error(
                            "P004",
                            "a test name cannot use `{...}` interpolation",
                            at,
                        ));
                    }
                }
            }
            _ => {
                return Err(self.unexpected(
                    "the test's name as a string, like `test \"adds numbers\" { ... }`",
                ));
            }
        };
        let uses_at = self.prev_end();
        let uses = self.uses_clause()?;
        let body = self.block()?;
        Ok(TestDecl {
            name,
            uses,
            body,
            at,
            uses_at,
            qualified: false,
        })
    }

    // ---------- statements ----------

    fn block(&mut self) -> PResult<Block> {
        self.nested(|p| p.block_inner())
    }

    fn block_inner(&mut self) -> PResult<Block> {
        self.expect(Tok::LBrace, "`{`")?;
        self.statements(|p| {
            let mut stmts = vec![];
            while *p.peek() != Tok::RBrace {
                if *p.peek() == Tok::Eof {
                    return Err(p.unexpected("`}`"));
                }
                let s = p.stmt()?;
                stmts.push(match s {
                    Stmt::Expr(e) if *p.peek() == Tok::Semi => Stmt::Discard(e),
                    other => other,
                });
                p.eat(&Tok::Semi);
            }
            p.advance();
            Ok(stmts)
        })
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        let at = self.here();
        if matches!(self.peek(), Tok::Ident(n) if n == "loop") && *self.peek_at(1) == Tok::LBrace {
            return Err(Diag::error("P009", "Drics has no `loop` statement", at)
                .with_fix("write `while true { ... }`, and leave it with `break` or `return`"));
        }
        match self.peek() {
            Tok::Let if *self.peek_at(1) == Tok::LParen => {
                // `let (a, b) = pair`
                self.advance();
                let pat = self.single_pattern()?;
                self.expect(Tok::Eq, "`=`")?;
                let value = self.expr()?;
                Ok(Stmt::LetPat { pat, value, at })
            }
            Tok::Let => {
                self.advance();
                let mutable = self.eat(&Tok::Mut);
                let (name, name_at) = self.ident("a variable name")?;
                let ty = if self.eat(&Tok::Colon) {
                    Some(self.type_ref()?)
                } else {
                    None
                };
                self.expect(Tok::Eq, "`=`")?;
                let value = self.expr()?;
                Ok(Stmt::Let {
                    name,
                    mutable,
                    ty,
                    value,
                    at,
                    name_at,
                })
            }
            Tok::Return => {
                self.advance();
                let value = if matches!(self.peek(), Tok::RBrace | Tok::Semi | Tok::Comma)
                    || self.nl_before()
                {
                    None
                } else {
                    Some(self.expr()?)
                };
                Ok(Stmt::Return { value, at })
            }
            Tok::Break => {
                self.advance();
                Ok(Stmt::Break { at })
            }
            Tok::Continue => {
                self.advance();
                Ok(Stmt::Continue { at })
            }
            Tok::While => {
                self.advance();
                let cond = self.with_struct(false, |p| p.expr())?;
                let body = self.block()?;
                Ok(Stmt::While { cond, body })
            }
            Tok::For => {
                self.advance();
                // `for x in xs`, or `for (a, b) in pairs` with a tuple of names and `_`.
                let simple = matches!(self.peek(), Tok::Ident(_)) && *self.peek_at(1) == Tok::In;
                if simple {
                    let (var, _) = self.ident("a loop variable")?;
                    self.expect(Tok::In, "`in`")?;
                    let iter = self.with_struct(false, |p| p.expr())?;
                    let body = self.block()?;
                    return Ok(Stmt::For {
                        var,
                        pat: None,
                        iter,
                        body,
                        at,
                    });
                }
                let pat_at = self.here();
                let pat = self.pattern()?;
                let pat_end = self.prev_end();
                if let Pat::Bind(_) | Pat::Wild = pat {
                    // `for x` followed by something other than `in`.
                    self.expect(Tok::In, "`in`")?;
                }
                if !matches!(pat, Pat::Tuple(..)) || !names_only(&pat) {
                    return Err(Diag::error(
                        "P010",
                        "a `for` loop variable must be a name or a tuple of names and `_`: this pattern may not match every item",
                        pat_at,
                    )
                    .with_fix("loop over the items and `match` each one: `for item in items { match item { ... } }`"));
                }
                self.expect(Tok::In, "`in`")?;
                let iter = self.with_struct(false, |p| p.expr())?;
                let mut body = self.block()?;
                let item = Expr {
                    kind: ExprKind::Var(crate::ast::FOR_ITEM.into()),
                    at: pat_at,
                    end: pat_end,
                };
                body.insert(
                    0,
                    Stmt::LetPat {
                        pat: pat.clone(),
                        value: item,
                        at: pat_at,
                    },
                );
                Ok(Stmt::For {
                    var: crate::ast::FOR_ITEM.into(),
                    pat: Some(pat),
                    iter,
                    body,
                    at,
                })
            }
            Tok::Expect => {
                self.advance();
                let start = self.here();
                let expr = self.expr()?;
                let text = crate::ast::one_line(&self.src[start..self.prev_end()]);
                Ok(Stmt::Expect { expr, text, at })
            }
            _ => {
                let e = self.expr()?;
                self.assign_or_expr(e, at)
            }
        }
    }

    fn assign_or_expr(&mut self, e: Expr, at: Span) -> PResult<Stmt> {
        {
            {
                let compound = match self.peek() {
                    Tok::PlusEq => Some(BinOp::Add),
                    Tok::MinusEq => Some(BinOp::Sub),
                    Tok::StarEq => Some(BinOp::Mul),
                    Tok::SlashEq => Some(BinOp::Div),
                    _ => None,
                };
                if *self.peek() == Tok::Eq || compound.is_some() {
                    self.advance();
                    if !matches!(
                        e.kind,
                        ExprKind::Var(_) | ExprKind::Field { .. } | ExprKind::Index { .. }
                    ) {
                        return Err(Diag::error(
                            "P005",
                            "can only assign to a variable, a field or a list element",
                            e.at,
                        ));
                    }
                    let mut value = self.expr()?;
                    // `x += v` is `x = x + v`.
                    if let Some(op) = compound {
                        let vat = value.at;
                        value = Expr {
                            kind: ExprKind::Binary {
                                op,
                                left: Box::new(e.clone()),
                                right: Box::new(value),
                            },
                            at: vat,
                            end: self.prev_end(),
                        };
                    }
                    Ok(Stmt::Assign {
                        target: e,
                        value,
                        at,
                    })
                } else {
                    Ok(Stmt::Expr(e))
                }
            }
        }
    }

    // ---------- expressions ----------

    pub fn expr(&mut self) -> PResult<Expr> {
        self.nested(|p| p.or_expr())
    }

    fn or_expr(&mut self) -> PResult<Expr> {
        let mut left = self.and_expr()?;
        let mut n = 0;
        while *self.peek() == Tok::Or {
            self.advance();
            n += 1;
            self.enter()?;
            let right = self.and_expr()?;
            left = bin(BinOp::Or, left, right);
        }
        self.leave(n);
        Ok(left)
    }

    fn and_expr(&mut self) -> PResult<Expr> {
        let mut left = self.not_expr()?;
        let mut n = 0;
        while *self.peek() == Tok::And {
            self.advance();
            n += 1;
            self.enter()?;
            let right = self.not_expr()?;
            left = bin(BinOp::And, left, right);
        }
        self.leave(n);
        Ok(left)
    }

    fn not_expr(&mut self) -> PResult<Expr> {
        if *self.peek() == Tok::Not {
            let at = self.here();
            self.advance();
            let e = self.nested(|p| p.not_expr())?;
            return Ok(Expr {
                kind: ExprKind::Unary {
                    op: UnOp::Not,
                    expr: Box::new(e),
                },
                at,
                end: self.prev_end(),
            });
        }
        self.cmp_expr()
    }

    /// `not b` right after `==` or `!=`: `not` applies to the next operand only.
    fn not_operand(&mut self) -> PResult<Expr> {
        let at = self.here();
        self.advance();
        let e = if *self.peek() == Tok::Not {
            self.nested(|p| p.not_operand())?
        } else {
            self.add_expr()?
        };
        Ok(Expr {
            kind: ExprKind::Unary {
                op: UnOp::Not,
                expr: Box::new(e),
            },
            at,
            end: self.prev_end(),
        })
    }

    fn cmp_op(&self) -> Option<BinOp> {
        Some(match self.peek() {
            Tok::EqEq => BinOp::Eq,
            Tok::Ne => BinOp::Ne,
            Tok::Lt => BinOp::Lt,
            Tok::Le => BinOp::Le,
            Tok::Gt => BinOp::Gt,
            Tok::Ge => BinOp::Ge,
            _ => return None,
        })
    }

    fn cmp_expr(&mut self) -> PResult<Expr> {
        let left = self.add_expr()?;
        if let Some(op) = self.cmp_op() {
            let op_text = op.symbol();
            self.advance();
            let right = if *self.peek() != Tok::Not {
                self.add_expr()?
            } else if matches!(op, BinOp::Eq | BinOp::Ne) {
                // `a == not b` is `a == (not b)`: the `not` covers only the operand
                // that follows, so `a == not b and c` is `(a == (not b)) and c`.
                self.not_operand()?
            } else {
                let mut d = Diag::error(
                    "P011",
                    format!("`not` cannot follow `{op_text}` without parentheses"),
                    self.here(),
                )
                .with_fix(format!(
                    "put the `not` in parentheses: `a {op_text} (not b)`"
                ));
                if let Ok(e) = self.not_operand() {
                    d = d.with_edit(
                        "parenthesize-not",
                        vec![Edit::insert(e.at, "("), Edit::insert(e.end, ")")],
                    );
                }
                return Err(d);
            };
            if self.cmp_op().is_some() {
                return Err(
                    Diag::error("P006", "comparisons cannot be chained", self.here())
                        .with_fix("split it with `and`, as in `a < b and b < c`"),
                );
            }
            return Ok(bin(op, left, right));
        }
        Ok(left)
    }

    fn add_expr(&mut self) -> PResult<Expr> {
        let mut left = self.mul_expr()?;
        let mut n = 0;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus if !self.nl_before() => BinOp::Sub,
                _ => break,
            };
            self.advance();
            self.enter()?;
            n += 1;
            let right = self.mul_expr()?;
            left = bin(op, left, right);
        }
        self.leave(n);
        Ok(left)
    }

    fn mul_expr(&mut self) -> PResult<Expr> {
        let mut left = self.unary_expr()?;
        let mut n = 0;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Rem,
                _ => break,
            };
            self.advance();
            self.enter()?;
            n += 1;
            let right = self.unary_expr()?;
            left = bin(op, left, right);
        }
        self.leave(n);
        Ok(left)
    }

    fn unary_expr(&mut self) -> PResult<Expr> {
        if *self.peek() == Tok::Minus {
            let at = self.here();
            self.advance();
            let e = self.nested(|p| p.unary_expr())?;
            return Ok(Expr {
                kind: ExprKind::Unary {
                    op: UnOp::Neg,
                    expr: Box::new(e),
                },
                at,
                end: self.prev_end(),
            });
        }
        self.postfix_expr()
    }

    fn postfix_expr(&mut self) -> PResult<Expr> {
        let mut e = self.primary()?;
        let mut n = 0;
        loop {
            if matches!(self.peek(), Tok::Dot | Tok::Question)
                || (matches!(self.peek(), Tok::LParen | Tok::LBracket) && !self.nl_before())
            {
                self.enter()?;
                n += 1;
            }
            match self.peek() {
                Tok::Dot => {
                    self.advance();
                    // `pair.0`: a tuple element. (`t.0.1` lexes as a Float, so write `(t.0).1`.)
                    if let Tok::Int(n) = self.peek().clone() {
                        let name_at = self.here();
                        self.advance();
                        let at = e.at;
                        e = Expr {
                            kind: ExprKind::Field {
                                recv: Box::new(e),
                                name: n.to_string(),
                                name_at,
                            },
                            at,
                            end: self.prev_end(),
                        };
                        continue;
                    }
                    let (name, name_at) = self.ident("a field or method name after `.`")?;
                    if *self.peek() == Tok::LParen
                        && matches!(&e.kind, ExprKind::Var(t) if t == "Bytes")
                    {
                        // `Bytes.from_list(xs)`: a function of the built-in type, named with
                        // a dot like a function of a module (RFC 0011, 9.3).
                        let args = self.call_args()?;
                        let at = e.at;
                        e = Expr {
                            kind: ExprKind::Call {
                                name: format!("Bytes.{name}"),
                                args,
                            },
                            at,
                            end: self.prev_end(),
                        };
                    } else if *self.peek() == Tok::LParen {
                        let args = self.call_args()?;
                        let at = e.at;
                        e = Expr {
                            kind: ExprKind::Method {
                                recv: Box::new(e),
                                name,
                                args,
                                name_at,
                            },
                            at,
                            end: self.prev_end(),
                        };
                    } else {
                        let at = e.at;
                        e = Expr {
                            kind: ExprKind::Field {
                                recv: Box::new(e),
                                name,
                                name_at,
                            },
                            at,
                            end: self.prev_end(),
                        };
                    }
                }
                Tok::LParen if !self.nl_before() => {
                    let args = self.call_args()?;
                    let at = e.at;
                    e = Expr {
                        kind: ExprKind::Apply {
                            callee: Box::new(e),
                            args,
                        },
                        at,
                        end: self.prev_end(),
                    };
                }
                Tok::LBracket if !self.nl_before() => {
                    self.advance();
                    let index = self.bracketed(|p| p.expr())?;
                    self.expect(Tok::RBracket, "`]`")?;
                    let at = e.at;
                    e = Expr {
                        kind: ExprKind::Index {
                            recv: Box::new(e),
                            index: Box::new(index),
                        },
                        at,
                        end: self.prev_end(),
                    };
                }
                Tok::Question => {
                    let at = self.here();
                    self.advance();
                    e = Expr {
                        kind: ExprKind::Try(Box::new(e)),
                        at,
                        end: self.prev_end(),
                    };
                }
                _ => break,
            }
        }
        self.leave(n);
        Ok(e)
    }

    fn call_args(&mut self) -> PResult<Vec<Expr>> {
        self.expect(Tok::LParen, "`(`")?;
        self.bracketed(|p| {
            let mut args = vec![];
            while *p.peek() != Tok::RParen {
                args.push(p.expr()?);
                if !p.eat(&Tok::Comma) {
                    break;
                }
            }
            p.expect(Tok::RParen, "`)` to close the call")?;
            Ok(args)
        })
    }

    fn primary(&mut self) -> PResult<Expr> {
        let at = self.here();
        let kind = match self.peek().clone() {
            Tok::Int(n) => {
                self.advance();
                ExprKind::Int(n)
            }
            Tok::Float(n) => {
                self.advance();
                ExprKind::Float(n)
            }
            Tok::True => {
                self.advance();
                ExprKind::Bool(true)
            }
            Tok::False => {
                self.advance();
                ExprKind::Bool(false)
            }
            Tok::Str(parts) => {
                self.advance();
                let mut pieces = vec![];
                for part in parts {
                    match part {
                        StrPart::Lit(s) => pieces.push(StrPiece::Lit(s)),
                        StrPart::Code(code, off) => {
                            let toks = lex(&code, off)?;
                            let mut sub = Parser {
                                toks,
                                pos: 0,
                                src: self.src,
                                no_struct: false,
                                in_parens: false,
                                parens: vec![],
                                std_lib: self.std_lib,
                                depth: self.depth,
                            };
                            let e = sub.expr()?;
                            if *sub.peek() != Tok::Eof {
                                return Err(sub.unexpected("the end of the `{...}` interpolation"));
                            }
                            pieces.push(StrPiece::Expr(e));
                        }
                    }
                }
                ExprKind::Str(pieces)
            }
            Tok::Hole(name) => {
                self.advance();
                ExprKind::Hole(name)
            }
            Tok::Ident(name) if name == "_" => {
                // `_` where a value goes is a typed hole, like `?name` (E031).
                self.advance();
                ExprKind::Hole(String::new())
            }
            Tok::Ident(name) => {
                if let Some(n) = self.qualified_record() {
                    return self.qualified_struct_lit(n, at);
                }
                self.advance();
                if *self.peek() == Tok::LParen && !self.nl_before() {
                    let args = self.call_args()?;
                    ExprKind::Call { name, args }
                } else if *self.peek() == Tok::LBrace
                    && !self.no_struct
                    && name.chars().next().is_some_and(|c| c.is_uppercase())
                {
                    self.struct_lit(name)?
                } else {
                    ExprKind::Var(name)
                }
            }
            Tok::LBracket => {
                self.advance();
                self.bracketed(|p| {
                    let mut items = vec![];
                    while *p.peek() != Tok::RBracket {
                        items.push(p.expr()?);
                        if !p.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    p.expect(Tok::RBracket, "`]` to close the list")?;
                    Ok(ExprKind::List(items))
                })?
            }
            Tok::LParen => {
                self.advance();
                if self.eat(&Tok::RParen) {
                    ExprKind::Unit
                } else {
                    let (first, rest) = self.bracketed(|p| {
                        let first = p.expr()?;
                        let mut rest = vec![];
                        while p.eat(&Tok::Comma) {
                            if *p.peek() == Tok::RParen {
                                break;
                            }
                            rest.push(p.expr()?);
                        }
                        Ok((first, rest))
                    })?;
                    self.expect(Tok::RParen, "`)`")?;
                    if rest.is_empty() {
                        self.parens.push((first.at, first.end));
                        return Ok(first);
                    }
                    let mut items = vec![first];
                    items.extend(rest);
                    ExprKind::Tuple(items)
                }
            }
            Tok::Fn => ExprKind::Lambda(std::sync::Arc::new(self.lambda()?)),
            Tok::If => return self.if_expr(),
            Tok::Match => return self.match_expr(),
            Tok::LBrace => ExprKind::Block(self.block()?),
            _ => return Err(self.unexpected("an expression")),
        };
        Ok(Expr {
            kind,
            at,
            end: self.prev_end(),
        })
    }

    fn lambda(&mut self) -> PResult<Lambda> {
        let at = self.here();
        self.advance(); // `fn`
        if let Tok::Ident(name) = self.peek().clone() {
            return Err(Diag::error(
                "P008",
                format!("a named function `{name}` cannot be declared inside a block"),
                at,
            )
            .with_fix(format!(
                "move `fn {name}` to the top level, or write `let {name} = fn(...) {{ ... }}`"
            )));
        }
        self.expect(Tok::LParen, "`(` after `fn`")?;
        let mut params = vec![];
        while *self.peek() != Tok::RParen {
            let (name, pat) = self.ident("a parameter name")?;
            let ty = if self.eat(&Tok::Colon) {
                Some(self.type_ref()?)
            } else {
                None
            };
            params.push(LambdaParam { name, ty, at: pat });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen, "`)`")?;
        let ret = if self.eat(&Tok::Arrow) {
            Some(self.type_ref()?)
        } else {
            None
        };
        let uses = self.uses_clause()?;
        let body = self.block()?;
        Ok(Lambda {
            params,
            ret,
            uses,
            body,
            at,
        })
    }

    /// The number of tokens of a qualified record literal's name, `cart.Item {` or
    /// `shop.cart.Item {` (RFC 0009): lowercase names and dots, then a capitalized
    /// name and `{`, where a struct literal may start.
    fn qualified_record(&self) -> Option<usize> {
        if self.no_struct {
            return None;
        }
        let lower =
            |t: &Tok| matches!(t, Tok::Ident(s) if s.starts_with(|c: char| c.is_lowercase()));
        let upper =
            |t: &Tok| matches!(t, Tok::Ident(s) if s.starts_with(|c: char| c.is_uppercase()));
        if !lower(self.peek()) {
            return None;
        }
        let mut k = 1;
        while *self.peek_at(k) == Tok::Dot {
            let next = self.peek_at(k + 1);
            if upper(next) {
                return (*self.peek_at(k + 2) == Tok::LBrace).then_some(k + 2);
            }
            if !lower(next) {
                return None;
            }
            k += 2;
        }
        None
    }

    fn qualified_struct_lit(&mut self, n: usize, at: Span) -> PResult<Expr> {
        let mut name = String::new();
        for _ in 0..n {
            match self.advance().tok {
                Tok::Ident(s) => name.push_str(&s),
                _ => name.push('.'),
            }
        }
        let kind = self.struct_lit(name)?;
        Ok(Expr {
            kind,
            at,
            end: self.prev_end(),
        })
    }

    fn struct_lit(&mut self, name: String) -> PResult<ExprKind> {
        self.advance(); // `{`
        self.bracketed(|p| {
            let mut fields = vec![];
            while *p.peek() != Tok::RBrace {
                let (fname, fat) = p.ident("a field name")?;
                // `R { a }` is short for `R { a: a }`.
                let value = if matches!(p.peek(), Tok::Comma | Tok::RBrace) {
                    Expr {
                        kind: ExprKind::Var(fname.clone()),
                        at: fat,
                        end: p.prev_end(),
                    }
                } else {
                    p.expect(Tok::Colon, "`:` after the field name")?;
                    p.expr()?
                };
                fields.push((fname, value, fat));
                if !p.eat(&Tok::Comma) {
                    break;
                }
            }
            p.expect(Tok::RBrace, "`}` to close the struct")?;
            Ok(ExprKind::StructLit { name, fields })
        })
    }

    fn if_expr(&mut self) -> PResult<Expr> {
        self.nested(|p| p.if_inner())
    }

    fn if_inner(&mut self) -> PResult<Expr> {
        let at = self.here();
        self.advance();
        if self.eat(&Tok::Let) {
            // `if let P = e { a } else { b }` is `match e { P => { a }, _ => { b } }`.
            let pat_at = self.here();
            let pat = self.pattern()?;
            let pat_end = self.prev_end();
            self.expect(Tok::Eq, "`=` after the pattern")?;
            let scrut = self.with_struct(false, |p| p.expr())?;
            let then_at = self.here();
            let then = self.block()?;
            let then_end = self.prev_end();
            let els_at = self.here();
            let els = if self.eat(&Tok::Else) {
                if *self.peek() == Tok::If {
                    vec![Stmt::Expr(self.if_expr()?)]
                } else {
                    self.block()?
                }
            } else {
                vec![]
            };
            let arms = vec![
                Arm {
                    pat,
                    body: Expr {
                        kind: ExprKind::Block(then),
                        at: then_at,
                        end: then_end,
                    },
                    at: then_at,
                    pat_at,
                    pat_end,
                },
                Arm {
                    pat: Pat::Wild,
                    body: Expr {
                        kind: ExprKind::Block(els),
                        at: els_at,
                        end: self.prev_end(),
                    },
                    at: els_at,
                    pat_at: els_at,
                    pat_end: els_at,
                },
            ];
            return Ok(Expr {
                kind: ExprKind::Match {
                    scrut: Box::new(scrut),
                    arms,
                },
                at,
                end: self.prev_end(),
            });
        }
        let cond = self.with_struct(false, |p| p.expr())?;
        let then = self.block()?;
        let els = if self.eat(&Tok::Else) {
            if *self.peek() == Tok::If {
                Some(vec![Stmt::Expr(self.if_expr()?)])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        Ok(Expr {
            kind: ExprKind::If {
                cond: Box::new(cond),
                then,
                els,
            },
            at,
            end: self.prev_end(),
        })
    }

    fn match_expr(&mut self) -> PResult<Expr> {
        let at = self.here();
        self.advance();
        let scrut = self.with_struct(false, |p| p.expr())?;
        self.expect(Tok::LBrace, "`{` to start the match arms")?;
        let arms = self.statements(|p| {
            let mut arms = vec![];
            while *p.peek() != Tok::RBrace {
                let arm_at = p.here();
                let pat = p.pattern()?;
                let pat_end = p.prev_end();
                p.expect(Tok::FatArrow, "`=>` after the pattern")?;
                let body = p.arm_body()?;
                arms.push(Arm {
                    pat,
                    body,
                    at: arm_at,
                    pat_at: arm_at,
                    pat_end,
                });
                p.eat(&Tok::Comma);
            }
            p.advance();
            Ok(arms)
        })?;
        Ok(Expr {
            kind: ExprKind::Match {
                scrut: Box::new(scrut),
                arms,
            },
            at,
            end: self.prev_end(),
        })
    }

    /// An arm's body is an expression, or one of the statements `return`, `break`,
    /// `continue` or an assignment, as in `Err(e) => return Err(e)`.
    fn arm_body(&mut self) -> PResult<Expr> {
        let at = self.here();
        let stmt = match self.peek() {
            Tok::Return | Tok::Break | Tok::Continue | Tok::Expect | Tok::For | Tok::While => {
                self.stmt()?
            }
            _ => {
                let e = self.expr()?;
                if !matches!(
                    self.peek(),
                    Tok::Eq | Tok::PlusEq | Tok::MinusEq | Tok::StarEq | Tok::SlashEq
                ) {
                    return Ok(e);
                }
                self.assign_or_expr(e, at)?
            }
        };
        Ok(Expr {
            kind: ExprKind::Block(vec![stmt]),
            at,
            end: self.prev_end(),
        })
    }

    fn pattern(&mut self) -> PResult<Pat> {
        self.nested(|p| p.pattern_inner())
    }

    fn pattern_inner(&mut self) -> PResult<Pat> {
        let at = self.here();
        let first = self.single_pattern()?;
        if *self.peek() != Tok::Pipe {
            return Ok(first);
        }
        let mut alts = vec![first];
        while self.eat(&Tok::Pipe) {
            alts.push(self.single_pattern()?);
        }
        Ok(Pat::Or(alts, at))
    }

    fn single_pattern(&mut self) -> PResult<Pat> {
        match self.peek().clone() {
            Tok::LParen => {
                let at = self.here();
                self.advance();
                let mut subs = vec![];
                while *self.peek() != Tok::RParen {
                    subs.push(self.pattern()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RParen, "`)` to close the tuple pattern")?;
                if subs.len() < 2 {
                    return Err(Diag::error(
                        "P007",
                        "a tuple pattern needs at least two parts",
                        at,
                    ));
                }
                Ok(Pat::Tuple(subs, at))
            }
            Tok::Int(n) => {
                self.advance();
                Ok(Pat::Int(n))
            }
            Tok::Minus => {
                self.advance();
                match self.peek().clone() {
                    Tok::Int(n) => {
                        self.advance();
                        Ok(Pat::Int(-n))
                    }
                    _ => Err(self.unexpected("a number after `-`")),
                }
            }
            Tok::True => {
                self.advance();
                Ok(Pat::Bool(true))
            }
            Tok::False => {
                self.advance();
                Ok(Pat::Bool(false))
            }
            Tok::Str(parts) => {
                let at = self.here();
                self.advance();
                match parts.as_slice() {
                    [StrPart::Lit(s)] => Ok(Pat::Str(s.clone())),
                    _ => Err(Diag::error(
                        "P007",
                        "a string pattern cannot use `${...}` interpolation",
                        at,
                    )),
                }
            }
            Tok::Ident(mut name) => {
                let at = self.here();
                self.advance();
                // `catalog.Missing(s)`: a variant of another module (RFC 0009).
                let mut qualified = false;
                while *self.peek() == Tok::Dot && name.starts_with(|c: char| c.is_lowercase()) {
                    self.advance();
                    let (seg, _) = self.ident("a variant name after `.`")?;
                    name.push('.');
                    name.push_str(&seg);
                    qualified = true;
                }
                if qualified
                    && !name
                        .rsplit('.')
                        .next()
                        .is_some_and(|l| l.starts_with(|c: char| c.is_uppercase()))
                {
                    return Err(Diag::error(
                        "P007",
                        format!(
                            "`{name}` is not a pattern: after a module name comes a variant, such as `catalog.Missing(s)`"
                        ),
                        at,
                    ));
                }
                match name.as_str() {
                    "_" => Ok(Pat::Wild),
                    "None" => Ok(Pat::None),
                    "Ok" | "Err" | "Some" => {
                        self.expect(Tok::LParen, "`(`")?;
                        let inner = Box::new(self.pattern()?);
                        self.expect(Tok::RParen, "`)`")?;
                        Ok(match name.as_str() {
                            "Ok" => Pat::Ok(inner),
                            "Err" => Pat::Err(inner),
                            _ => Pat::Some(inner),
                        })
                    }
                    _ if qualified || name.chars().next().is_some_and(|c| c.is_uppercase()) => {
                        let mut subs = vec![];
                        if self.eat(&Tok::LParen) {
                            while *self.peek() != Tok::RParen {
                                subs.push(self.pattern()?);
                                if !self.eat(&Tok::Comma) {
                                    break;
                                }
                            }
                            self.expect(Tok::RParen, "`)`")?;
                        }
                        Ok(Pat::Variant(name, subs, at))
                    }
                    _ => Ok(Pat::Bind(name)),
                }
            }
            _ => Err(self.unexpected("a pattern")),
        }
    }
}

fn bin(op: BinOp, left: Expr, right: Expr) -> Expr {
    let (at, end) = (left.at, right.end);
    Expr {
        kind: ExprKind::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        },
        at,
        end,
    }
}

/// A pattern that matches every value: names, `_`, and tuples of them.
fn names_only(p: &Pat) -> bool {
    match p {
        Pat::Wild | Pat::Bind(_) => true,
        Pat::Tuple(subs, _) => subs.iter().all(names_only),
        _ => false,
    }
}
