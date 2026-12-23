//! Abstract syntax tree for Elomar-Lang. Every node carries a [`Span`].

pub use elomar_diagnostics::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// Items of every loaded file. Items of an imported module have names
    /// prefixed with the module name (`students.count`); see the loader.
    pub items: Vec<Item>,
    /// Imported modules that were found, e.g. `students` for `use app.students`.
    pub modules: Vec<String>,
    /// Names of the packages (dependencies) the program can use.
    pub packages: Vec<String>,
    /// For each enum whose variants hold types with `where` clauses: the
    /// shape of each variant's fields, by variant name (since 2.2). Made by
    /// the checker; [`Shape::Param`] stands for the enum's type parameters.
    pub enum_shapes: std::collections::HashMap<String, Vec<(String, Vec<Shape>)>>,
    /// The shape of `T` in `ai.infer<T>`, `agent.run<T>` and `json.parse<T>`
    /// where it has `where` clauses, by the span of `T` (since 2.2): values
    /// from outside are checked even with `--contracts=off`.
    pub data_shapes: std::collections::HashMap<(u32, u32), Shape>,
}

/// Where the `where` clauses are inside a type (since 2.2): what to check
/// in a value of the type. Made by the checker from the written types.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Nothing to check.
    Any,
    /// A value of the `type` named here (its full name): check `inner`, then
    /// the type's clauses.
    Where(String, Box<Shape>),
    List(Box<Shape>),
    Set(Box<Shape>),
    Option(Box<Shape>),
    Result(Box<Shape>, Box<Shape>),
    Map(Box<Shape>, Box<Shape>),
    Tuple(Vec<Shape>),
    Record(Vec<(String, Shape)>),
    /// A value of the enum named here, with the shapes of its type
    /// arguments; see [`Program::enum_shapes`].
    Enum(String, Vec<Shape>),
    /// The enum's type parameter at this index, inside `enum_shapes`.
    Param(usize),
}

impl Shape {
    pub fn is_any(&self) -> bool {
        matches!(self, Shape::Any)
    }

    /// The shape without its own rules: only what is inside the value.
    pub fn inside(&self) -> &Shape {
        match self {
            Shape::Where(_, inner) => inner.inside(),
            s => s,
        }
    }

    /// The shapes along `place` (`s.marks[0]`) when its variable has this
    /// shape: the variable's first, the place's own last.
    pub fn along(&self, place: &Expr) -> Vec<&Shape> {
        let (target, field) = match &place.kind {
            ExprKind::Field { target, name } => (target, Some(&name.name)),
            ExprKind::Index { target, .. } => (target, None),
            ExprKind::Checked { value, .. } => return self.along(value),
            _ => return vec![self],
        };
        let mut out = self.along(target);
        let next = match (out.last().map_or(&Shape::Any, |s| s.inside()), field) {
            (Shape::Record(fs), Some(f)) => fs
                .iter()
                .find(|(n, _)| n == f)
                .map_or(&Shape::Any, |(_, s)| s),
            (Shape::List(a) | Shape::Map(_, a), None) => a,
            _ => &Shape::Any,
        };
        out.push(next);
        out
    }
}

impl Program {
    /// The function the program starts in.
    pub fn entry(&self) -> &'static str {
        "main"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Use(UseDecl),
    Type(TypeDecl),
    Enum(EnumDecl),
    Const(ConstDecl),
    Fn(FnDecl),
    Trait(TraitDecl),
    Impl(ImplDecl),
}

/// `trait Describe { fn describe(self) -> String }`
#[derive(Debug, Clone, PartialEq)]
pub struct TraitDecl {
    pub is_pub: bool,
    pub name: Ident,
    pub methods: Vec<TraitMethod>,
    pub span: Span,
}

/// A method signature in a trait. `params[0]` is `self`, of type `Self`.
#[derive(Debug, Clone, PartialEq)]
pub struct TraitMethod {
    pub is_async: bool,
    pub name: Ident,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub effects: Option<EffectSet>,
    /// `requires` and `ensures` (since 2.3): every `impl` gets them.
    pub contracts: Vec<Contract>,
    /// A default body, used by every `impl` that does not define the method.
    pub body: Option<Block>,
    pub span: Span,
}

/// `impl Describe for Student { ... }` or `impl Shape { ... }`. Each
/// method's first parameter is `self`, typed as the target.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplDecl {
    /// `impl<T> Stack<T>`: type parameters, shared by all its methods.
    pub type_params: Vec<Ident>,
    /// `impl<T: Describe>`: (type parameter, trait) pairs, shared by all
    /// its methods.
    pub bounds: Vec<(Ident, Ident)>,
    pub trait_name: Option<Ident>,
    pub target: TypeExpr,
    pub methods: Vec<FnDecl>,
    /// The module the impl is written in (set by the loader); empty for
    /// the main file.
    pub module: String,
    pub span: Span,
}

/// `use std.io`
#[derive(Debug, Clone, PartialEq)]
pub struct UseDecl {
    pub path: Vec<Ident>,
    /// `use app.students.{Student, average}`: the names imported directly.
    /// Empty for a plain `use`, which binds the module name instead.
    pub names: Vec<Ident>,
    /// The module this `use` appears in; empty for the main file.
    pub module: String,
    pub span: Span,
}

/// `type Student = { name: String }`
#[derive(Debug, Clone, PartialEq)]
pub struct TypeDecl {
    pub is_pub: bool,
    pub name: Ident,
    /// `type Pair<A, B> = ...`: type parameters, usually empty.
    pub type_params: Vec<Ident>,
    pub ty: TypeExpr,
    /// `where self >= 0.0` clauses (since 2.2), in order.
    pub invariants: Vec<Contract>,
    pub span: Span,
}

/// `enum Shape { Circle(Float), Square(Float), Empty }`
#[derive(Debug, Clone, PartialEq)]
pub struct EnumDecl {
    pub is_pub: bool,
    pub name: Ident,
    /// `enum Tree<T> { ... }`: type parameters, usually empty.
    pub type_params: Vec<Ident>,
    pub variants: Vec<VariantDecl>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariantDecl {
    pub name: Ident,
    /// Payload types; empty for a unit variant such as `Empty`.
    pub fields: Vec<TypeExpr>,
}

/// A file-level `let`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstDecl {
    pub is_pub: bool,
    pub name: Ident,
    pub ty: Option<TypeExpr>,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnDecl {
    pub is_pub: bool,
    /// `async fn`: calling it returns a `Future`; `await` runs it.
    pub is_async: bool,
    pub name: Ident,
    /// `fn first<T>(...)`: type parameters, empty for a non-generic function.
    pub type_params: Vec<Ident>,
    /// `fn show<T: Describe>`: (type parameter, trait) pairs.
    pub bounds: Vec<(Ident, Ident)>,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub effects: Option<EffectSet>,
    /// `requires` and `ensures` clauses (since 2.1), in the order written.
    pub contracts: Vec<Contract>,
    pub body: Block,
    pub span: Span,
}

/// Which promise a contract clause states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractKind {
    /// `requires cond`: checked when a call starts; the caller's promise.
    Requires,
    /// `ensures cond`: checked when the function returns, with the value
    /// as `result`; the function's promise.
    Ensures,
    /// `where cond` after a `type` (since 2.2): every value of the type,
    /// named `self`, must make it true.
    Where,
}

/// `requires b != 0, "cannot divide by zero"`
#[derive(Debug, Clone, PartialEq)]
pub struct Contract {
    pub kind: ContractKind,
    pub cond: Expr,
    /// The optional message: a string literal, maybe with `{...}`.
    pub message: Option<Expr>,
    /// The condition as written, for error messages.
    pub text: String,
    /// The whole clause, from `requires` or `ensures`.
    pub span: Span,
}

impl ContractKind {
    pub fn keyword(self) -> &'static str {
        match self {
            ContractKind::Requires => "requires",
            ContractKind::Ensures => "ensures",
            ContractKind::Where => "where",
        }
    }
}

impl Contract {
    /// False for the clauses the checker adds for parameters and results
    /// whose type has a `where` (their condition is [`ExprKind::Checked`]).
    pub fn is_written(&self) -> bool {
        !matches!(self.cond.kind, ExprKind::Checked { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: Ident,
    pub ty: TypeExpr,
    /// `b: Int = 2` (since 1.36): a constant used when a call leaves the
    /// parameter out.
    pub default: Option<Expr>,
}

/// `!{io, net}`
#[derive(Debug, Clone, PartialEq)]
pub struct EffectSet {
    pub effects: Vec<Ident>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeExprKind {
    /// `Int`, `List<Int>`, `Result<Float, String>`, `Student`
    Named { name: Ident, args: Vec<TypeExpr> },
    /// `{ name: String, age: Int }`
    Record(Vec<(Ident, TypeExpr)>),
    /// `(Int, String)`
    Tuple(Vec<TypeExpr>),
    /// `fn(Int, String) -> Bool`
    Fn {
        params: Vec<TypeExpr>,
        ret: Box<TypeExpr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Let {
        mutable: bool,
        name: Ident,
        ty: Option<TypeExpr>,
        value: Expr,
    },
    Assign {
        target: Expr,
        op: AssignOp,
        value: Expr,
    },
    If {
        cond: Expr,
        then: Block,
        otherwise: Option<Else>,
    },
    While {
        cond: Expr,
        body: Block,
    },
    /// `for x in xs`, or `for (k, v) in m` with several names: over a map
    /// they are the key and the value, over tuples their elements.
    For {
        vars: Vec<Ident>,
        iter: Expr,
        body: Block,
    },
    /// `let (a, b) = pair`: one name (or `_`) per tuple element.
    LetTuple {
        mutable: bool,
        names: Vec<Ident>,
        value: Expr,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Block(Block),
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Else {
    Block(Block),
    /// `else if ...`: always a `StmtKind::If`.
    If(Box<Stmt>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    /// `/`: always produces a `Float`.
    Div,
    /// `div`: integer division, truncating toward zero.
    IntDiv,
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
            BinOp::IntDiv => "div",
            BinOp::Rem => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<Ident>,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldInit {
    pub name: Ident,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Str(String),
    /// `"Hello {name}"`: literal text and expressions, joined as text.
    Interp(Vec<InterpPart>),
    /// `(1, "a")`: two or more values.
    Tuple(Vec<Expr>),
    Bool(bool),
    /// A duration literal, in milliseconds.
    Duration(i64),
    Name(String),
    List(Vec<Expr>),
    Record(Vec<FieldInit>),
    /// `{ ...base, field: value }`: a copy of the record `base` with other
    /// values in some of its fields (since 1.36).
    Update {
        base: Box<Expr>,
        fields: Vec<FieldInit>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
    },
    /// A call. Method calls have a [`ExprKind::Field`] callee.
    Call {
        callee: Box<Expr>,
        type_args: Vec<TypeExpr>,
        args: Vec<Arg>,
    },
    Field {
        target: Box<Expr>,
        name: Ident,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
        /// Written as `if c { a } else { b }` where a value is expected (since
        /// 1.35): the arms are `true` and `false`. Only messages differ.
        from_if: bool,
    },
    /// `await future`
    Await(Box<Expr>),
    /// `["a": 1, "b": 2]`, or `[:]` when empty.
    Map(Vec<(Expr, Expr)>),
    /// `expr?`
    Try(Box<Expr>),
    /// A closure: `|x| x * 2`, `|a: Int, b: Int| { return a + b }`, `|| 1`.
    /// It captures the variables it uses by value when it is created.
    Lambda {
        params: Vec<LambdaParam>,
        body: Box<ArmBody>,
    },
    /// `Shape.Circle(1.0)` or `Priority.High`. The parser reads these as a
    /// field access or method call; the checker rewrites them to this.
    Variant {
        enum_name: String,
        variant: String,
        args: Vec<Expr>,
    },
    /// `value`, checked against the `where` clauses inside the type `ty`
    /// (since 2.2). Never written: the checker wraps values with it where
    /// they enter a variable or parameter whose type has an invariant.
    Checked {
        value: Box<Expr>,
        /// Where in the value the clauses are; never [`Shape::Any`].
        shape: Shape,
        /// What the value is, for the error, e.g. "argument `p` of `f`".
        what: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LambdaParam {
    pub name: Ident,
    pub ty: Option<TypeExpr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: ArmBody,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArmBody {
    Expr(Expr),
    Block(Block),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    Wildcard,
    /// A binding, or the constructor `None` (resolved by name).
    Name(String),
    /// `Some(p)`, `Ok(p)`, `Err(p)`.
    Ctor {
        name: Ident,
        args: Vec<Pattern>,
    },
    /// `Shape.Circle(r)`, `Priority.High`.
    Variant {
        enum_name: Ident,
        variant: Ident,
        args: Vec<Pattern>,
    },
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    /// `(a, _)`: one pattern per tuple element.
    Tuple(Vec<Pattern>),
    /// `"Fri" | "Sat"`: matches when any alternative matches. The
    /// alternatives bind no names.
    Or(Vec<Pattern>),
    /// `90..=100` or `0..10`: an `Int` in the range.
    Range {
        start: i64,
        end: i64,
        inclusive: bool,
    },
}

/// Names of the prelude's value constructors.
pub const CONSTRUCTORS: [&str; 4] = ["Some", "None", "Ok", "Err"];

/// A piece of an interpolated string.
#[derive(Debug, Clone, PartialEq)]
pub enum InterpPart {
    Lit(String),
    Expr(Expr),
}

impl Expr {
    /// A place as text for messages: `s.marks[0]`, `xs[...]`.
    pub fn place_text(&self) -> String {
        match &self.kind {
            ExprKind::Name(n) => n.clone(),
            ExprKind::Field { target, name } => format!("{}.{}", target.place_text(), name.name),
            ExprKind::Index { target, index } => {
                let key = match &index.kind {
                    ExprKind::Int(n) => n.to_string(),
                    ExprKind::Str(s) => format!("{s:?}"),
                    ExprKind::Name(n) => n.clone(),
                    _ => "...".into(),
                };
                format!("{}[{key}]", target.place_text())
            }
            ExprKind::Checked { value, .. } => value.place_text(),
            _ => "...".into(),
        }
    }

    /// The place itself and, when a change to it must be checked against
    /// its type's rules (since 2.3), the shape of its variable.
    pub fn checked_place(&self) -> (&Expr, Option<&Shape>) {
        match &self.kind {
            ExprKind::Checked { value, shape, .. } => (value, Some(shape)),
            _ => (self, None),
        }
    }
}
