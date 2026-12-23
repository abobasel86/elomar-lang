//! Static checking for Elomar-Lang: name resolution, type inference with
//! unification, and effect inference/checking (spec §10 and §16.2).
//!
//! The checker may rewrite the AST in one way: an integer literal that is
//! expected to be a `Float` (e.g. `var total: Float = 0`) becomes a float
//! literal, so the interpreter needs no type information.

mod ai;
mod builtins;
mod constants;
mod enums;
mod exhaust;
mod expr;
mod fuzz;
mod ide;
mod invariants;
mod modules;
mod stdextra;
mod stdlib;
mod traits;
mod ty;
mod walk;

use std::collections::{BTreeSet, HashMap};

use elomar_ast::*;

use elomar_diagnostics::{Diagnostic, Text};
pub use fuzz::{FuzzInfo, FuzzTarget, Gen, check_for_fuzz};

pub use builtins::{BUILTIN_FUNCTIONS, KNOWN_EFFECTS, TYPE_METHODS};

/// The short names of the standard modules (`use std.<name>`).
pub const STD_MODULES: [&str; 18] = [
    "ai", "fs", "json", "http", "db", "py", "mcp", "agent", "math", "random", "time", "os",
    "regex", "encoding", "crypto", "server", "process", "csv",
];
pub use enums::{AI_ERROR_KINDS, FS_ERROR_KINDS, JSON_ERROR_KINDS};
pub use ide::{Hover, IdeInfo};
pub use ty::{Subst, Ty};

#[derive(Debug, Clone, Default)]
pub struct CheckOptions {
    /// Report `E1005` if there is no `main` function.
    pub require_main: bool,
    /// Models from `elomar.toml` whose provider sends data over the network.
    /// Calling them with `ai.infer` also performs the `net` effect.
    pub cloud_models: Vec<String>,
}

/// Checks a parsed program. Returns errors and warnings.
pub fn check(program: &mut Program, opts: CheckOptions) -> Vec<Diagnostic> {
    let mut checker = Checker::default();
    checker.run(program, opts);
    checker.diags
}

/// Functions of a standard module by its short name (`fs`, `json`, ...),
/// for editors' completion.
pub fn module_functions(short: &str) -> &'static [&'static str] {
    match short {
        "ai" => &["infer", "run", "embed", "similarity", "search", "stream"],
        "fs" => &stdlib::FS_FUNCTIONS,
        "json" => &stdlib::JSON_FUNCTIONS,
        "http" => &stdlib::HTTP_FUNCTIONS,
        "db" => &stdlib::DB_FUNCTIONS,
        "py" => &stdlib::PY_FUNCTIONS,
        "mcp" => &stdlib::MCP_FUNCTIONS,
        "agent" => &["run"],
        "math" => &stdextra::MATH_FUNCTIONS,
        "random" => &stdextra::RANDOM_FUNCTIONS,
        "time" => &stdextra::TIME_FUNCTIONS,
        "os" => &stdextra::OS_FUNCTIONS,
        "regex" => &stdextra::REGEX_FUNCTIONS,
        "encoding" => &stdextra::ENCODING_FUNCTIONS,
        "crypto" => &stdextra::CRYPTO_FUNCTIONS,
        "server" => &stdextra::SERVER_FUNCTIONS,
        "process" => &["run"],
        "csv" => &stdextra::CSV_FUNCTIONS,
        _ => &[],
    }
}

/// Like [`check`], also returning hover texts and definitions for editors.
pub fn analyze(program: &mut Program, opts: CheckOptions) -> (Vec<Diagnostic>, IdeInfo) {
    let mut checker = Checker {
        ide: Some(ide::Recorder::default()),
        ..Checker::default()
    };
    checker.run(program, opts);
    let info = checker.ide_info();
    (checker.diags, info)
}

#[derive(Debug, Clone)]
struct FnSig {
    /// Type parameters of a generic function (`T` in `fn f<T>`).
    type_params: Vec<String>,
    /// Trait bounds: (type parameter, trait full name).
    bounds: Vec<(String, String)>,
    params: Vec<(String, Ty)>,
    /// Default values (`b: Int = 2`), by parameter name: constants.
    defaults: Vec<(String, Expr)>,
    ret: Ty,
    declared: Option<(BTreeSet<String>, Span)>,
    is_pub: bool,
    is_async: bool,
    name_span: Span,
    /// `requires ...` and `ensures ...`, as written, for signatures.
    contracts: Vec<String>,
}

#[derive(Debug, Clone)]
struct Local {
    ty: Ty,
    mutable: bool,
    span: Span,
    is_param: bool,
    /// Where the `where` clauses are in the variable's written type.
    shape: Shape,
}

/// What a function or constant does: effects it performs itself and the
/// user functions it calls (for transitive effect inference).
#[derive(Debug, Default, Clone)]
struct Usage {
    direct: Vec<(String, Span)>,
    calls: Vec<(String, Span)>,
}

#[derive(Default)]
struct Checker {
    diags: Vec<Diagnostic>,
    subst: Subst,
    aliases: HashMap<String, Ty>,
    enums: HashMap<String, enums::EnumInfo>,
    fns: HashMap<String, FnSig>,
    consts: HashMap<String, (Ty, Span)>,
    scopes: Vec<HashMap<String, Local>>,
    ret_ty: Option<Ty>,
    loop_depth: u32,
    /// Whether the function being checked is `async` (so `await` is allowed).
    in_async: bool,
    /// Checking a `requires` or `ensures` condition.
    in_contract: bool,
    /// What each contract condition does: conditions must have no effects.
    contract_usage: Vec<(Span, Usage)>,
    /// Imports and visibility per module (see `modules.rs`).
    scopes_mod: modules::ModuleScopes,
    /// Type parameters in scope while checking a generic function, alias or
    /// enum.
    type_params: Vec<String>,
    /// Type parameters of generic type aliases (`type Pair<A, B> = ...`).
    alias_params: HashMap<String, Vec<String>>,
    /// Inside a closure: the index of its parameter scope. Variables in
    /// scopes below it were captured by value and cannot be changed.
    closure_scope: Option<usize>,
    cloud_models: Vec<String>,
    usage: Usage,
    traits: HashMap<String, traits::TraitInfo>,
    /// Methods from `impl` blocks.
    methods: Vec<traits::MethodEntry>,
    impls: Vec<traits::ImplRecord>,
    /// (trait, target type, index into `impls`).
    trait_impls: Vec<(String, Ty, usize)>,
    /// Bounds of the function being checked.
    bounds: Vec<(String, String)>,
    /// Editor information, when recording (see `ide.rs`).
    ide: Option<ide::Recorder>,
    /// Effects of every function, once inferred.
    inferred_effects: HashMap<String, BTreeSet<String>>,
    /// Bounds of all functions, for completing methods on `T`.
    all_bounds: Vec<(String, String)>,
    /// Where each type, enum and trait is declared.
    type_spans: HashMap<String, Span>,
    /// Functions with bounds used as values in the body being checked,
    /// whose implementations are passed once the types are known.
    pending_values: Vec<PendingValue>,
    /// Written types, for `where` clauses (see `invariants.rs`).
    decls: invariants::Decls,
    /// See [`Program::data_shapes`].
    data_shapes: HashMap<(u32, u32), Shape>,
    /// The module of the trait each default method came from, by the
    /// method's function name.
    default_bodies: HashMap<String, String>,
    /// The module of the trait each inherited contract came from, by the
    /// clause's span.
    trait_clauses: HashMap<(u32, u32), String>,
    /// Where a local variable is called, by the span of its name: it may
    /// have the name of a function (see `constants.rs`).
    local_calls: std::collections::HashSet<(u32, u32)>,
    /// Keep the inferred effects after checking (for `elomar test --fuzz`).
    keep_effects: bool,
}

/// `show` used as a value, where `fn show<T: Describe>`: it became
/// `|#0| show(#0, <placeholder>)`, and the placeholder becomes the
/// implementations for `T` at the end of the body (see
/// [`Checker::fill_pending_values`]).
struct PendingValue {
    placeholder: String,
    name: String,
    bounds: Vec<(String, String)>,
    map: Vec<(String, Ty)>,
    span: Span,
}

impl Checker {
    fn run(&mut self, program: &mut Program, opts: CheckOptions) {
        self.register_builtin_enums();
        self.desugar_impls(program);
        self.collect_module_info(program);
        self.cloud_models = opts.cloud_models.clone();
        for item in &program.items {
            if let Item::Use(u) = item {
                self.scopes_mod.current = u.module.clone();
                self.check_use(u);
            }
        }
        self.declare_enums(program);
        self.collect_types(program);
        self.resolve_enums(program);
        self.collect_traits(program);
        self.collect_fns(program);
        self.resolve_impls();
        self.add_dictionary_params(program);
        self.collect_invariant_decls(program);
        self.check_invariant_clauses(program);

        let mut const_usage = Vec::new();
        for item in &mut program.items {
            if let Item::Const(c) = item {
                self.enter_module_of(&c.name.name);
                self.check_const(c);
                const_usage.push((c.name.clone(), std::mem::take(&mut self.usage)));
            }
        }

        let mut fn_usage: HashMap<String, Usage> = HashMap::new();
        for item in &mut program.items {
            if let Item::Fn(f) = item {
                self.enter_module_of(&f.name.name);
                self.check_fn(f);
                self.guard_fn(f);
                fn_usage.insert(f.name.name.clone(), std::mem::take(&mut self.usage));
            }
        }

        self.scopes_mod.current.clear();
        let effects = infer_effects(&fn_usage);
        self.check_fn_effects(&fn_usage, &effects);
        self.check_const_effects(&const_usage, &effects);
        self.check_contract_effects(&effects);
        program.data_shapes = std::mem::take(&mut self.data_shapes);
        if self.ide.is_some() || self.keep_effects {
            self.inferred_effects = effects;
        }

        let entry = "main";
        match self.fns.get(entry).cloned() {
            Some(main) => {
                if !main.params.is_empty() || !matches!(main.ret, Ty::Unit | Ty::Error) {
                    self.error(
                        "E2011",
                        main.name_span,
                        Text::new(format!(
                            "`{entry}` must take no parameters and return nothing"
                        )),
                    );
                }
            }
            None if opts.require_main => {
                let span = Span::default();
                self.error("E1005", span, Text::new("no `main` function found"));
                if let Some(d) = self.diags.last_mut() {
                    d.hint = Some(Text::new(
                        "add `fn main() { ... }`; the program starts there",
                    ));
                }
            }
            None => {}
        }
        self.check_constants(program);
    }

    // ----- diagnostics helpers ---------------------------------------------

    fn error(&mut self, code: &'static str, span: Span, text: Text) {
        self.diags.push(Diagnostic::error(code, span, text));
    }

    fn push(&mut self, diag: Diagnostic) {
        self.diags.push(diag);
    }

    fn mismatch(&mut self, expected: &Ty, found: &Ty, span: Span) {
        let e = self.subst.show(expected);
        let f = self.subst.show(found);
        let mut diag = Diagnostic::error(
            "E2001",
            span,
            Text::new(format!("type mismatch: expected `{e}`, found `{f}`")),
        )
        .with_label(Text::new(format!("expected `{e}`")));
        let (re, rf) = (self.subst.resolve(expected), self.subst.resolve(found));
        if let (Ty::Record(want), Ty::Record(have)) = (&re, &rf) {
            let missing: Vec<_> = want
                .iter()
                .filter(|(n, _)| !have.iter().any(|(m, _)| m == n))
                .map(|(n, _)| format!("`{n}`"))
                .collect();
            let extra: Vec<_> = have
                .iter()
                .filter(|(n, _)| !want.iter().any(|(m, _)| m == n))
                .map(|(n, _)| format!("`{n}`"))
                .collect();
            if !missing.is_empty() || !extra.is_empty() {
                diag = diag.with_hint(Text::new(format!(
                    "missing fields: [{}]; unexpected fields: [{}]",
                    missing.join(", "),
                    extra.join(", ")
                )));
            }
        } else if matches!(re, Ty::Int) && matches!(rf, Ty::Float) {
            diag = diag.with_hint(Text::new(
                "convert explicitly with `to_int(x)` (truncates), or use `div` for integer division"));
        } else if matches!(re, Ty::Str) && !matches!(rf, Ty::Str | Ty::Error | Ty::Var(_)) {
            diag = diag.with_hint(Text::new("convert with `to_string(x)`"));
        }
        self.push(diag);
    }

    /// Unifies `found` with `expected`, reporting `E2001` on failure.
    fn expect_ty(&mut self, expected: &Ty, found: &Ty, span: Span) {
        if !self.subst.unify(expected, found) {
            self.mismatch(expected, found, span);
        }
    }

    // ----- scopes ----------------------------------------------------------

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &Ident, ty: Ty, mutable: bool, is_param: bool) {
        if CONSTRUCTORS.contains(&name.name.as_str()) || name.name == "_" {
            self.error(
                "E1002",
                name.span,
                Text::new(format!(
                    "`{}` is reserved and cannot be used as a variable name",
                    name.name
                )),
            );
            return;
        }
        if let Some(prev) = self.scopes.last().and_then(|s| s.get(&name.name)) {
            let prev_span = prev.span;
            self.push(
                Diagnostic::error(
                    "E1002",
                    name.span,
                    Text::new(format!("`{}` is already defined in this scope", name.name)),
                )
                .with_note(prev_span, Text::new("first defined here")),
            );
            return;
        }
        let shadowed = self
            .scopes
            .iter()
            .rev()
            .skip(1)
            .find_map(|s| s.get(&name.name))
            .filter(|l| !l.is_param)
            .map(|l| l.span);
        if let Some(prev_span) = shadowed {
            self.push(
                Diagnostic::warning(
                    "W1001",
                    name.span,
                    Text::new(format!(
                        "`{}` shadows a variable from an outer scope",
                        name.name
                    )),
                )
                .with_note(prev_span, Text::new("outer variable defined here")),
            );
        }
        let kind = if is_param {
            "param"
        } else if mutable {
            "var"
        } else {
            "let"
        };
        self.note_typed(name.span, format!("{kind} {}: ", name.name), &ty);
        self.scopes.last_mut().expect("scope").insert(
            name.name.clone(),
            Local {
                ty,
                mutable,
                span: name.span,
                is_param,
                shape: Shape::Any,
            },
        );
    }

    fn lookup_local(&self, name: &str) -> Option<&Local> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }

    /// Names visible at this point, for "did you mean" suggestions.
    fn visible_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .scopes
            .iter()
            .flat_map(|s| s.keys().cloned())
            .chain(self.consts.keys().cloned())
            .chain(self.fns.keys().cloned())
            .chain(BUILTIN_FUNCTIONS.iter().map(|s| s.to_string()))
            .chain(CONSTRUCTORS.iter().map(|s| s.to_string()))
            .chain(
                self.scopes_mod
                    .std_imports
                    .get(&self.scopes_mod.current)
                    .into_iter()
                    .flatten()
                    .cloned(),
            )
            .chain(
                self.scopes_mod
                    .app_aliases
                    .get(&self.scopes_mod.current)
                    .into_iter()
                    .flat_map(|a| a.keys().cloned()),
            )
            .collect();
        names.sort();
        names.dedup();
        names
    }

    fn unknown_name(&mut self, name: &str, span: Span) {
        let mut diag =
            Diagnostic::error("E1001", span, Text::new(format!("unknown name `{name}`")));
        if let Some(s) = suggest(name, &self.visible_names()) {
            diag = diag.with_hint(Text::new(format!("did you mean `{s}`?")));
        }
        self.push(diag);
    }

    // ----- items -----------------------------------------------------------

    fn collect_types(&mut self, program: &Program) {
        let decls: HashMap<String, &TypeDecl> = program
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Type(t) => Some((t.name.name.clone(), t)),
                _ => None,
            })
            .collect();
        for t in decls.values() {
            let params = self.type_param_names(&t.type_params);
            self.alias_params.insert(t.name.name.clone(), params);
        }
        let mut seen: HashMap<String, Span> = HashMap::new();
        for item in &program.items {
            let Item::Type(t) = item else { continue };
            self.enter_module_of(&t.name.name);
            if builtins::is_builtin_type(&t.name.name) {
                self.error(
                    "E1002",
                    t.name.span,
                    Text::new(format!(
                        "`{}` is a built-in type and cannot be redefined",
                        t.name.name
                    )),
                );
                continue;
            }
            if self.enums.contains_key(&t.name.name) {
                self.error(
                    "E1002",
                    t.name.span,
                    Text::new(format!(
                        "type `{}` is already defined as an enum",
                        t.name.name
                    )),
                );
                continue;
            }
            if let Some(prev) = seen.insert(t.name.name.clone(), t.name.span) {
                self.push(
                    Diagnostic::error(
                        "E1002",
                        t.name.span,
                        Text::new(format!("type `{}` is defined more than once", t.name.name)),
                    )
                    .with_note(prev, Text::new("first defined here")),
                );
                continue;
            }
            let mut stack = Vec::new();
            let ty = self.resolve_alias(&t.name.name, &decls, &mut stack);
            self.type_spans.insert(t.name.name.clone(), t.name.span);
            let base = modules::base_name(&t.name.name).to_string();
            self.note_typed(t.name.span, format!("type {base} = "), &ty);
            self.aliases.insert(t.name.name.clone(), ty);
        }
    }

    fn resolve_alias(
        &mut self,
        name: &str,
        decls: &HashMap<String, &TypeDecl>,
        stack: &mut Vec<String>,
    ) -> Ty {
        if let Some(ty) = self.aliases.get(name) {
            return ty.clone();
        }
        let decl = decls[name];
        if stack.iter().any(|s| s == name) {
            self.error(
                "E1006",
                decl.name.span,
                Text::new(format!("type `{name}` refers to itself")),
            );
            return Ty::Error;
        }
        stack.push(name.to_string());
        // Names inside the alias are resolved in the alias's own module.
        let saved = std::mem::replace(
            &mut self.scopes_mod.current,
            modules::module_of(name).to_string(),
        );
        let params = self.alias_params.get(name).cloned().unwrap_or_default();
        let saved_params = std::mem::replace(&mut self.type_params, params);
        let ty = self.lower_type_with(&decl.ty, &mut |c, n| {
            if decls.contains_key(n) {
                // The alias may be resolved while another one's parameters
                // are in scope; it has its own.
                let outer = std::mem::take(&mut c.type_params);
                let ty = c.resolve_alias(n, decls, stack);
                c.type_params = outer;
                Some(ty)
            } else {
                c.aliases.get(n).cloned()
            }
        });
        self.type_params = saved_params;
        stack.pop();
        self.scopes_mod.current = saved;
        self.aliases.insert(name.to_string(), ty.clone());
        ty
    }

    /// The names of declared type parameters; a repeated one is `E1002`.
    fn type_param_names(&mut self, params: &[Ident]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for tp in params {
            if out.contains(&tp.name) {
                self.error(
                    "E1002",
                    tp.span,
                    Text::new(format!("type parameter `{}` is listed twice", tp.name)),
                );
            }
            out.push(tp.name.clone());
        }
        out
    }

    /// Converts a written type into a [`Ty`].
    fn lower_type(&mut self, t: &TypeExpr) -> Ty {
        self.lower_type_with(t, &mut |c, n| c.aliases.get(n).cloned())
    }

    fn lower_type_with(
        &mut self,
        t: &TypeExpr,
        alias: &mut dyn FnMut(&mut Checker, &str) -> Option<Ty>,
    ) -> Ty {
        match &t.kind {
            // `()` is another way to write `Unit`.
            TypeExprKind::Tuple(items) if items.is_empty() => Ty::Unit,
            TypeExprKind::Tuple(items) => Ty::Tuple(
                items
                    .iter()
                    .map(|i| self.lower_type_with(i, alias))
                    .collect(),
            ),
            TypeExprKind::Fn { params, ret } => {
                let params = params
                    .iter()
                    .map(|p| self.lower_type_with(p, alias))
                    .collect();
                let ret = self.lower_type_with(ret, alias);
                Ty::Fn(params, Box::new(ret))
            }
            TypeExprKind::Record(fields) => {
                let mut out: Vec<(String, Ty)> = Vec::new();
                for (name, fty) in fields {
                    if out.iter().any(|(n, _)| n == &name.name) {
                        self.error(
                            "E1002",
                            name.span,
                            Text::new(format!("field `{}` is listed twice", name.name)),
                        );
                        continue;
                    }
                    let ty = self.lower_type_with(fty, alias);
                    out.push((name.name.clone(), ty));
                }
                Ty::record(out)
            }
            TypeExprKind::Named { name, args } => {
                let mut lowered: Vec<Ty> = args
                    .iter()
                    .map(|a| self.lower_type_with(a, alias))
                    .collect();
                let arity = match name.name.as_str() {
                    "Int" | "Float" | "Bool" | "String" | "Unit" | "Range" | "Duration" | "Db"
                    | "HttpRequest" | "HttpResponse" => 0,
                    "List" | "Option" | "Future" => 1,
                    "Result" => 2,
                    "Map" => 2,
                    "Set" => 1,
                    param if args.is_empty() && self.type_params.iter().any(|p| p == param) => {
                        return Ty::Param(param.to_string());
                    }
                    _ => {
                        let Some(resolved) = self.resolve_type_name(name, true) else {
                            return Ty::Error;
                        };
                        let other = resolved.as_str();
                        if let Some(def) = self.type_spans.get(other).copied() {
                            self.note_def(name.span, def);
                        }
                        if let Some(info) = self.enums.get(other) {
                            let want = info.params.len();
                            if lowered.len() != want {
                                self.wrong_type_args(name, want, args.len(), t.span);
                                return Ty::Error;
                            }
                            let base = modules::base_name(other).to_string();
                            self.note_text(name.span, format!("enum {base}"));
                            return Ty::Enum(other.to_string(), lowered);
                        }
                        if let Some(ty) = alias(self, other) {
                            let params = self.alias_params.get(other).cloned().unwrap_or_default();
                            if lowered.len() != params.len() {
                                self.wrong_type_args(name, params.len(), args.len(), t.span);
                                return Ty::Error;
                            }
                            let map: Vec<(String, Ty)> = params.into_iter().zip(lowered).collect();
                            let ty = ty.substitute(&map);
                            let base = modules::base_name(other).to_string();
                            self.note_typed(name.span, format!("type {base} = "), &ty);
                            return ty;
                        }
                        let mut diag = Diagnostic::error(
                            "E1006",
                            name.span,
                            Text::new(format!("unknown type `{other}`")),
                        );
                        let mut known: Vec<String> = builtins::BUILTIN_TYPES
                            .iter()
                            .map(|s| s.to_string())
                            .collect();
                        known.extend(self.aliases.keys().cloned());
                        if let Some(s) = suggest(other, &known) {
                            diag = diag.with_hint(Text::new(format!("did you mean `{s}`?")));
                        }
                        self.push(diag);
                        return Ty::Error;
                    }
                };
                if lowered.len() != arity {
                    self.wrong_type_args(name, arity, lowered.len(), t.span);
                    return Ty::Error;
                }
                match name.name.as_str() {
                    "Int" => Ty::Int,
                    "Float" => Ty::Float,
                    "Bool" => Ty::Bool,
                    "String" => Ty::Str,
                    "Unit" => Ty::Unit,
                    "Range" => Ty::Range,
                    "Duration" => Ty::Duration,
                    "Db" => Ty::Db,
                    "HttpRequest" => stdextra::http_request_ty(),
                    "HttpResponse" => stdextra::http_reply_ty(),
                    "List" => Ty::list(lowered.remove(0)),
                    "Option" => Ty::option(lowered.remove(0)),
                    "Future" => Ty::future(lowered.remove(0)),
                    "Set" => {
                        let elem = lowered.remove(0);
                        self.check_set_element(&elem, t.span);
                        Ty::set(elem)
                    }
                    "Map" => {
                        let v = lowered.pop().expect("arity 2");
                        let k = lowered.pop().expect("arity 2");
                        self.check_map_key(&k, t.span);
                        Ty::map(k, v)
                    }
                    _ => {
                        let e = lowered.pop().expect("arity 2");
                        Ty::result(lowered.pop().expect("arity 2"), e)
                    }
                }
            }
        }
    }

    fn wrong_type_args(&mut self, name: &Ident, want: usize, got: usize, span: Span) {
        self.error(
            "E1006",
            span,
            Text::new(format!(
                "type `{}` takes {want} type argument(s) but {got} were given",
                name.name
            )),
        );
    }

    fn collect_fns(&mut self, program: &Program) {
        for item in &program.items {
            let Item::Fn(f) = item else { continue };
            self.enter_module_of(&f.name.name);
            let name = &f.name.name;
            let base = modules::base_name(name);
            if BUILTIN_FUNCTIONS.contains(&base) || CONSTRUCTORS.contains(&base) {
                self.error(
                    "E1002",
                    f.name.span,
                    Text::new(format!(
                        "`{name}` is a built-in function and cannot be redefined"
                    )),
                );
                continue;
            }
            if let Some(prev) = self.fns.get(name) {
                let prev = prev.name_span;
                self.push(
                    Diagnostic::error(
                        "E1002",
                        f.name.span,
                        Text::new(format!("function `{name}` is defined more than once")),
                    )
                    .with_note(prev, Text::new("first defined here")),
                );
                continue;
            }
            let mut type_params: Vec<String> = Vec::new();
            for tp in &f.type_params {
                if type_params.contains(&tp.name) {
                    self.error(
                        "E1002",
                        tp.span,
                        Text::new(format!("type parameter `{}` is listed twice", tp.name)),
                    );
                }
                type_params.push(tp.name.clone());
            }
            self.type_params = type_params.clone();
            let mut params: Vec<(String, Ty)> = Vec::new();
            let mut defaults: Vec<(String, Expr)> = Vec::new();
            for p in &f.params {
                if let Some(d) = &p.default {
                    // Kept even when wrong, so that calls do not report it too.
                    defaults.push((p.name.name.clone(), d.clone()));
                    if !expr::is_constant(d) {
                        self.push(
                            Diagnostic::error(
                                "E2010",
                                d.span,
                                Text::new(
                                    "a default value must be a constant: a number, text, `true`, `None`, `[]`, ..."),
                            )
                            .with_hint(Text::new(
                                "compute other values in the function: take an `Option` and use `x.unwrap_or(...)`")),
                        );
                    }
                }
                let ty = self.lower_type(&p.ty);
                if params.iter().any(|(n, _)| n == &p.name.name) {
                    self.error(
                        "E1002",
                        p.name.span,
                        Text::new(format!("parameter `{}` is listed twice", p.name.name)),
                    );
                }
                params.push((p.name.name.clone(), ty));
            }
            let ret = f.ret.as_ref().map_or(Ty::Unit, |t| self.lower_type(t));
            self.type_params.clear();
            let bounds = self.resolve_bounds(f);
            let declared = f.effects.as_ref().map(|set| {
                let mut names = BTreeSet::new();
                for e in &set.effects {
                    if KNOWN_EFFECTS.contains(&e.name.as_str()) {
                        names.insert(e.name.clone());
                    } else {
                        self.push(
                            Diagnostic::error(
                                "E3003",
                                e.span,
                                Text::new(format!("unknown effect `{}`", e.name)),
                            )
                            .with_hint(Text::new(format!(
                                "known effects: {}",
                                KNOWN_EFFECTS.join(", ")
                            ))),
                        );
                    }
                }
                (names, set.span)
            });
            self.fns.insert(
                name.clone(),
                FnSig {
                    params,
                    defaults,
                    ret,
                    declared,
                    type_params: f.type_params.iter().map(|t| t.name.clone()).collect(),
                    bounds,
                    is_pub: f.is_pub,
                    is_async: f.is_async,
                    name_span: f.name.span,
                    contracts: f
                        .contracts
                        .iter()
                        .map(|c| format!("{} {}", c.kind.keyword(), c.text))
                        .collect(),
                },
            );
        }
    }

    fn check_const(&mut self, c: &mut ConstDecl) {
        let name = &c.name.name;
        let clash = self.fns.contains_key(name)
            || BUILTIN_FUNCTIONS.contains(&name.as_str())
            || CONSTRUCTORS.contains(&name.as_str());
        let ty = match &c.ty {
            Some(t) => {
                let ty = self.lower_type(t);
                self.check_expr_against(&mut c.value, &ty);
                let shape = self.shape_of(t);
                Self::wrap_checked(&mut c.value, shape, format!("the value of `{name}`"));
                ty
            }
            None => self.check_expr(&mut c.value, None),
        };
        let pending = std::mem::take(&mut self.pending_values);
        self.fill_pending_values(pending, &mut |visit| walk::exprs(&mut c.value, visit));
        if clash {
            self.error(
                "E1002",
                c.name.span,
                Text::new(format!("`{name}` is already defined as a function")),
            );
        } else if let Some((_, prev)) = self.consts.get(name) {
            let prev = *prev;
            self.push(
                Diagnostic::error(
                    "E1002",
                    c.name.span,
                    Text::new(format!("constant `{name}` is defined more than once")),
                )
                .with_note(prev, Text::new("first defined here")),
            );
        } else {
            self.consts.insert(name.clone(), (ty, c.name.span));
        }
    }

    /// Replaces each placeholder of `pending` with the implementations its
    /// function needs, now that the types are known; `walk` visits the
    /// expressions where the placeholders are.
    fn fill_pending_values(&mut self, pending: Vec<PendingValue>, walk: &mut walk::Walker<'_>) {
        if pending.is_empty() {
            return;
        }
        let mut dicts: HashMap<String, Vec<Arg>> = HashMap::new();
        for p in pending {
            let mut args = Vec::new();
            self.pass_dictionaries(&p.name, &p.bounds, &p.map, &mut args, p.span);
            dicts.insert(p.placeholder, args);
        }
        walk(&mut |e| {
            if let ExprKind::Call { args, .. } = &mut e.kind
                && let Some(Arg {
                    value:
                        Expr {
                            kind: ExprKind::Name(n),
                            ..
                        },
                    ..
                }) = args.last()
                && let Some(extra) = dicts.remove(n)
            {
                args.pop();
                args.extend(extra);
            }
        });
    }

    fn check_fn(&mut self, f: &mut FnDecl) {
        let Some(sig) = self.fns.get(&f.name.name).cloned() else {
            return;
        };
        self.ret_ty = Some(sig.ret.clone());
        self.in_async = sig.is_async;
        self.type_params = sig.type_params.clone();
        self.bounds = sig.bounds.clone();
        self.all_bounds.extend(sig.bounds.iter().cloned());
        self.note_fn(f.name.span, &f.name.name);
        self.loop_depth = 0;
        self.push_scope();
        // A default value is checked once, here, against its parameter.
        for (p, (_, ty)) in f.params.iter_mut().zip(&sig.params) {
            if let Some(d) = p.default.as_mut().filter(|d| expr::is_constant(d)) {
                self.check_expr_against(d, ty);
            }
        }
        for (p, (_, ty)) in f.params.iter().zip(&sig.params) {
            self.declare(&p.name, ty.clone(), false, true);
        }
        self.check_contracts(f, &sig);
        // A trait's default body sees the names of the trait's module.
        let module = self.default_bodies.get(&f.name.name).cloned();
        let saved = module.map(|m| std::mem::replace(&mut self.scopes_mod.current, m));
        self.check_block(&mut f.body);
        if let Some(m) = saved {
            self.scopes_mod.current = m;
        }
        self.pop_scope();
        let pending = std::mem::take(&mut self.pending_values);
        self.fill_pending_values(pending, &mut |visit| {
            walk::exprs_in_block(&mut f.body, visit);
            for c in &mut f.contracts {
                walk::exprs(&mut c.cond, visit);
                if let Some(m) = &mut c.message {
                    walk::exprs(m, visit);
                }
            }
        });
        self.ret_ty = None;
        self.type_params.clear();
        self.bounds.clear();

        if !matches!(sig.ret, Ty::Unit | Ty::Error) && !expr::block_diverges(&f.body) {
            let ret = self.subst.show(&sig.ret);
            let close = Span {
                start: f.body.span.end.saturating_sub(1),
                end: f.body.span.end,
            };
            self.push(
                Diagnostic::error(
                    "E2007",
                    close,
                    Text::new(format!(
                        "function `{}` may finish without returning a `{ret}`",
                        f.name.name
                    )),
                )
                .with_note(f.name.span, Text::new("function declared here"))
                .with_hint(Text::new("make sure every path ends with `return`")),
            );
        }
    }

    // ----- contracts ---------------------------------------------------------

    /// Checks each `requires` and `ensures` condition: a `Bool` over the
    /// parameters (and `result` in `ensures`), with no effects and no
    /// `await`. The message is a string.
    fn check_contracts(&mut self, f: &mut FnDecl, sig: &FnSig) {
        if f.contracts.is_empty() {
            return;
        }
        if f.contracts.iter().any(|c| c.kind == ContractKind::Ensures)
            && let Some(p) = f.params.iter().find(|p| p.name.name == "result")
        {
            self.push(
                Diagnostic::error(
                    "E1002",
                    p.name.span,
                    Text::new("a function with `ensures` cannot have a parameter named `result`"),
                )
                .with_hint(Text::new(
                    "`result` is the returned value inside `ensures`; rename the parameter",
                )),
            );
        }
        let saved_usage = std::mem::take(&mut self.usage);
        let saved_async = std::mem::replace(&mut self.in_async, false);
        self.in_contract = true;
        for c in &mut f.contracts {
            // A clause from a trait sees the names of the trait's module.
            let module = self.trait_clauses.get(&(c.span.start, c.span.end));
            let saved = module
                .cloned()
                .map(|m| std::mem::replace(&mut self.scopes_mod.current, m));
            self.push_scope();
            if c.kind == ContractKind::Ensures {
                let result = Ident {
                    name: "result".into(),
                    span: c.span,
                };
                self.declare(&result, sig.ret.clone(), false, false);
            }
            self.check_condition(&mut c.cond);
            if let Some(m) = &mut c.message {
                self.check_expr_against(m, &Ty::Str);
            }
            self.pop_scope();
            if let Some(m) = saved {
                self.scopes_mod.current = m;
            }
            let usage = std::mem::take(&mut self.usage);
            self.contract_usage.push((c.cond.span, usage));
        }
        self.in_contract = false;
        self.in_async = saved_async;
        self.usage = saved_usage;
    }

    /// `E3005`: a contract condition performs an effect.
    fn check_contract_effects(&mut self, effects: &HashMap<String, BTreeSet<String>>) {
        for (span, u) in std::mem::take(&mut self.contract_usage) {
            let mut actual = BTreeSet::new();
            for (e, _) in &u.direct {
                actual.insert(e.clone());
            }
            for (callee, _) in &u.calls {
                if let Some(es) = effects.get(callee) {
                    actual.extend(es.iter().cloned());
                }
            }
            if let Some(eff) = actual.iter().next() {
                let site = effect_site(eff, &u, effects);
                let site = if site == Span::default() { span } else { site };
                self.push(
                    Diagnostic::error(
                        "E3005",
                        site,
                        Text::new(format!("a contract's condition performs effect `{eff}`")),
                    )
                    .with_hint(Text::new(
                        "conditions in `requires`, `ensures` and `where` must have no effects; they only look at values",
                    )),
                );
            }
        }
    }

    // ----- effects -----------------------------------------------------------

    fn check_fn_effects(
        &mut self,
        usage: &HashMap<String, Usage>,
        effects: &HashMap<String, BTreeSet<String>>,
    ) {
        let mut names: Vec<&String> = usage.keys().collect();
        names.sort_by_key(|n| self.fns.get(*n).map(|s| s.name_span.start));
        for name in names {
            let Some(sig) = self.fns.get(name).cloned() else {
                continue;
            };
            let actual = &effects[name];
            match &sig.declared {
                Some((declared, set_span)) => {
                    for eff in actual.difference(declared) {
                        let site = effect_site(eff, &usage[name], effects);
                        let listed = format_effects(declared);
                        self.push(
                            Diagnostic::error(
                                "E3001",
                                site,
                                Text::new(
                                    format!(
                                        "function `{name}` performs effect `{eff}` but declares only `!{{{listed}}}`"
                                    )),
                            )
                            .with_label(Text::new(
                                format!("`{eff}` happens here")))
                            .with_note(
                                *set_span,
                                Text::new("declared effects"),
                            )
                            .with_hint(Text::new(
                                format!("add `{eff}` to the effect list"))),
                        );
                    }
                }
                None if sig.is_pub && !actual.is_empty() => {
                    let all = format_effects(actual);
                    self.push(
                        Diagnostic::error(
                            "E3002",
                            sig.name_span,
                            Text::new(format!("public function `{name}` must declare its effects")),
                        )
                        .with_hint(Text::new(format!(
                            "add `!{{{all}}}` after the parameter list (and return type)"
                        ))),
                    );
                }
                None => {}
            }
        }
    }

    fn check_const_effects(
        &mut self,
        usage: &[(Ident, Usage)],
        effects: &HashMap<String, BTreeSet<String>>,
    ) {
        for (name, u) in usage {
            let mut actual = BTreeSet::new();
            for (e, _) in &u.direct {
                actual.insert(e.clone());
            }
            for (callee, _) in &u.calls {
                if let Some(es) = effects.get(callee) {
                    actual.extend(es.iter().cloned());
                }
            }
            if let Some(eff) = actual.iter().next() {
                let site = effect_site(eff, u, effects);
                self.push(
                    Diagnostic::error(
                        "E3004",
                        site,
                        Text::new(format!(
                            "the value of file-level constant `{}` performs effect `{eff}`",
                            name.name
                        )),
                    )
                    .with_hint(Text::new(
                        "file-level constants must be pure; compute this inside `main` instead",
                    )),
                );
            }
        }
    }
}

/// Transitive effects of every function, as a fixed point over the call graph
/// (handles recursion and mutual recursion).
fn infer_effects(usage: &HashMap<String, Usage>) -> HashMap<String, BTreeSet<String>> {
    let mut effects: HashMap<String, BTreeSet<String>> = usage
        .iter()
        .map(|(name, u)| {
            (
                name.clone(),
                u.direct.iter().map(|(e, _)| e.clone()).collect(),
            )
        })
        .collect();
    loop {
        let mut changed = false;
        for (name, u) in usage {
            let mut gained = BTreeSet::new();
            for (callee, _) in &u.calls {
                if let Some(es) = effects.get(callee) {
                    gained.extend(es.iter().cloned());
                }
            }
            let mine = effects.get_mut(name).expect("present");
            let before = mine.len();
            mine.extend(gained);
            changed |= mine.len() != before;
        }
        if !changed {
            return effects;
        }
    }
}

/// The first place in a body where `eff` happens, directly or via a call.
fn effect_site(eff: &str, usage: &Usage, effects: &HashMap<String, BTreeSet<String>>) -> Span {
    let direct = usage.direct.iter().find(|(e, _)| e == eff).map(|(_, s)| *s);
    let via_call = usage
        .calls
        .iter()
        .find(|(callee, _)| effects.get(callee).is_some_and(|es| es.contains(eff)))
        .map(|(_, s)| *s);
    match (direct, via_call) {
        (Some(a), Some(b)) => {
            if a.start <= b.start {
                a
            } else {
                b
            }
        }
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => Span::default(),
    }
}

fn format_effects(set: &BTreeSet<String>) -> String {
    set.iter().cloned().collect::<Vec<_>>().join(", ")
}

/// The closest candidate within a small edit distance, if any.
fn suggest(name: &str, candidates: &[String]) -> Option<String> {
    let limit = (name.chars().count() / 3).clamp(1, 3);
    candidates
        .iter()
        .filter(|c| c.as_str() != name)
        .map(|c| (edit_distance(name, c), c))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, c)| c.clone())
}

/// Optimal-string-alignment distance: Levenshtein plus adjacent swaps, so
/// the common typo `cuont` is one edit away from `count`.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests;
