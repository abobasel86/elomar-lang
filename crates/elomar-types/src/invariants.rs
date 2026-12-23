//! Types with `where` clauses (since 2.2):
//!
//! ```text
//! type Percent = Float where self >= 0.0 && self <= 100.0
//! ```
//!
//! The clauses are checked here like a contract's condition: a `Bool` over
//! `self`, with no effects and no `await`. Then every place a value enters
//! a variable, parameter or result whose written type holds such a type is
//! marked for the run time: `let` and `=` values are wrapped in
//! [`ExprKind::Checked`], and functions get `requires`/`ensures` clauses
//! made of it. A [`Shape`] says where in the value the clauses are, so a
//! `List<Percent>` checks each element.

use std::collections::{HashMap, HashSet};

use elomar_ast::*;

use crate::ty::Ty;
use crate::{Checker, modules};

/// A variant's name and its fields' written types.
type Variant = (String, Vec<TypeExpr>);

/// What the checker remembers about written types, to build shapes.
#[derive(Default)]
pub(crate) struct Decls {
    /// Every `type`: its parameters and written type, by full name.
    aliases: HashMap<String, (Vec<String>, TypeExpr)>,
    /// Types that have `where` clauses, by full name, with the clauses as
    /// written (for hover).
    pub(crate) clauses: HashMap<String, Vec<String>>,
    /// Every user enum: its parameters and each variant's written fields.
    enums: HashMap<String, (Vec<String>, Vec<Variant>)>,
    /// Enums whose values can hold a type with clauses.
    needy: HashSet<String>,
}

impl Checker {
    /// Records the written types of every `type` and `enum`.
    pub(crate) fn collect_invariant_decls(&mut self, program: &Program) {
        for item in &program.items {
            match item {
                Item::Type(t) => {
                    let params = t.type_params.iter().map(|p| p.name.clone()).collect();
                    self.decls
                        .aliases
                        .insert(t.name.name.clone(), (params, t.ty.clone()));
                    if !t.invariants.is_empty() {
                        let texts = t
                            .invariants
                            .iter()
                            .map(|c| format!("where {}", c.text))
                            .collect();
                        self.decls.clauses.insert(t.name.name.clone(), texts);
                    }
                }
                Item::Enum(e) => {
                    let params = e.type_params.iter().map(|p| p.name.clone()).collect();
                    let variants = e
                        .variants
                        .iter()
                        .map(|v| (v.name.name.clone(), v.fields.clone()))
                        .collect();
                    self.decls
                        .enums
                        .insert(e.name.name.clone(), (params, variants));
                }
                _ => {}
            }
        }
    }

    /// Checks each type's `where` clauses: a `Bool` over `self` (the value,
    /// of the type's own written type) with no effects and no `await`; the
    /// message is a string. Then works out which enums need checking.
    pub(crate) fn check_invariant_clauses(&mut self, program: &mut Program) {
        for item in &mut program.items {
            let Item::Type(t) = item else { continue };
            if t.invariants.is_empty() {
                continue;
            }
            self.enter_module_of(&t.name.name);
            let ty = self.aliases.get(&t.name.name).cloned().unwrap_or(Ty::Error);
            let params = self
                .alias_params
                .get(&t.name.name)
                .cloned()
                .unwrap_or_default();
            let saved_params = std::mem::replace(&mut self.type_params, params);
            let saved_usage = std::mem::take(&mut self.usage);
            let saved_async = std::mem::replace(&mut self.in_async, false);
            self.in_contract = true;
            for c in &mut t.invariants {
                self.push_scope();
                let this = Ident {
                    name: "self".into(),
                    span: c.span,
                };
                self.declare(&this, ty.clone(), false, true);
                self.check_condition(&mut c.cond);
                if let Some(m) = &mut c.message {
                    self.check_expr_against(m, &Ty::Str);
                }
                self.pop_scope();
                let usage = std::mem::take(&mut self.usage);
                self.contract_usage.push((c.cond.span, usage));
                let pending = std::mem::take(&mut self.pending_values);
                self.fill_pending_values(pending, &mut |visit| {
                    crate::walk::exprs(&mut c.cond, visit);
                });
            }
            self.in_contract = false;
            self.in_async = saved_async;
            self.usage = saved_usage;
            self.type_params = saved_params;
        }
        self.scopes_mod.current.clear();
        self.find_needy_enums(program);
    }

    /// Fills [`Program::enum_shapes`] with the enums whose values may hold
    /// a type with clauses (directly, through another enum, or through a
    /// type parameter).
    fn find_needy_enums(&mut self, program: &mut Program) {
        let names: Vec<String> = self.decls.enums.keys().cloned().collect();
        let mut raw: HashMap<String, Vec<(String, Vec<Shape>)>> = HashMap::new();
        for name in &names {
            let (params, variants) = self.decls.enums[name].clone();
            self.enter_module_of(name);
            let env: Vec<(String, Shape)> = params
                .iter()
                .enumerate()
                .map(|(i, p)| (p.clone(), Shape::Param(i)))
                .collect();
            let shapes = variants
                .iter()
                .map(|(v, fields)| {
                    let fs = fields.iter().map(|f| self.raw_shape(f, &env, 0)).collect();
                    (v.clone(), fs)
                })
                .collect();
            raw.insert(name.clone(), shapes);
        }
        self.scopes_mod.current.clear();
        // An enum is needy when a field holds a clause, or a needy enum.
        loop {
            let mut changed = false;
            for (name, variants) in &raw {
                if self.decls.needy.contains(name) {
                    continue;
                }
                let needy = variants
                    .iter()
                    .flat_map(|(_, fs)| fs)
                    .any(|s| self.has_clause(s));
                if needy {
                    self.decls.needy.insert(name.clone());
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (name, variants) in raw {
            let variants: Vec<(String, Vec<Shape>)> = variants
                .into_iter()
                .map(|(v, fs)| (v, fs.into_iter().map(|s| self.simplify(s)).collect()))
                .collect();
            if variants.iter().flat_map(|(_, fs)| fs).any(|s| !s.is_any()) {
                program.enum_shapes.insert(name, variants);
            }
        }
    }

    /// Whether `s` holds a clause, not counting type parameters.
    fn has_clause(&self, s: &Shape) -> bool {
        match s {
            Shape::Any | Shape::Param(_) => false,
            Shape::Where(..) => true,
            Shape::List(a) | Shape::Set(a) | Shape::Option(a) => self.has_clause(a),
            Shape::Result(a, b) | Shape::Map(a, b) => self.has_clause(a) || self.has_clause(b),
            Shape::Tuple(xs) => xs.iter().any(|x| self.has_clause(x)),
            Shape::Record(fs) => fs.iter().any(|(_, x)| self.has_clause(x)),
            Shape::Enum(n, args) => {
                self.decls.needy.contains(n) || args.iter().any(|a| self.has_clause(a))
            }
        }
    }

    /// The shape of the written type `t`, in the current module: where the
    /// clauses are in a value of it. [`Shape::Any`] when there are none.
    pub(crate) fn shape_of(&mut self, t: &TypeExpr) -> Shape {
        if self.decls.clauses.is_empty() {
            return Shape::Any;
        }
        let s = self.raw_shape(t, &[], 0);
        self.simplify(s)
    }

    /// The shape of `t` before removing the parts with nothing to check.
    /// `env` gives the shapes of the type parameters in scope.
    fn raw_shape(&mut self, t: &TypeExpr, env: &[(String, Shape)], depth: u32) -> Shape {
        if depth > 32 {
            return Shape::Any;
        }
        match &t.kind {
            TypeExprKind::Named { name, args } => {
                if args.is_empty()
                    && let Some((_, s)) = env.iter().find(|(p, _)| *p == name.name)
                {
                    return s.clone();
                }
                if self.type_params.contains(&name.name) {
                    return Shape::Any;
                }
                let args: Vec<Shape> = args
                    .iter()
                    .map(|a| self.raw_shape(a, env, depth + 1))
                    .collect();
                let Some(full) = self.resolve_type_name(name, false) else {
                    return Shape::Any;
                };
                if let Some((params, written)) = self.decls.aliases.get(&full).cloned() {
                    let inner_env: Vec<(String, Shape)> = params
                        .into_iter()
                        .zip(args.into_iter().chain(std::iter::repeat(Shape::Any)))
                        .collect();
                    let saved = std::mem::replace(
                        &mut self.scopes_mod.current,
                        modules::module_of(&full).to_string(),
                    );
                    let saved_params = std::mem::take(&mut self.type_params);
                    let inner = self.raw_shape(&written, &inner_env, depth + 1);
                    self.type_params = saved_params;
                    self.scopes_mod.current = saved;
                    return if self.decls.clauses.contains_key(&full) {
                        Shape::Where(full, Box::new(inner))
                    } else {
                        inner
                    };
                }
                if self.decls.enums.contains_key(&full) {
                    return Shape::Enum(full, args);
                }
                let mut args = args.into_iter();
                let mut next = || Box::new(args.next().unwrap_or(Shape::Any));
                match modules::base_name(&full) {
                    "List" => Shape::List(next()),
                    "Set" => Shape::Set(next()),
                    "Option" => Shape::Option(next()),
                    "Result" => {
                        let ok = next();
                        Shape::Result(ok, next())
                    }
                    "Map" => {
                        let k = next();
                        Shape::Map(k, next())
                    }
                    _ => Shape::Any,
                }
            }
            TypeExprKind::Record(fields) => Shape::Record(
                fields
                    .iter()
                    .map(|(n, t)| (n.name.clone(), self.raw_shape(t, env, depth + 1)))
                    .collect(),
            ),
            TypeExprKind::Tuple(items) => Shape::Tuple(
                items
                    .iter()
                    .map(|t| self.raw_shape(t, env, depth + 1))
                    .collect(),
            ),
            TypeExprKind::Fn { .. } => Shape::Any,
        }
    }

    /// Removes the parts of `s` with nothing to check.
    fn simplify(&self, s: Shape) -> Shape {
        let boxed = |s: Box<Shape>| Box::new(self.simplify(*s));
        let s = match s {
            Shape::Where(n, inner) => return Shape::Where(n, boxed(inner)),
            Shape::Param(i) => return Shape::Param(i),
            Shape::Any => Shape::Any,
            Shape::List(a) => Shape::List(boxed(a)),
            Shape::Set(a) => Shape::Set(boxed(a)),
            Shape::Option(a) => Shape::Option(boxed(a)),
            Shape::Result(a, b) => Shape::Result(boxed(a), boxed(b)),
            Shape::Map(a, b) => Shape::Map(boxed(a), boxed(b)),
            Shape::Tuple(xs) => Shape::Tuple(xs.into_iter().map(|x| self.simplify(x)).collect()),
            Shape::Record(fs) => {
                Shape::Record(fs.into_iter().map(|(n, x)| (n, self.simplify(x))).collect())
            }
            Shape::Enum(n, args) => {
                let args: Vec<Shape> = args.into_iter().map(|a| self.simplify(a)).collect();
                if !self.decls.needy.contains(&n) && args.iter().all(Shape::is_any) {
                    return Shape::Any;
                }
                return Shape::Enum(n, args);
            }
        };
        let empty = match &s {
            Shape::List(a) | Shape::Set(a) | Shape::Option(a) => a.is_any(),
            Shape::Result(a, b) | Shape::Map(a, b) => a.is_any() && b.is_any(),
            Shape::Tuple(xs) => xs.iter().all(Shape::is_any),
            Shape::Record(fs) => fs.iter().all(|(_, x)| x.is_any()),
            _ => true,
        };
        if empty { Shape::Any } else { s }
    }

    /// Adds `requires` and `ensures` clauses for the parameters and the
    /// result of `f` whose types have `where` clauses, before the written
    /// ones (which may rely on them).
    pub(crate) fn guard_fn(&mut self, f: &mut FnDecl) {
        if self.decls.clauses.is_empty() {
            return;
        }
        let name = modules::base_name(&f.name.name).to_string();
        let saved = std::mem::replace(
            &mut self.type_params,
            f.type_params.iter().map(|t| t.name.clone()).collect(),
        );
        let mut added = Vec::new();
        for p in &f.params {
            let shape = self.shape_of(&p.ty);
            if shape.is_any() {
                continue;
            }
            added.push(guard(
                ContractKind::Requires,
                &p.name.name,
                shape,
                format!("argument `{}` of `{name}`", p.name.name),
                p.name.span,
            ));
        }
        if let Some(ret) = f.ret.as_ref().filter(|_| !f.is_async) {
            let shape = self.shape_of(ret);
            if !shape.is_any() {
                added.push(guard(
                    ContractKind::Ensures,
                    "result",
                    shape,
                    format!("the value `{name}` returned"),
                    ret.span,
                ));
            }
        }
        self.type_params = saved;
        if !added.is_empty() {
            added.append(&mut f.contracts);
            f.contracts = added;
        }
    }

    /// Wraps `value` in [`ExprKind::Checked`] when `shape` has clauses.
    pub(crate) fn wrap_checked(value: &mut Expr, shape: Shape, what: String) {
        if shape.is_any() {
            return;
        }
        let span = value.span;
        let inner = std::mem::replace(
            value,
            Expr {
                kind: ExprKind::Bool(false),
                span,
            },
        );
        *value = Expr {
            kind: ExprKind::Checked {
                value: Box::new(inner),
                shape,
                what,
            },
            span,
        };
    }

    /// Wraps `place`, which is about to change, in [`ExprKind::Checked`]
    /// with its variable's shape, when the change can break a rule: one
    /// inside the place, or one of a value the place is part of.
    pub(crate) fn mark_place(&self, place: &mut Expr) {
        let Some((root, _)) = crate::expr::place_root(place) else {
            return;
        };
        let Some(shape) = self.lookup_local(root).map(|l| l.shape.clone()) else {
            return;
        };
        let along = shape.along(place);
        let own_rules = along.iter().any(|s| matches!(s, Shape::Where(..)));
        // `m[k] = v` may add a key.
        let key_rules = matches!(&along[..], [.., around, _]
            if matches!(around.inside(), Shape::Map(k, _) if !k.is_any()));
        if own_rules || key_rules || along.last().is_some_and(|s| !s.is_any()) {
            Self::wrap_checked(place, shape, String::new());
        }
    }

    /// Remembers the shape of `T` in `ai.infer<T>` or `json.parse<T>`,
    /// before `T` is rewritten with its aliases expanded.
    pub(crate) fn note_data_shape(&mut self, t: &TypeExpr) {
        let shape = self.shape_of(t);
        if !shape.is_any() {
            self.data_shapes.insert((t.span.start, t.span.end), shape);
        }
    }

    /// Hover text: the clauses of the type named `name`, one per line.
    pub(crate) fn clauses_of(&self, name: &str) -> Option<&[String]> {
        self.decls.clauses.get(name).map(Vec::as_slice)
    }
}

/// A clause that checks the parameter (or `result`) named `var`.
fn guard(kind: ContractKind, var: &str, shape: Shape, what: String, span: Span) -> Contract {
    Contract {
        kind,
        cond: Expr {
            kind: ExprKind::Checked {
                value: Box::new(Expr {
                    kind: ExprKind::Name(var.to_string()),
                    span,
                }),
                shape,
                what,
            },
            span,
        },
        message: None,
        text: String::new(),
        span,
    }
}

/// `p += x` on a variable whose type has clauses becomes `p = p + x`, so
/// the new value can be checked.
pub(crate) fn as_binary(op: AssignOp) -> Option<BinOp> {
    Some(match op {
        AssignOp::Set => return None,
        AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        AssignOp::Div => BinOp::Div,
    })
}
