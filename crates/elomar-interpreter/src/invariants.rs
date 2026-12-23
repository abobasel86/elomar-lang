//! Checking values against `where` clauses (since 2.2).
//!
//! The checker marks where values must be checked with
//! [`ExprKind::Checked`] and gives a [`Shape`] that says where in the value
//! the clauses are. A broken clause is `R0015`.

use std::rc::Rc;

use elomar_ast::*;
use elomar_diagnostics::{Span, Text};

use crate::value::Value;
use crate::{
    CONTRACT_VALUE_CHARS, Contracts, Exec, Interpreter, MapKey, RuntimeError, Step, contracts,
};

/// How a place changed (since 2.3).
pub(crate) enum Change {
    /// `place = v`: the whole value is new.
    Set,
    /// `place.push(v)`, `place.pop()`...: only these values are new.
    Added(Vec<Value>),
}

impl Change {
    /// What the method `method` puts into its collection.
    pub(crate) fn by_method(target: &Expr, method: &str, args: &[Value]) -> Change {
        if target.checked_place().1.is_none() {
            return Change::Set; // Not looked at.
        }
        Change::Added(match method {
            "push" | "add" => args.first().cloned().into_iter().collect(),
            "insert" => args.last().cloned().into_iter().collect(),
            _ => Vec::new(),
        })
    }
}

/// A value that makes a type's clause false.
pub(crate) struct Broken<'p> {
    /// The type's full name.
    ty: &'p str,
    clause: &'p Contract,
    /// The part of the value that is not valid.
    value: Value,
    message: Option<String>,
    /// The value is inside the checked one (an element, a field).
    nested: bool,
}

impl Broken<'_> {
    /// `R0015` at `span`: "`what` is not a valid `Percent`".
    pub(crate) fn error(&self, what: &str, span: Span) -> RuntimeError {
        let ty = self.ty.rsplit('.').next().unwrap_or(self.ty);
        let mut err = RuntimeError::new(
            "R0015",
            span,
            Text::new(match self.nested {
                false => format!("{what} is not a valid `{ty}`"),
                true => format!("{what} holds a value that is not a valid `{ty}`"),
            }),
        );
        let mut text = self.value.to_string();
        if text.chars().count() > CONTRACT_VALUE_CHARS {
            text = text.chars().take(CONTRACT_VALUE_CHARS).collect::<String>() + "...";
        }
        let mut fact = format!("`where {}` is false (self = {text})", self.clause.text);
        if let Some(m) = &self.message {
            fact.push_str(": ");
            fact.push_str(m);
        }
        err.notes.push((self.clause.span, Text::new(fact)));
        err
    }
}

impl<'p> Interpreter<'p, '_> {
    /// The value of `Checked { value, shape, what }`: `v`, once it is known
    /// to satisfy the clauses in `shape`.
    pub(crate) fn checked(
        &mut self,
        v: Value,
        shape: &'p Shape,
        what: &str,
        span: Span,
    ) -> Exec<Value> {
        if contracts() == Contracts::Off {
            return Ok(v);
        }
        if let Some(b) = self.broken(&v, shape, &[])? {
            return Err(b.error(what, span).into());
        }
        Ok(v)
    }

    /// Checks a change made in place: `place` is reached from the variable
    /// holding `root` through `steps`, and `shape` is the variable's. Only
    /// what is new is checked, then the rules of each value the place is
    /// part of, innermost first, so that adding to a long list stays fast.
    pub(crate) fn check_place(
        &mut self,
        root: Value,
        steps: &[Step<'_>],
        place: &Expr,
        shape: &Shape,
        change: Change,
        span: Span,
    ) -> Exec<()> {
        let shapes = shape.along(place);
        let mut values = vec![root];
        for step in steps {
            let next = match (step, values.last()) {
                (Step::Field(name), Some(Value::Record(fields))) => fields
                    .iter()
                    .find(|(n, _)| &**n == *name)
                    .map(|(_, v)| v.clone()),
                (Step::Index(Value::Int(n), _), Some(Value::List(items))) => {
                    usize::try_from(*n).ok().and_then(|i| items.get(i)).cloned()
                }
                (Step::Index(key, _), Some(Value::Map(entries))) => {
                    entries.get(&MapKey::from_value(key)).cloned()
                }
                _ => None,
            };
            let Some(next) = next else { return Ok(()) };
            values.push(next);
        }
        // The place and each value around it, as written.
        let mut exprs = vec![place];
        while let ExprKind::Field { target, .. } | ExprKind::Index { target, .. } =
            &exprs[exprs.len() - 1].kind
        {
            exprs.push(target);
        }
        let mut rest = shapes.iter().zip(&values).rev().zip(&exprs);
        if let Some(((shape, value), _)) = rest.clone().next() {
            match change {
                Change::Set => {
                    if let Some(b) = self.broken(value, shape, &[])? {
                        let what = format!("the value of `{}`", place.place_text());
                        return Err(b.error(&what, span).into());
                    }
                    // `m[k] = v` may add the key.
                    if let [.., around, _] = shapes[..]
                        && let Shape::Map(k, _) = around.inside()
                        && let Some(Step::Index(key, _)) = steps.last()
                        && let Some(b) = self.broken(key, k, &[])?
                    {
                        let what = format!("a key of `{}`", exprs[1].place_text());
                        return Err(b.error(&what, span).into());
                    }
                    rest.next();
                }
                Change::Added(items) => {
                    if let Shape::List(a) | Shape::Set(a) = shape.inside() {
                        for x in &items {
                            if let Some(b) = self.broken(x, a, &[])? {
                                let what = format!("the value added to `{}`", place.place_text());
                                return Err(b.error(&what, span).into());
                            }
                        }
                    }
                }
            }
        }
        for ((shape, value), e) in rest {
            // A type made of another one checks the inner rules first.
            let mut names = Vec::new();
            let mut s = *shape;
            while let Shape::Where(name, inner) = s {
                names.push(name);
                s = inner;
            }
            for name in names.into_iter().rev() {
                if let Some(b) = self.clauses(name, value)? {
                    let what = format!("the value of `{}`", e.place_text());
                    return Err(b.error(&what, span).into());
                }
            }
        }
        Ok(())
    }

    /// `v`, an `Ok` answer from a model (`ai`) or parsed JSON, checked
    /// against `shape`: a value that breaks a clause becomes an
    /// `AIError.InvalidStructuredOutput` or a `JsonError.TypeMismatch`.
    /// Checked even with `--contracts=off`: the value comes from outside.
    pub(crate) fn check_answer(
        &mut self,
        v: Value,
        shape: Option<&Shape>,
        ai: bool,
    ) -> Exec<Value> {
        let (Some(shape), Value::Result(Ok(x))) = (shape, &v) else {
            return Ok(v);
        };
        let x = Rc::clone(x);
        let Some(b) = self.broken(&x, shape, &[])? else {
            return Ok(v);
        };
        let what = if ai { "the model's answer" } else { "the JSON" };
        let e = b.error(what, Span::default());
        let mut text = e.message.en.clone();
        if let Some((_, fact)) = e.notes.first() {
            text.push_str(": ");
            text.push_str(&fact.en);
        }
        Ok(if ai {
            let err = elomar_ai_core::AiError::new(
                elomar_ai_core::AiErrorKind::InvalidStructuredOutput,
                text,
            );
            Value::Result(Err(Rc::new(crate::ai::ai_error_value(&err))))
        } else {
            crate::stdlib::error_value("JsonError", "TypeMismatch", text)
        })
    }

    /// The first part of `v` that breaks a clause in `shape`, if any. `env`
    /// gives the shapes of [`Shape::Param`] inside an enum's fields.
    pub(crate) fn broken(
        &mut self,
        v: &Value,
        shape: &Shape,
        env: &[Shape],
    ) -> Exec<Option<Broken<'p>>> {
        let found = self.broken_in(v, shape, env)?;
        let container = !matches!(shape, Shape::Where(..) | Shape::Param(_) | Shape::Any);
        Ok(found.map(|mut b| {
            b.nested |= container;
            b
        }))
    }

    fn broken_in(&mut self, v: &Value, shape: &Shape, env: &[Shape]) -> Exec<Option<Broken<'p>>> {
        match (shape, v) {
            (Shape::Any, _) => Ok(None),
            (Shape::Param(i), _) => match env.get(*i) {
                Some(s) => self.broken(v, &s.clone(), &[]),
                None => Ok(None),
            },
            (Shape::Where(name, inner), _) => {
                // A container inside marks the part it found as nested.
                if let Some(b) = self.broken(v, inner, env)? {
                    return Ok(Some(b));
                }
                self.clauses(name, v)
            }
            (Shape::List(a), Value::List(items)) => {
                for x in items.iter() {
                    if let Some(b) = self.broken(x, a, env)? {
                        return Ok(Some(b));
                    }
                }
                Ok(None)
            }
            (Shape::Set(a), Value::Set(items)) => {
                for k in items.iter() {
                    if let Some(b) = self.broken(&k.to_value(), a, env)? {
                        return Ok(Some(b));
                    }
                }
                Ok(None)
            }
            (Shape::Map(k, a), Value::Map(items)) => {
                for (key, x) in items.iter() {
                    if let Some(b) = self.broken(&key.to_value(), k, env)? {
                        return Ok(Some(b));
                    }
                    if let Some(b) = self.broken(x, a, env)? {
                        return Ok(Some(b));
                    }
                }
                Ok(None)
            }
            (Shape::Option(a), Value::Option(Some(x))) => self.broken(x, a, env),
            (Shape::Result(a, _), Value::Result(Ok(x))) => self.broken(x, a, env),
            (Shape::Result(_, e), Value::Result(Err(x))) => self.broken(x, e, env),
            (Shape::Tuple(shapes), Value::Tuple(items)) => {
                for (s, x) in shapes.iter().zip(items.iter()) {
                    if let Some(b) = self.broken(x, s, env)? {
                        return Ok(Some(b));
                    }
                }
                Ok(None)
            }
            (Shape::Record(fields), Value::Record(items)) => {
                for (name, s) in fields {
                    if s.is_any() {
                        continue;
                    }
                    if let Some((_, x)) = items.iter().find(|(n, _)| &**n == name.as_str())
                        && let Some(b) = self.broken(x, s, env)?
                    {
                        return Ok(Some(b));
                    }
                }
                Ok(None)
            }
            (Shape::Enum(name, args), Value::Enum(e)) => {
                let program = self.program;
                let Some(variants) = program.enum_shapes.get(name.as_str()) else {
                    return Ok(None);
                };
                let Some((_, fields)) = variants.iter().find(|(n, _)| **n == *e.variant) else {
                    return Ok(None);
                };
                let inner: Vec<Shape> = args.iter().map(|a| subst(a, env)).collect();
                let e = Rc::clone(e);
                for (s, x) in fields.iter().zip(e.fields.iter()) {
                    if let Some(b) = self.broken(x, s, &inner)? {
                        return Ok(Some(b));
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// A clause the checker added for a parameter (`value` is its name) or
    /// for `result`: `R0015` at the call for a parameter, at the return
    /// type for the result.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_guard(
        &mut self,
        f: &'p FnDecl,
        value: &Expr,
        shape: &'p Shape,
        what: &str,
        span: Span,
        args: &[Value],
        result: Option<&Value>,
        call_span: Span,
    ) -> Exec<()> {
        let ExprKind::Name(n) = &value.kind else {
            return Ok(());
        };
        let v = match f.params.iter().position(|p| p.name.name == *n) {
            Some(i) => args.get(i),
            None => result,
        };
        let Some(v) = v else { return Ok(()) };
        let Some(b) = self.broken(v, shape, &[])? else {
            return Ok(());
        };
        let mut err = match result {
            None => b.error(what, call_span),
            Some(_) => {
                let mut err = b.error(what, span);
                err.notes.push((call_span, Text::new("called here")));
                err
            }
        };
        err.trace.clear();
        Err(err.into())
    }

    /// The clauses of the type `name`, as written, joined with "and".
    pub(crate) fn type_clauses(&self, name: &str) -> String {
        self.type_decl(name)
            .map(|t| {
                t.invariants
                    .iter()
                    .map(|c| format!("`{}`", c.text))
                    .collect::<Vec<_>>()
                    .join(" and ")
            })
            .unwrap_or_default()
    }

    fn type_decl(&self, name: &str) -> Option<&'p TypeDecl> {
        self.checked_types.get(name).copied()
    }

    /// The first clause of the type `name` that `v` makes false.
    pub(crate) fn clauses(&mut self, name: &str, v: &Value) -> Exec<Option<Broken<'p>>> {
        let Some(decl) = self.type_decl(name) else {
            return Ok(None);
        };
        for c in &decl.invariants {
            let mut frame = self.take_frame();
            frame.vars.push(("self", v.clone()));
            self.frames.push(frame);
            let outcome = match self.eval_bool(&c.cond) {
                Ok(true) => Ok(None),
                Ok(false) => match &c.message {
                    Some(m) => self.eval(m).map(|m| Some(Some(m.to_string()))),
                    None => Ok(Some(None)),
                },
                Err(e) => Err(e),
            };
            if let Some(frame) = self.frames.pop() {
                self.recycle(frame);
            }
            if let Some(message) = outcome? {
                return Ok(Some(Broken {
                    ty: &decl.name.name,
                    clause: c,
                    value: v.clone(),
                    message,
                    nested: false,
                }));
            }
        }
        Ok(None)
    }
}

/// `s` with each [`Shape::Param`] replaced by its shape in `env`.
fn subst(s: &Shape, env: &[Shape]) -> Shape {
    let b = |s: &Shape| Box::new(subst(s, env));
    match s {
        Shape::Param(i) => env.get(*i).cloned().unwrap_or(Shape::Any),
        Shape::Any => Shape::Any,
        Shape::Where(n, inner) => Shape::Where(n.clone(), b(inner)),
        Shape::List(a) => Shape::List(b(a)),
        Shape::Set(a) => Shape::Set(b(a)),
        Shape::Option(a) => Shape::Option(b(a)),
        Shape::Result(x, y) => Shape::Result(b(x), b(y)),
        Shape::Map(x, y) => Shape::Map(b(x), b(y)),
        Shape::Tuple(xs) => Shape::Tuple(xs.iter().map(|x| subst(x, env)).collect()),
        Shape::Record(fs) => {
            Shape::Record(fs.iter().map(|(n, x)| (n.clone(), subst(x, env))).collect())
        }
        Shape::Enum(n, args) => {
            Shape::Enum(n.clone(), args.iter().map(|a| subst(a, env)).collect())
        }
    }
}

/// The clauses inside `shape`, told to the model after the instructions:
/// "Rules for the answer: a `Percent` satisfies `self >= 0.0` ...".
pub(crate) fn rules(program: &Program, shape: Option<&Shape>) -> String {
    let Some(shape) = shape else {
        return String::new();
    };
    let mut names: Vec<&str> = Vec::new();
    where_names(program, shape, &mut names, &mut Vec::new());
    let mut lines = Vec::new();
    for name in names {
        let Some(t) = program.items.iter().find_map(|i| match i {
            Item::Type(t) if t.name.name == name => Some(t),
            _ => None,
        }) else {
            continue;
        };
        let base = name.rsplit('.').next().unwrap_or(name);
        for c in &t.invariants {
            let mut line = format!("- a `{base}` (`self`) satisfies `{}`", c.text);
            if let Some(Expr {
                kind: ExprKind::Str(m),
                ..
            }) = &c.message
            {
                line.push_str(": ");
                line.push_str(m);
            }
            lines.push(line);
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    format!("\n\nRules for the answer:\n{}", lines.join("\n"))
}

/// The types with clauses inside `s`, each once, outermost first.
/// `seen` holds the enums already looked into.
fn where_names<'a>(
    program: &'a Program,
    s: &'a Shape,
    out: &mut Vec<&'a str>,
    seen: &mut Vec<&'a str>,
) {
    match s {
        Shape::Any | Shape::Param(_) => {}
        Shape::Where(n, inner) => {
            where_names(program, inner, out, seen);
            if !out.contains(&n.as_str()) {
                out.insert(0, n.as_str());
            }
        }
        Shape::List(a) | Shape::Set(a) | Shape::Option(a) => where_names(program, a, out, seen),
        Shape::Result(a, b) | Shape::Map(a, b) => {
            where_names(program, a, out, seen);
            where_names(program, b, out, seen);
        }
        Shape::Tuple(xs) => {
            for x in xs {
                where_names(program, x, out, seen);
            }
        }
        Shape::Record(fs) => {
            for (_, x) in fs {
                where_names(program, x, out, seen);
            }
        }
        Shape::Enum(n, args) => {
            for a in args {
                where_names(program, a, out, seen);
            }
            if seen.contains(&n.as_str()) {
                return;
            }
            seen.push(n);
            if let Some(vs) = program.enum_shapes.get(n) {
                for (_, fs) in vs {
                    for x in fs {
                        where_names(program, x, out, seen);
                    }
                }
            }
        }
    }
}
