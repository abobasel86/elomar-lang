//! Calling a program's functions one after another, with chosen arguments,
//! in one interpreter: what `elomar test --fuzz` runs (since 2.2).

use elomar_ast::{ContractKind, Item, Program};
use elomar_diagnostics::{Span, Text};

use crate::value::Value;
use crate::{AiRuntime, Flow, FsPolicy, Host, Interpreter, RuntimeError, stdextra};

/// What one call did.
#[derive(Debug)]
pub enum CallOutcome {
    /// The arguments break the function's `requires` (or a parameter's
    /// `where`): the call did not happen.
    Rejected,
    Returned(Value),
    Failed(RuntimeError),
}

/// Calls functions of one program; see [`with_caller`].
pub struct Caller<'a, 'p, 'h> {
    interp: &'a mut Interpreter<'p, 'h>,
}

impl Caller<'_, '_, '_> {
    /// Whether `v` satisfies the `where` clauses of the type `ty` (its full
    /// name). A clause that fails to run counts as not satisfied.
    pub fn satisfies(&mut self, ty: &str, v: &Value) -> bool {
        matches!(self.interp.clauses(ty, v), Ok(None))
    }

    /// Calls `name` with `args`, stopping it with `R0013` after `limit_ms`.
    pub fn call(&mut self, name: &str, args: Vec<Value>, limit_ms: i64) -> CallOutcome {
        let interp = &mut *self.interp;
        let Some(f) = interp.fns.get(name).copied() else {
            return CallOutcome::Failed(RuntimeError::new(
                "E1005",
                Span::default(),
                Text::new(format!("no `{name}` function found")),
            ));
        };
        match interp.check_contracts(f, ContractKind::Requires, &args, None, f.name.span) {
            Ok(()) => {}
            Err(Flow::Error(e)) if e.code == "R0014" || e.code == "R0015" => {
                return CallOutcome::Rejected;
            }
            Err(flow) => return CallOutcome::Failed(flow.into_error()),
        }
        let stack = interp.vm.stack.len();
        let (frames, depth) = (interp.frames.len(), interp.vm.depth);
        interp
            .deadlines
            .push(stdextra::now_ms().saturating_add(limit_ms.max(0)));
        let result = interp.call_fn(f, args, f.name.span);
        interp.deadlines.clear();
        interp.vm.stack.truncate(stack);
        interp.frames.truncate(frames);
        interp.vm.depth = depth;
        match result {
            Ok(v) => CallOutcome::Returned(v),
            Err(flow) => {
                let mut err = flow.into_error();
                if err.code == "R0013" {
                    err.message = Text::new(format!(
                        "the call ran longer than {limit_ms} ms and was stopped"
                    ));
                }
                CallOutcome::Failed(err)
            }
        }
    }
}

/// Sets up `program` (its constants) and gives `body` a [`Caller`].
pub fn with_caller<T>(
    program: &Program,
    host: &mut dyn Host,
    ai: &mut AiRuntime,
    fs: FsPolicy,
    body: impl FnOnce(&mut Caller) -> T,
) -> Result<T, RuntimeError> {
    let mut interp = Interpreter::new(program, host, ai, fs);
    for item in &program.items {
        if let Item::Const(c) = item {
            let v = interp.eval(&c.value).map_err(Flow::into_error)?;
            interp.globals.insert(c.name.name.clone(), v);
        }
    }
    Ok(body(&mut Caller {
        interp: &mut interp,
    }))
}
