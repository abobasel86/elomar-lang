//! What `elomar test --fuzz` needs from the checker (since 2.2): the
//! functions whose contracts it can test, and the types of their
//! parameters, so it can make values for them.

use std::collections::HashMap;

use elomar_ast::{Item, Program, Shape};
use elomar_diagnostics::Diagnostic;

use crate::ty::Ty;
use crate::{CheckOptions, Checker, modules};

/// A type that values can be made for.
#[derive(Debug, Clone, PartialEq)]
pub enum Gen {
    Int,
    Float,
    Bool,
    Str,
    Unit,
    Duration,
    List(Box<Gen>),
    Set(Box<Gen>),
    Option(Box<Gen>),
    Result(Box<Gen>, Box<Gen>),
    Map(Box<Gen>, Box<Gen>),
    Tuple(Vec<Gen>),
    /// Fields sorted by name.
    Record(Vec<(String, Gen)>),
    /// A user enum by full name, with its type arguments.
    Enum(String, Vec<Gen>),
    /// The enum's type parameter at this index (in [`FuzzInfo::enums`]).
    Param(usize),
    /// A value of the type named here (full name), which has `where`
    /// clauses: made from the inner generator until it satisfies them.
    Where(String, Box<Gen>),
}

/// A function to fuzz.
#[derive(Debug, Clone)]
pub struct FuzzTarget {
    /// Its full name (`students.average` in a module).
    pub name: String,
    pub params: Vec<(String, Gen)>,
}

#[derive(Debug, Clone, Default)]
pub struct FuzzInfo {
    pub targets: Vec<FuzzTarget>,
    /// Functions with contracts that cannot be fuzzed, and why.
    pub skipped: Vec<(String, String)>,
    /// Every user enum's variants, with their fields' types.
    pub enums: HashMap<String, Vec<(String, Vec<Gen>)>>,
}

/// Checks `program` like [`crate::check`], and finds the functions that
/// `elomar test --fuzz` can test: each function with a contract (its own
/// `requires`/`ensures`, or a parameter or result whose type has `where`)
/// that is not generic, not `async`, performs no effects, and takes values
/// that can be made. `main` and `test_*` functions are left out.
pub fn check_for_fuzz(program: &mut Program, opts: CheckOptions) -> (Vec<Diagnostic>, FuzzInfo) {
    let mut checker = Checker {
        keep_effects: true,
        ..Checker::default()
    };
    checker.run(program, opts);
    let info = checker.fuzz_info(program);
    (checker.diags, info)
}

impl Checker {
    fn fuzz_info(&mut self, program: &Program) -> FuzzInfo {
        let mut info = FuzzInfo::default();
        for (name, e) in &self.enums {
            let shapes = program.enum_shapes.get(name);
            let variants = e
                .variants
                .iter()
                .map(|(v, fields)| {
                    let field_shapes = shapes
                        .and_then(|s| s.iter().find(|(n, _)| n == v))
                        .map(|(_, fs)| fs.as_slice())
                        .unwrap_or(&[]);
                    let fs = fields
                        .iter()
                        .enumerate()
                        .map(|(i, t)| {
                            let g = gen_of(t, &e.params).unwrap_or(Gen::Unit);
                            match field_shapes.get(i) {
                                Some(s) => annotate(g, s),
                                None => g,
                            }
                        })
                        .collect();
                    (v.clone(), fs)
                })
                .collect();
            info.enums.insert(name.clone(), variants);
        }
        for item in &program.items {
            let Item::Fn(f) = item else { continue };
            let name = &f.name.name;
            let base = modules::base_name(name);
            let package = program
                .packages
                .iter()
                .any(|p| modules::module_of(name).split('.').next() == Some(p.as_str()));
            if f.contracts.is_empty() || base == "main" || base.starts_with("test_") || package {
                continue;
            }
            let Some(sig) = self.fns.get(name) else {
                continue;
            };
            let why = if sig.is_async {
                Some("it is `async`".to_string())
            } else if !sig.type_params.is_empty() {
                Some("it is generic".to_string())
            } else {
                self.inferred_effects
                    .get(name)
                    .and_then(|s| s.iter().next())
                    .map(|e| format!("it performs effect `{e}`"))
            };
            if let Some(why) = why {
                info.skipped.push((name.clone(), why));
                continue;
            }
            let sig = sig.clone();
            self.enter_module_of(name);
            let mut params = Vec::new();
            for ((p, ty), written) in sig.params.iter().zip(&f.params) {
                let ty = self.subst.resolve(ty);
                match gen_of(&ty, &[]) {
                    Some(g) => {
                        let shape = self.shape_of(&written.ty);
                        params.push((p.clone(), annotate(g, &shape)));
                    }
                    None => {
                        let shown = self.subst.show(&ty);
                        info.skipped
                            .push((name.clone(), format!("values of `{shown}` cannot be made")));
                        params.clear();
                        break;
                    }
                }
            }
            if params.len() == sig.params.len() {
                info.targets.push(FuzzTarget {
                    name: name.clone(),
                    params,
                });
            }
        }
        info
    }
}

/// `g` with [`Gen::Where`] where `shape` has clauses.
fn annotate(g: Gen, shape: &Shape) -> Gen {
    let b = |g: Box<Gen>, s: &Shape| Box::new(annotate(*g, s));
    match (shape, g) {
        (Shape::Any | Shape::Param(_), g) => g,
        (Shape::Where(n, inner), g) => Gen::Where(n.clone(), Box::new(annotate(g, inner))),
        (Shape::List(s), Gen::List(g)) => Gen::List(b(g, s)),
        (Shape::Set(s), Gen::Set(g)) => Gen::Set(b(g, s)),
        (Shape::Option(s), Gen::Option(g)) => Gen::Option(b(g, s)),
        (Shape::Result(sa, se), Gen::Result(a, e)) => Gen::Result(b(a, sa), b(e, se)),
        (Shape::Map(sk, sv), Gen::Map(k, v)) => Gen::Map(b(k, sk), b(v, sv)),
        (Shape::Tuple(ss), Gen::Tuple(gs)) => Gen::Tuple(
            gs.into_iter()
                .zip(ss)
                .map(|(g, s)| annotate(g, s))
                .collect(),
        ),
        (Shape::Record(ss), Gen::Record(gs)) => Gen::Record(
            gs.into_iter()
                .map(|(n, g)| match ss.iter().find(|(m, _)| *m == n) {
                    Some((_, s)) => (n, annotate(g, s)),
                    None => (n, g),
                })
                .collect(),
        ),
        (Shape::Enum(_, ss), Gen::Enum(n, gs)) => Gen::Enum(
            n,
            gs.into_iter()
                .zip(ss)
                .map(|(g, s)| annotate(g, s))
                .collect(),
        ),
        (_, g) => g,
    }
}

/// The [`Gen`] for `ty`; `params` are the enum's type parameters.
fn gen_of(ty: &Ty, params: &[String]) -> Option<Gen> {
    let b = |t: &Ty| gen_of(t, params).map(Box::new);
    Some(match ty {
        Ty::Int => Gen::Int,
        Ty::Float => Gen::Float,
        Ty::Bool => Gen::Bool,
        Ty::Str => Gen::Str,
        Ty::Unit => Gen::Unit,
        Ty::Duration => Gen::Duration,
        Ty::List(t) => Gen::List(b(t)?),
        Ty::Set(t) => Gen::Set(b(t)?),
        Ty::Option(t) => Gen::Option(b(t)?),
        Ty::Result(a, e) => Gen::Result(b(a)?, b(e)?),
        Ty::Map(k, v) => Gen::Map(b(k)?, b(v)?),
        Ty::Tuple(items) => Gen::Tuple(
            items
                .iter()
                .map(|t| gen_of(t, params))
                .collect::<Option<_>>()?,
        ),
        Ty::Record(fields) => Gen::Record(
            fields
                .iter()
                .map(|(n, t)| gen_of(t, params).map(|g| (n.clone(), g)))
                .collect::<Option<_>>()?,
        ),
        Ty::Enum(name, args) => Gen::Enum(
            name.clone(),
            args.iter()
                .map(|t| gen_of(t, params))
                .collect::<Option<_>>()?,
        ),
        Ty::Param(p) => Gen::Param(params.iter().position(|x| x == p)?),
        Ty::Range | Ty::Db | Ty::Future(_) | Ty::Fn(..) | Ty::Var(_) | Ty::Error => return None,
    })
}
