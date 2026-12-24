//! The syntax tree. Every node records the byte offset where it starts.

pub type Span = usize;

#[derive(Debug, Default)]
pub struct Program {
    /// The `import` lines, in the order written (RFC 0009).
    pub imports: Vec<Import>,
    pub types: Vec<TypeDecl>,
    pub enums: Vec<EnumDecl>,
    pub fns: Vec<FnDecl>,
    pub tests: Vec<TestDecl>,
    /// `intrinsic fn` declarations: a signature and no body. Only a module of the standard
    /// library may have them (E701 elsewhere); each mirrors an entry of
    /// `builtins::FUNCTIONS`, which is what the program calls (RFC 0011, 2.3).
    pub intrinsics: Vec<FnDecl>,
    /// The `.sum()` calls on a `List<Float>`, by the span (start and end) of the call, which
    /// the type checker finds (`lib::check`). The engines read it so that the sum of an
    /// empty `List<Float>` is `0.0`, as its static type says, and not the Int `0` (0.9.7).
    pub float_sums: std::sync::OnceLock<std::collections::HashSet<(Span, Span)>>,
    /// The type arguments of each use of a function with a `Data` type parameter, which the
    /// type checker finds (`types::Facts::data`); `derive.rs` reads them (RFC 0011, 4.1).
    pub data_args: std::sync::OnceLock<DataArgs>,
}

/// `Program::data_args`.
pub type DataArgs = std::collections::HashMap<(Span, Span), Vec<crate::types::Type>>;

/// `import shop.cart` or `import shop.pricing as price` (RFC 0009).
#[derive(Debug, Clone)]
pub struct Import {
    pub path: Vec<String>,
    pub alias: Option<String>,
    /// Where `import` starts, and the end of the line's last token.
    pub at: Span,
    pub end: Span,
}

impl Import {
    /// The module path, as written: `shop.cart`.
    pub fn dotted(&self) -> String {
        self.path.join(".")
    }

    /// The name the import binds: the alias, or the path's last segment.
    pub fn name(&self) -> &str {
        self.alias
            .as_deref()
            .unwrap_or_else(|| self.path.last().map(|s| s.as_str()).unwrap_or(""))
    }
}

#[derive(Debug, Clone)]
pub struct TypeDecl {
    pub is_pub: bool,
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub fields: Vec<(String, TypeRef)>,
    pub at: Span,
}

/// `enum Shape { Circle(Float), Rect(Float, Float), Empty }`
#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub is_pub: bool,
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub variants: Vec<Variant>,
    pub at: Span,
}

/// A type parameter such as `T` or `K: Key`, written after a function, record or
/// enum name. Its bounds come from the fixed, built-in set `Eq`, `Ord` and `Key`.
#[derive(Debug, Clone)]
pub struct TypeParam {
    pub name: String,
    pub bounds: Vec<(String, Span)>,
    pub at: Span,
}

#[derive(Debug, Clone)]
pub struct Variant {
    pub name: String,
    pub fields: Vec<TypeRef>,
    pub at: Span,
}

/// A type as written. A function type `Fn(A, B) -> R uses E` has the name `Fn`,
/// the parameter types followed by the return type in `args`, and its effects in `uses`.
#[derive(Debug, Clone)]
pub struct TypeRef {
    pub name: String,
    pub args: Vec<TypeRef>,
    pub uses: Vec<String>,
    pub at: Span,
}

impl TypeRef {
    pub fn is_fn(&self) -> bool {
        self.name == "Fn" && !self.args.is_empty()
    }
}

impl std::fmt::Display for TypeRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_fn() {
            let (ret, params) = self.args.split_last().unwrap();
            let params: Vec<String> = params.iter().map(|a| a.to_string()).collect();
            write!(f, "Fn({}) -> {ret}", params.join(", "))?;
            if !self.uses.is_empty() {
                write!(f, " uses {}", self.uses.join(", "))?;
            }
            return Ok(());
        }
        write!(f, "{}", self.name)?;
        if !self.args.is_empty() {
            let args: Vec<String> = self.args.iter().map(|a| a.to_string()).collect();
            write!(f, "<{}>", args.join(", "))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: TypeRef,
    pub at: Span,
}

#[derive(Debug, Clone)]
pub struct Contract {
    pub expr: Expr,
    /// The contract's source text, for error messages, on one line (`one_line`).
    pub text: String,
}

/// Source text quoted in a message, on one line: every run of whitespace outside a
/// string literal becomes one space, and a `//` comment is left out, so a clause that
/// `drics fmt` split over several lines reads the same as one written on one line.
/// String literals are kept exactly as written.
pub fn one_line(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    let mut space = false;
    while let Some(c) = chars.next() {
        if c == '"' {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
            while let Some(d) = chars.next() {
                out.push(d);
                if d == '\\' {
                    if let Some(e) = chars.next() {
                        out.push(e);
                    }
                } else if d == '"' {
                    break;
                }
            }
        } else if c == '/' && chars.peek() == Some(&'/') {
            for d in chars.by_ref() {
                if d == '\n' {
                    break;
                }
            }
            space = true;
        } else if c.is_whitespace() {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub is_pub: bool,
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    pub uses: Vec<(String, Span)>,
    pub requires: Vec<Contract>,
    pub ensures: Vec<Contract>,
    pub body: Block,
    pub at: Span,
    /// Where a `uses` clause goes when there is none: just after the parameters, or
    /// after the return type.
    pub uses_at: Span,
    /// An `intrinsic fn` of the standard library that the toolchain derives for each type
    /// it is used at (`builtins::DERIVED`, RFC 0011, 4.1): it has no body, the checker reads
    /// only its signature, and `derive.rs` replaces every call before anything runs.
    pub intrinsic: bool,
}

#[derive(Debug, Clone)]
pub struct TestDecl {
    pub name: String,
    pub uses: Vec<(String, Span)>,
    pub body: Block,
    pub at: Span,
    /// Where a `uses` clause goes when there is none: just after the name.
    pub uses_at: Span,
    /// True for a test of a module other than the entry, whose `name` was given the
    /// module path (`pricing: tax`) when the program was merged (RFC 0009).
    pub qualified: bool,
}

impl TestDecl {
    /// The test as messages name it: `test "adds"`, or `test pricing: tax` for a
    /// test of another module, as `drics test` prints it (0.9.4).
    pub fn label(&self) -> String {
        if self.qualified {
            format!("test {}", self.name)
        } else {
            format!("test \"{}\"", self.name)
        }
    }
}

pub type Block = Vec<Stmt>;

/// The hidden loop variable of `for (a, b) in pairs`: not a name a program can write.
pub const FOR_ITEM: &str = "$item";

#[derive(Debug, Clone)]
pub enum Stmt {
    /// `let (a, b) = value`: the pattern must always match.
    LetPat {
        pat: Pat,
        value: Expr,
        at: Span,
    },
    Let {
        name: String,
        mutable: bool,
        ty: Option<TypeRef>,
        value: Expr,
        at: Span,
        /// Where the variable's name is.
        name_at: Span,
    },
    Assign {
        target: Expr,
        value: Expr,
        at: Span,
    },
    Return {
        value: Option<Expr>,
        at: Span,
    },
    While {
        cond: Expr,
        body: Block,
    },
    For {
        var: String,
        /// `for (a, b) in pairs`: the tuple pattern. `var` is then a hidden name
        /// (`FOR_ITEM`), and the body starts with `let (a, b) = FOR_ITEM`, added by the
        /// parser, so every pass sees an ordinary `let` with a pattern.
        pat: Option<Pat>,
        iter: Expr,
        body: Block,
        at: Span,
    },
    Expect {
        expr: Expr,
        text: String,
        at: Span,
    },
    Break {
        at: Span,
    },
    Continue {
        at: Span,
    },
    Expr(Expr),
    /// An expression followed by `;`: it runs, and its value is thrown away.
    Discard(Expr),
}

/// A function literal: `fn(x: Int) -> Int { x * 2 }`. Parameter and return types
/// may be left out. It captures the variables it uses by value, when it is created.
#[derive(Debug, Clone)]
pub struct Lambda {
    pub params: Vec<LambdaParam>,
    pub ret: Option<TypeRef>,
    pub uses: Vec<(String, Span)>,
    pub body: Block,
    pub at: Span,
}

#[derive(Debug, Clone)]
pub struct LambdaParam {
    pub name: String,
    pub ty: Option<TypeRef>,
    pub at: Span,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub at: Span,
    /// The byte offset just past the expression's last token.
    pub end: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "and",
            BinOp::Or => "or",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone)]
pub enum StrPiece {
    Lit(String),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    /// `()`
    Unit,
    /// `(a, b)`: two or more values.
    Tuple(Vec<Expr>),
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(Vec<StrPiece>),
    Var(String),
    /// A typed hole: `?name`, or `_` (with an empty name). It stands for code not
    /// written yet; `drics check` reports what fits there (E031), and nothing runs.
    Hole(String),
    List(Vec<Expr>),
    StructLit {
        name: String,
        fields: Vec<(String, Expr, Span)>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
    Method {
        recv: Box<Expr>,
        name: String,
        args: Vec<Expr>,
        /// Where the method's name starts, after the `.`.
        name_at: Span,
    },
    Field {
        recv: Box<Expr>,
        name: String,
        /// Where the field's name starts, after the `.`.
        name_at: Span,
    },
    Index {
        recv: Box<Expr>,
        index: Box<Expr>,
    },
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Try(Box<Expr>),
    If {
        cond: Box<Expr>,
        then: Block,
        els: Option<Block>,
    },
    Match {
        scrut: Box<Expr>,
        arms: Vec<Arm>,
    },
    Block(Block),
    Lambda(std::sync::Arc<Lambda>),
    /// Calling a function value that is not a plain name: `make_adder(1)(2)`, `(h.run)(x)`.
    Apply {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone)]
pub struct Arm {
    pub pat: Pat,
    pub body: Expr,
    pub at: Span,
    /// Where the pattern starts and ends, as written (for the edits of E101's
    /// Option/Result fix). An arm the parser adds, as for `if let`'s `else`, has
    /// an empty span.
    pub pat_at: Span,
    pub pat_end: Span,
}

#[derive(Debug, Clone)]
pub enum Pat {
    Wild,
    Bind(String),
    Int(i64),
    Str(String),
    Bool(bool),
    Ok(Box<Pat>),
    Err(Box<Pat>),
    Some(Box<Pat>),
    None,
    /// An enum variant, such as `Circle(r)` or `Empty`.
    Variant(String, Vec<Pat>, Span),
    /// `p | q`: matches when any alternative does. Alternatives cannot bind names.
    Or(Vec<Pat>, Span),
    /// `(p, q)`
    Tuple(Vec<Pat>, Span),
}
