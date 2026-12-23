//! `W1004` (since 2.3): mistakes that constants already show, reported by
//! `elomar check` and the editor before the program runs:
//!
//! ```text
//! let p: Percent = 150.0        // not a valid `Percent`
//! divide(1, 0)                  // `requires b != 0` is false
//! ```
//!
//! This runs after checking, when there are no errors, and looks at the
//! places the checker marked and at calls of functions with contracts. A
//! condition is worked out only from literals, operators and a few pure
//! methods; anything else is "not known" and reports nothing, so a warning
//! is always about a value that is certain to break the rule.

use std::collections::{HashMap, HashSet};

use elomar_ast::*;
use elomar_diagnostics::{Diagnostic, Text};

use crate::{Checker, modules, walk};

/// A value known before running.
#[derive(Debug, Clone, PartialEq)]
enum Known {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    List(Vec<Known>),
    Tuple(Vec<Known>),
    Record(Vec<(String, Known)>),
    Option(Option<Box<Known>>),
}

impl Known {
    /// Numbers, booleans and short text, as `print` shows them.
    fn show(&self) -> Option<String> {
        match self {
            Known::Int(n) => Some(n.to_string()),
            Known::Float(x) => Some(format!("{x:?}")),
            Known::Bool(b) => Some(b.to_string()),
            Known::Str(s) if s.chars().count() <= 60 => Some(s.clone()),
            _ => None,
        }
    }
}

/// The names a condition may use: `None` when the value is not known.
type Env<'a> = [(&'a str, Option<Known>)];

/// The value of `e`, if constants alone give it.
fn known(e: &Expr, env: &Env<'_>) -> Option<Known> {
    use Known::*;
    let all = |xs: &[Expr]| {
        xs.iter()
            .map(|x| known(x, env))
            .collect::<std::option::Option<Vec<_>>>()
    };
    Some(match &e.kind {
        ExprKind::Int(n) => Int(*n),
        ExprKind::Float(x) => Float(*x),
        ExprKind::Bool(b) => Bool(*b),
        ExprKind::Str(s) => Str(s.clone()),
        ExprKind::Checked { value, .. } => known(value, env)?,
        ExprKind::Name(n) => match env.iter().rev().find(|(name, _)| name == n) {
            Some((_, v)) => v.clone()?,
            None if n == "None" => Option(None),
            None => return None,
        },
        ExprKind::List(xs) => List(all(xs)?),
        ExprKind::Tuple(xs) => Tuple(all(xs)?),
        ExprKind::Record(fs) => Record(
            fs.iter()
                .map(|f| Some((f.name.name.clone(), known(&f.value, env)?)))
                .collect::<std::option::Option<_>>()?,
        ),
        ExprKind::Unary { op, expr } => match (op, known(expr, env)?) {
            (UnaryOp::Neg, Int(n)) => Int(n.checked_neg()?),
            (UnaryOp::Neg, Float(x)) => Float(-x),
            (UnaryOp::Not, Bool(b)) => Bool(!b),
            _ => return None,
        },
        ExprKind::Binary { op, lhs, rhs } => binary(*op, known(lhs, env), known(rhs, env))?,
        ExprKind::Field { target, name } => match (known(target, env)?, name.name.as_str()) {
            (Record(fs), f) => fs.into_iter().find(|(n, _)| n == f)?.1,
            (Str(s), "length") => Int(s.chars().count() as i64),
            (List(xs), "length") => Int(xs.len() as i64),
            _ => return None,
        },
        ExprKind::Call { callee, args, .. } => {
            let args: Vec<Known> = args
                .iter()
                .map(|a| known(&a.value, env))
                .collect::<std::option::Option<_>>()?;
            match &callee.kind {
                ExprKind::Name(n) if n == "Some" => {
                    Option(Some(Box::new(args.into_iter().next()?)))
                }
                ExprKind::Field { target, name } => method(known(target, env)?, &name.name, &args)?,
                _ => return None,
            }
        }
        _ => return None,
    })
}

fn binary(op: BinOp, l: Option<Known>, r: Option<Known>) -> Option<Known> {
    use Known::*;
    // One side is enough for these when it decides the answer.
    match (op, &l, &r) {
        (BinOp::And, Some(Bool(false)), _) | (BinOp::And, _, Some(Bool(false))) => {
            return Some(Bool(false));
        }
        (BinOp::Or, Some(Bool(true)), _) | (BinOp::Or, _, Some(Bool(true))) => {
            return Some(Bool(true));
        }
        _ => {}
    }
    // An `Int` next to a `Float` is promoted; `/` always gives a `Float`.
    let (l, r) = match (l?, r?) {
        (Int(a), Float(b)) => (Float(a as f64), Float(b)),
        (Float(a), Int(b)) => (Float(a), Float(b as f64)),
        (Int(a), Int(b)) if op == BinOp::Div => (Float(a as f64), Float(b as f64)),
        pair => pair,
    };
    let order = match (&l, &r) {
        (Int(a), Int(b)) => a.partial_cmp(b),
        (Float(a), Float(b)) => a.partial_cmp(b),
        _ => None,
    };
    Some(match op {
        BinOp::And => Bool(l == Bool(true) && r == Bool(true)),
        BinOp::Or => Bool(l == Bool(true) || r == Bool(true)),
        BinOp::Eq | BinOp::Ne => {
            if std::mem::discriminant(&l) != std::mem::discriminant(&r) {
                return None;
            }
            Bool((l == r) == (op == BinOp::Eq))
        }
        BinOp::Lt => Bool(order?.is_lt()),
        BinOp::Le => Bool(order?.is_le()),
        BinOp::Gt => Bool(order?.is_gt()),
        BinOp::Ge => Bool(order?.is_ge()),
        _ => match (l, r) {
            (Int(a), Int(b)) => Int(match op {
                BinOp::Add => a.checked_add(b)?,
                BinOp::Sub => a.checked_sub(b)?,
                BinOp::Mul => a.checked_mul(b)?,
                BinOp::IntDiv => a.checked_div(b)?,
                BinOp::Rem => a.checked_rem(b)?,
                _ => return None,
            }),
            (Float(a), Float(b)) => {
                let x = match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => a / b,
                    _ => return None,
                };
                Float(Some(x).filter(|x| x.is_finite())?)
            }
            _ => return None,
        },
    })
}

fn method(v: Known, name: &str, args: &[Known]) -> Option<Known> {
    use Known::*;
    Some(Bool(match (&v, name, args) {
        (Str(s), "is_empty", []) => s.is_empty(),
        (List(xs), "is_empty", []) => xs.is_empty(),
        (Str(s), "contains", [Str(x)]) => s.contains(x.as_str()),
        (Str(s), "starts_with", [Str(x)]) => s.starts_with(x.as_str()),
        (Str(s), "ends_with", [Str(x)]) => s.ends_with(x.as_str()),
        (List(xs), "contains", [x]) => xs.contains(x),
        (Option(x), "is_some", []) => x.is_some(),
        (Option(x), "is_none", []) => x.is_none(),
        _ => return None,
    }))
}

/// A part of a value that breaks a type's rule.
struct Bad {
    span: Span,
    ty: String,
    fact: String,
    clause: Span,
}

/// "`requires b != 0` is false (b = 0): no zero"
fn fact(c: &Contract, env: &Env<'_>) -> String {
    let mut used = HashSet::new();
    walk::exprs(&mut c.cond.clone(), &mut |e| {
        if let ExprKind::Name(n) = &e.kind {
            used.insert(n.clone());
        }
    });
    let values: Vec<String> = env
        .iter()
        .filter(|(n, _)| used.contains(*n))
        .filter_map(|(n, v)| Some(format!("{n} = {}", v.as_ref()?.show()?)))
        .collect();
    let mut text = format!("`{} {}` is false", c.kind.keyword(), c.text);
    if !values.is_empty() {
        text.push_str(&format!(" ({})", values.join(", ")));
    }
    if let Some(Expr {
        kind: ExprKind::Str(m),
        ..
    }) = &c.message
    {
        text.push_str(": ");
        text.push_str(m);
    }
    text
}

struct Finder {
    /// The clauses of each type that has some.
    rules: HashMap<String, Vec<Contract>>,
    /// Parameters and contracts of each function that has some.
    fns: HashMap<String, (Vec<String>, Vec<Contract>)>,
    /// Calls of a local variable that has a function's name.
    local_calls: HashSet<(u32, u32)>,
    out: Vec<Diagnostic>,
}

impl Finder {
    /// The first part of `e` that is certain to break a rule in `shape`.
    fn bad(&self, e: &Expr, shape: &Shape) -> Option<Bad> {
        match (shape, &e.kind) {
            (_, ExprKind::Checked { value, .. }) => self.bad(value, shape),
            (Shape::Where(name, inner), _) => {
                if let Some(b) = self.bad(e, inner) {
                    return Some(b);
                }
                let env = [("self", Some(known(e, &[])?))];
                let c = self
                    .rules
                    .get(name)?
                    .iter()
                    .find(|c| known(&c.cond, &env) == Some(Known::Bool(false)))?;
                Some(Bad {
                    span: e.span,
                    ty: modules::base_name(name).to_string(),
                    fact: fact(c, &env),
                    clause: c.span,
                })
            }
            (Shape::List(a), ExprKind::List(xs)) => xs.iter().find_map(|x| self.bad(x, a)),
            (Shape::Tuple(ss), ExprKind::Tuple(xs)) => {
                ss.iter().zip(xs).find_map(|(s, x)| self.bad(x, s))
            }
            (Shape::Record(ss), ExprKind::Record(fs)) => fs.iter().find_map(|f| {
                let (_, s) = ss.iter().find(|(n, _)| *n == f.name.name)?;
                self.bad(&f.value, s)
            }),
            (Shape::Map(k, a), ExprKind::Map(entries)) => entries
                .iter()
                .find_map(|(key, x)| self.bad(key, k).or_else(|| self.bad(x, a))),
            (_, ExprKind::Call { callee, args, .. }) => {
                let ExprKind::Name(ctor) = &callee.kind else {
                    return None;
                };
                let inner = match (shape, ctor.as_str()) {
                    (Shape::Option(a), "Some") | (Shape::Result(a, _), "Ok") => a,
                    (Shape::Result(_, a), "Err") => a,
                    _ => return None,
                };
                self.bad(&args.first()?.value, inner)
            }
            _ => None,
        }
    }

    /// `W1004` when `e`, about to go where `shape` is checked, breaks it.
    fn value(&mut self, e: &Expr, shape: &Shape) {
        if let Some(b) = self.bad(e, shape) {
            self.out.push(
                Diagnostic::warning(
                    "W1004",
                    b.span,
                    Text::new(format!("this value is not a valid `{}`", b.ty)),
                )
                .with_note(b.clause, Text::new(b.fact))
                .with_hint(Text::new(
                    "the program stops with `R0015` when it gets here",
                )),
            );
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Checked { value, shape, .. } => self.value(value, shape),
            ExprKind::Call { callee, args, .. } => match &callee.kind {
                ExprKind::Name(n) => {
                    let key = (callee.span.start, callee.span.end);
                    if !self.local_calls.contains(&key) {
                        self.call(n, args, callee.span);
                    }
                }
                ExprKind::Field { target, name } => {
                    // `xs.push(v)` on a place whose values are checked.
                    let (place, Some(shape)) = target.checked_place() else {
                        return;
                    };
                    let added = match name.name.as_str() {
                        "push" | "add" => args.first(),
                        "insert" => args.last(),
                        _ => None,
                    };
                    if let (Some(a), Some(s)) = (added, shape.along(place).last())
                        && let Shape::List(elem) | Shape::Set(elem) = s.inside()
                    {
                        self.value(&a.value, elem);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// A call of the function `name`: its arguments' types, then its
    /// `requires`.
    fn call(&mut self, name: &str, args: &[Arg], span: Span) {
        let Some((params, contracts)) = self.fns.get(name).cloned() else {
            return;
        };
        let given = |p: &str| {
            args.iter().enumerate().find_map(|(i, a)| {
                let this = match &a.name {
                    Some(id) => id.name == p,
                    None => params.get(i).is_some_and(|n| n == p),
                };
                this.then_some(&a.value)
            })
        };
        let env: Vec<(&str, Option<Known>)> = params
            .iter()
            .map(|p| (p.as_str(), given(p).and_then(|e| known(e, &[]))))
            .collect();
        for c in contracts
            .iter()
            .filter(|c| c.kind == ContractKind::Requires)
        {
            if let ExprKind::Checked { value, shape, .. } = &c.cond.kind {
                if let ExprKind::Name(p) = &value.kind
                    && let Some(e) = given(p)
                {
                    self.value(e, shape);
                }
            } else if known(&c.cond, &env) == Some(Known::Bool(false)) {
                self.out.push(
                    Diagnostic::warning(
                        "W1004",
                        span,
                        Text::new(format!(
                            "this call breaks a contract of `{}`",
                            modules::base_name(name)
                        )),
                    )
                    .with_note(c.span, Text::new(fact(c, &env)))
                    .with_hint(Text::new(
                        "the program stops with `R0014` when it gets here",
                    )),
                );
                return;
            }
        }
    }

    /// Returned values and assignments, outside closures.
    fn block(&mut self, b: &Block, ret: Option<&Shape>) {
        for s in &b.stmts {
            self.stmt(s, ret);
        }
    }

    fn stmt(&mut self, s: &Stmt, ret: Option<&Shape>) {
        match &s.kind {
            StmtKind::Return(Some(e)) => {
                if let Some(shape) = ret {
                    self.value(e, shape);
                }
            }
            StmtKind::Assign {
                target,
                op: AssignOp::Set,
                value,
            } => {
                if let (place, Some(shape)) = target.checked_place()
                    && let Some(own) = shape.along(place).last()
                {
                    self.value(value, own);
                }
            }
            StmtKind::If {
                then, otherwise, ..
            } => {
                self.block(then, ret);
                match otherwise {
                    Some(Else::Block(b)) => self.block(b, ret),
                    Some(Else::If(s)) => self.stmt(s, ret),
                    None => {}
                }
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } => self.block(body, ret),
            StmtKind::Block(b) => self.block(b, ret),
            _ => {}
        }
    }
}

impl Checker {
    /// Reports constants that are certain to break a rule or a contract.
    pub(crate) fn check_constants(&mut self, program: &mut Program) {
        if self.diags.iter().any(Diagnostic::is_error) {
            return;
        }
        let mut finder = Finder {
            rules: HashMap::new(),
            fns: HashMap::new(),
            local_calls: std::mem::take(&mut self.local_calls),
            out: Vec::new(),
        };
        for item in &program.items {
            match item {
                Item::Type(t) if !t.invariants.is_empty() => {
                    finder
                        .rules
                        .insert(t.name.name.clone(), t.invariants.clone());
                }
                Item::Fn(f) if !f.contracts.is_empty() => {
                    let params = f.params.iter().map(|p| p.name.name.clone()).collect();
                    finder
                        .fns
                        .insert(f.name.name.clone(), (params, f.contracts.clone()));
                }
                _ => {}
            }
        }
        if finder.rules.is_empty() && finder.fns.is_empty() {
            return;
        }
        for item in &mut program.items {
            match item {
                Item::Const(c) => walk::exprs(&mut c.value, &mut |e| finder.expr(e)),
                Item::Fn(f) => {
                    let ret = f
                        .contracts
                        .iter()
                        .find_map(|c| match (&c.kind, &c.cond.kind) {
                            (ContractKind::Ensures, ExprKind::Checked { shape, .. }) => {
                                Some(shape.clone())
                            }
                            _ => None,
                        });
                    finder.block(&f.body, ret.as_ref());
                    walk::exprs_in_block(&mut f.body, &mut |e| finder.expr(e));
                }
                _ => {}
            }
        }
        // A trait's default body is checked once for each `impl`.
        let mut seen = HashSet::new();
        finder
            .out
            .retain(|d| seen.insert((d.label.span.start, d.label.span.end)));
        finder.out.sort_by_key(|d| d.label.span.start);
        self.diags.append(&mut finder.out);
    }
}
