//! `elomar test --fuzz` (since 2.2): calls each function that has a
//! contract with many made-up arguments. Arguments that break `requires`
//! (or a parameter's `where`) are thrown away; any other failure, such as
//! a broken `ensures` or a crash, is a bug, shown with the smallest
//! arguments found that still fail.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use elomar_interpreter::{CallOutcome, Caller, MapKey, RuntimeError, Value};
use elomar_types::{FuzzInfo, FuzzTarget, Gen};

/// How long one call may run.
const CALL_LIMIT_MS: i64 = 2000;
/// Calls spent making a failing case smaller.
const SHRINK_CALLS: u32 = 400;

pub(crate) struct Options {
    /// Cases to run per function (calls whose arguments were accepted).
    pub cases: u32,
    pub seed: u64,
}

/// What fuzzing one function found.
pub(crate) enum Found {
    /// `cases` calls ran, after `rejected` arguments broke `requires`.
    Passed { cases: u32, rejected: u32 },
    /// The smallest failing call found, as text, and its error.
    Failed { call: String, error: RuntimeError },
}

/// Fuzzes `target`.
pub(crate) fn fuzz(
    caller: &mut Caller,
    info: &FuzzInfo,
    target: &FuzzTarget,
    opts: &Options,
) -> Found {
    let mut rng = Rng::new(opts.seed ^ hash(&target.name));
    let (mut cases, mut rejected) = (0u32, 0u32);
    let attempts = opts.cases.saturating_mul(20).max(1);
    for i in 0..attempts {
        if cases >= opts.cases {
            break;
        }
        // Small values first, larger ones later.
        let size = 1 + i.min(opts.cases) * 30 / opts.cases.max(1);
        let args: Vec<Value> = target
            .params
            .iter()
            .map(|(_, g)| make(caller, g, info, &mut rng, size, &[], 0))
            .collect();
        match caller.call(&target.name, args.clone(), CALL_LIMIT_MS) {
            CallOutcome::Rejected => rejected += 1,
            CallOutcome::Returned(_) => cases += 1,
            CallOutcome::Failed(error) => {
                let (args, error) = shrink(caller, &target.name, args, error);
                return Found::Failed {
                    call: show_call(&target.name, args),
                    error,
                };
            }
        }
    }
    Found::Passed { cases, rejected }
}

/// `average([1.0, -2.0])`.
fn show_call(name: &str, args: Vec<Value>) -> String {
    let base = name.rsplit('.').next().unwrap_or(name);
    let inner = Value::Tuple(Rc::new(args)).to_string();
    let inner = inner
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(&inner)
        .to_string();
    format!("{base}({inner})")
}

/// Makes the failing `args` smaller while the call still fails with the
/// same error code.
fn shrink(
    caller: &mut Caller,
    name: &str,
    mut args: Vec<Value>,
    mut error: RuntimeError,
) -> (Vec<Value>, RuntimeError) {
    let mut calls = 0;
    'outer: loop {
        for i in 0..args.len() {
            for candidate in smaller(&args[i]) {
                if calls >= SHRINK_CALLS {
                    break 'outer;
                }
                calls += 1;
                let mut tried = args.clone();
                tried[i] = candidate;
                if let CallOutcome::Failed(e) = caller.call(name, tried.clone(), CALL_LIMIT_MS)
                    && e.code == error.code
                {
                    args = tried;
                    error = e;
                    continue 'outer;
                }
            }
        }
        break;
    }
    (args, error)
}

/// Simpler values than `v`, simplest first.
fn smaller(v: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    match v {
        Value::Int(n) if *n != 0 => {
            out.push(Value::Int(0));
            if n.abs() > 1 {
                out.push(Value::Int(n / 2));
            }
            out.push(Value::Int(n - n.signum()));
        }
        Value::Float(x) if *x != 0.0 => {
            out.push(Value::Float(0.0));
            if x.fract() != 0.0 {
                out.push(Value::Float(x.trunc()));
            }
            if x.abs() > 1.0 {
                out.push(Value::Float((x / 2.0).trunc()));
            }
        }
        Value::Bool(true) => out.push(Value::Bool(false)),
        Value::Duration(ms) if *ms != 0 => {
            out.push(Value::Duration(0));
            out.push(Value::Duration(ms / 2));
        }
        Value::Str(s) if !s.is_empty() => {
            let chars: Vec<char> = s.chars().collect();
            out.push(Value::str(""));
            out.push(Value::str(
                chars[..chars.len() / 2].iter().collect::<String>(),
            ));
            out.push(Value::str(
                chars[..chars.len() - 1].iter().collect::<String>(),
            ));
            out.push(Value::str(chars[1..].iter().collect::<String>()));
        }
        Value::List(items) if !items.is_empty() => {
            out.push(Value::list(Vec::new()));
            out.push(Value::list(items[..items.len() / 2].to_vec()));
            for i in 0..items.len().min(8) {
                let mut fewer = items.to_vec();
                fewer.remove(i);
                out.push(Value::list(fewer));
            }
            for i in 0..items.len().min(4) {
                for s in smaller(&items[i]) {
                    let mut changed = items.to_vec();
                    changed[i] = s;
                    out.push(Value::list(changed));
                }
            }
        }
        Value::Option(Some(x)) => {
            out.push(Value::Option(None));
            out.extend(smaller(x).into_iter().map(Value::some));
        }
        Value::Result(Ok(x)) => {
            out.extend(
                smaller(x)
                    .into_iter()
                    .map(|s| Value::Result(Ok(Rc::new(s)))),
            );
        }
        Value::Result(Err(x)) => {
            out.extend(
                smaller(x)
                    .into_iter()
                    .map(|s| Value::Result(Err(Rc::new(s)))),
            );
        }
        Value::Tuple(items) => {
            for i in 0..items.len() {
                for s in smaller(&items[i]) {
                    let mut changed = items.to_vec();
                    changed[i] = s;
                    out.push(Value::Tuple(Rc::new(changed)));
                }
            }
        }
        Value::Record(fields) => {
            for i in 0..fields.len() {
                for s in smaller(&fields[i].1) {
                    let mut changed = fields.to_vec();
                    changed[i].1 = s;
                    out.push(Value::Record(Rc::new(changed)));
                }
            }
        }
        Value::Map(m) if !m.is_empty() => {
            out.push(Value::Map(Rc::new(BTreeMap::new())));
            for k in m.keys().take(8) {
                let mut fewer = (**m).clone();
                fewer.remove(k);
                out.push(Value::Map(Rc::new(fewer)));
            }
        }
        Value::Set(s) if !s.is_empty() => {
            out.push(Value::Set(Rc::new(BTreeSet::new())));
            for k in s.iter().take(8) {
                let mut fewer = (**s).clone();
                fewer.remove(k);
                out.push(Value::Set(Rc::new(fewer)));
            }
        }
        Value::Enum(e) => {
            for i in 0..e.fields.len() {
                for s in smaller(&e.fields[i]) {
                    let mut fields = e.fields.clone();
                    fields[i] = s;
                    out.push(Value::enum_value(
                        e.enum_name.clone(),
                        e.variant.clone(),
                        fields,
                    ));
                }
            }
        }
        _ => {}
    }
    out
}

/// A made-up value of type `g`. `size` bounds numbers and lengths; `env`
/// gives the generators of an enum's type parameters.
#[allow(clippy::too_many_arguments)]
fn make(
    caller: &mut Caller,
    g: &Gen,
    info: &FuzzInfo,
    rng: &mut Rng,
    size: u32,
    env: &[Gen],
    depth: u32,
) -> Value {
    let len = |rng: &mut Rng| rng.below(size.min(8) as u64 + 1) as usize;
    match g {
        Gen::Int => Value::Int(int(rng, size)),
        Gen::Float => Value::Float(float(rng, size)),
        Gen::Bool => Value::Bool(rng.below(2) == 1),
        Gen::Str => Value::str(text(rng, size)),
        Gen::Unit => Value::Unit,
        Gen::Duration => Value::Duration(rng.below(size as u64 * 1000 + 1) as i64),
        Gen::List(t) => {
            let n = len(rng);
            Value::list(
                (0..n)
                    .map(|_| make(caller, t, info, rng, size, env, depth + 1))
                    .collect(),
            )
        }
        Gen::Set(t) => {
            let n = len(rng);
            let items = (0..n)
                .map(|_| MapKey::from_value(&make(caller, t, info, rng, size, env, depth + 1)))
                .collect();
            Value::Set(Rc::new(items))
        }
        Gen::Map(k, v) => {
            let n = len(rng);
            let items = (0..n)
                .map(|_| {
                    let key = MapKey::from_value(&make(caller, k, info, rng, size, env, depth + 1));
                    (key, make(caller, v, info, rng, size, env, depth + 1))
                })
                .collect();
            Value::Map(Rc::new(items))
        }
        Gen::Option(t) => match rng.below(4) {
            0 => Value::Option(None),
            _ => Value::some(make(caller, t, info, rng, size, env, depth + 1)),
        },
        Gen::Result(a, e) => match rng.below(3) {
            0 => Value::Result(Err(Rc::new(make(
                caller,
                e,
                info,
                rng,
                size,
                env,
                depth + 1,
            )))),
            _ => Value::Result(Ok(Rc::new(make(
                caller,
                a,
                info,
                rng,
                size,
                env,
                depth + 1,
            )))),
        },
        Gen::Tuple(items) => Value::Tuple(Rc::new(
            items
                .iter()
                .map(|t| make(caller, t, info, rng, size, env, depth + 1))
                .collect(),
        )),
        Gen::Record(fields) => Value::Record(Rc::new(
            fields
                .iter()
                .map(|(n, t)| {
                    (
                        Rc::from(n.as_str()),
                        make(caller, t, info, rng, size, env, depth + 1),
                    )
                })
                .collect(),
        )),
        Gen::Where(ty, inner) => {
            let mut v = make(caller, inner, info, rng, size, env, depth);
            for _ in 0..30 {
                if caller.satisfies(ty, &v) {
                    break;
                }
                v = make(caller, inner, info, rng, size, env, depth);
            }
            v
        }
        Gen::Param(i) => match env.get(*i) {
            Some(t) => make(caller, t, info, rng, size, &[], depth + 1),
            None => Value::Unit,
        },
        Gen::Enum(name, args) => {
            let Some(variants) = info.enums.get(name).filter(|v| !v.is_empty()) else {
                return Value::Unit;
            };
            // Deep in a recursive enum, prefer a variant without fields.
            let plain: Vec<usize> = (0..variants.len())
                .filter(|&i| variants[i].1.is_empty())
                .collect();
            let i = if depth > 4 && !plain.is_empty() {
                plain[rng.below(plain.len() as u64) as usize]
            } else {
                rng.below(variants.len() as u64) as usize
            };
            let (variant, fields) = &variants[i];
            let args: Vec<Gen> = args.iter().map(|a| subst(a, env)).collect();
            let values = fields
                .iter()
                .map(|t| make(caller, t, info, rng, size, &args, depth + 1))
                .collect();
            Value::enum_value(name.as_str(), variant.as_str(), values)
        }
    }
}

/// `g` with each [`Gen::Param`] replaced by its generator in `env`.
fn subst(g: &Gen, env: &[Gen]) -> Gen {
    let b = |g: &Gen| Box::new(subst(g, env));
    match g {
        Gen::Param(i) => env.get(*i).cloned().unwrap_or(Gen::Unit),
        Gen::List(t) => Gen::List(b(t)),
        Gen::Set(t) => Gen::Set(b(t)),
        Gen::Option(t) => Gen::Option(b(t)),
        Gen::Result(a, e) => Gen::Result(b(a), b(e)),
        Gen::Map(k, v) => Gen::Map(b(k), b(v)),
        Gen::Tuple(items) => Gen::Tuple(items.iter().map(|t| subst(t, env)).collect()),
        Gen::Record(fields) => Gen::Record(
            fields
                .iter()
                .map(|(n, t)| (n.clone(), subst(t, env)))
                .collect(),
        ),
        Gen::Enum(n, args) => Gen::Enum(n.clone(), args.iter().map(|a| subst(a, env)).collect()),
        Gen::Where(n, inner) => Gen::Where(n.clone(), b(inner)),
        other => other.clone(),
    }
}

/// Edge values often, other small numbers otherwise.
fn int(rng: &mut Rng, size: u32) -> i64 {
    const EDGES: [i64; 7] = [0, 1, -1, 2, -2, 10, 100];
    if rng.below(4) == 0 {
        return EDGES[rng.below(EDGES.len() as u64) as usize];
    }
    let bound = (size as u64).pow(2) * 10 + 10;
    rng.below(2 * bound + 1) as i64 - bound as i64
}

fn float(rng: &mut Rng, size: u32) -> f64 {
    const EDGES: [f64; 7] = [0.0, 1.0, -1.0, 0.5, 100.0, -0.5, 99.5];
    if rng.below(4) == 0 {
        return EDGES[rng.below(EDGES.len() as u64) as usize];
    }
    let bound = (size as f64).powi(2) * 10.0 + 10.0;
    let x = (rng.next() as f64 / u64::MAX as f64) * 2.0 * bound - bound;
    // Two decimals keep the values readable.
    (x * 100.0).round() / 100.0
}

fn text(rng: &mut Rng, size: u32) -> String {
    const CHARS: &[char] = &[
        'a', 'b', 'c', 'x', 'y', 'z', 'A', 'Z', '0', '1', '9', ' ', '@', '.', '-', '_', 'é', 'ع',
    ];
    const WORDS: [&str; 5] = ["", " ", "hello", "a@b.com", "Hello, World"];
    if rng.below(5) == 0 {
        return WORDS[rng.below(WORDS.len() as u64) as usize].to_string();
    }
    let n = rng.below(size.min(12) as u64 + 1);
    (0..n)
        .map(|_| CHARS[rng.below(CHARS.len() as u64) as usize])
        .collect()
}

/// A small, fast random number generator (xorshift64*), so a seed always
/// makes the same values on every machine.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number in `0..n` (`0` when `n` is `0`).
    fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }
}

/// A stable hash of a function's name (FNV-1a), so each function gets its
/// own values for the same seed.
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The functions of `program` to fuzz, without those in `done`.
pub(crate) fn targets<'a>(info: &'a FuzzInfo, done: &[String]) -> Vec<&'a FuzzTarget> {
    info.targets
        .iter()
        .filter(|t| !done.contains(&t.name))
        .collect()
}
