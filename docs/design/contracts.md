# Design: contracts (`requires` and `ensures`)

Status: **implemented** for Elomar-Lang 2.1 (see `docs/grammar.md` §4.17).
Differences from this proposal: the VM runs a function with contracts
through the same checked call as the tree walker instead of compiling the
checks into its bytecode, and a broken `ensures` has a note at the call
rather than at the `return`.

## Why

More and more code is written by AI models, and a reader has to trust it.
Elomar-Lang already checks a lot before a program runs:

- types;
- effects (`!{net, fs}`);
- permissions in `elomar.toml`;
- the shape of AI answers (`ai.infer<T>`).

Types cannot say *which* values are valid. `Int` allows `0` as a divisor,
`List<T>` allows an empty list, and a returned `Float` may fall outside
`0.0..=1.0`. Today such rules live in comments, or in `assert` calls at the
top of a function body, where a reader, an editor or a model can miss them.

Anthropic's [Rattle](https://github.com/anthropics/rattle) (December 2026)
attaches `requires` and `ensures` contracts to functions and *proves* them
with a proof assistant, down to machine code. That gives the strongest
guarantee there is, but it asks every author to write proofs.

This proposal takes the same contracts and **checks them while the program
runs** and in tests, with no proofs. That is the approach of Eiffel, Ada
2012 and Racket. The contracts become part of the function's visible
signature. People, the editor and AI models all read them, and the program
stops at the first broken contract, with a message that says whose fault
it is.

## The feature in one example

```elomar
fn divide(a: Int, b: Int) -> Int
    requires b != 0, "cannot divide by zero"
    ensures result * b + a % b == a
{
    return a div b
}

fn average(xs: List<Float>) -> Float
    requires !xs.is_empty()
    ensures result >= xs.min().unwrap_or(0.0) && result <= xs.max().unwrap_or(0.0)
{
    return xs.sum() / to_float(xs.length)
}

fn main() {
    print(divide(7, 2))       // 3
    print(divide(1, 0))       // stops: R0014, blames this line
}
```

```text
error[R0014]: `divide` was called with values its contract does not allow
 --> main.elo:16:11
   |
16 |     print(divide(1, 0))
   |           ^^^^^^^^^^^^ this call
   = note: `requires b != 0` is false (b = 0): cannot divide by zero
   = note: the contract is at main.elo:2:5
```

## Syntax

```ebnf
fn_decl     = [ "pub" ] , [ "async" ] , "fn" , IDENT , [ type_params ] ,
              "(" , [ params ] , ")" , [ "->" , type ] , [ effects ] ,
              { contract } , block ;
contract    = ( "requires" | "ensures" ) , expr , [ "," , STRING ] ;
```

- **Clauses:** a function has any number of clauses. Each one usually
  stands on its own line, indented, and the `{` of the body goes on the
  line after the last clause. `elomar fmt` writes them that way. Clauses
  may also stay on one line:
  `fn f(x: Int) -> Int requires x > 0 {`.
- **Contextual keywords:** `requires` and `ensures` are keywords only in
  this position, between the signature and the body. A variable named
  `requires` elsewhere keeps working, so no existing program breaks.
- **The optional message** is a string literal. Like any string it may use
  `{...}` with the parameters, for example
  `requires n >= 0, "n is {n}"`.
- **Where clauses are allowed:** on functions and on methods in an `impl`.
  Trait method signatures and lambdas cannot have them in 2.1 (`E0101`;
  see "Later").

## Meaning

- **`requires cond`** is checked when the call starts, after the arguments
  are bound and default values are filled, and before the body runs. It
  is the caller's promise. When it fails, the **caller** broke the
  contract, and the error points at the call.
- **`ensures cond`** is checked each time the function returns, on every
  path: `return`, the end of the body and an early return from `?`. It is
  the function's promise. When it fails, the **function** broke the
  contract, and the error points at the clause and at the `return` that
  gave the value.
- **The returned value** is called `result` inside `ensures`. For a
  function with no return type, `result` is `()` and is rarely useful.
  Naming a parameter `result` in a function that has `ensures` is `E1002`.
- **No `old(x)`:** parameters cannot be reassigned and values are copied on
  write, so inside `ensures` a parameter still has the value it was called
  with.
- **Order:** clauses are checked in the order written, and the first false
  one stops the program.
- **`async fn`:** `requires` is checked when the body starts running (when
  the future is first awaited), and `ensures` when it finishes.

## What a condition may contain (checked before running)

| Rule | Code |
|---|---|
| A condition is a `Bool` | `E2003` (the existing "condition must be a `Bool`") |
| `result` exists only inside `ensures` | `E1001` (unknown name) |
| A condition has no effects: no `print`, `ai`, `net`, `fs`, `db`, ... It may call functions whose inferred effects are empty | `E3005` (new) |
| No `await` in a condition | `E2013` (new message: "`await` cannot be used in a contract") |
| The message is a string literal | `E0101` |

Conditions without effects keep contracts safe to check, to skip (see
"Switching contracts off") and to run on any core. The parallel analysis
of 1.2 treats them like any pure expression.

## Errors

One new runtime error, `R0014` (a contract was broken), with two messages:

- **`requires`:** "`f` was called with values its contract does not allow".
  The span is the call. It is the caller's bug.
- **`ensures`:** "`f` returned a value its contract does not allow". The
  span is the clause, with a note at the `return`. It is the function's bug.

Each message shows:

- the source text of the clause;
- the value of every parameter named in the clause, and of `result`;
- the clause's message, if it has one.

Values are printed as `print` prints them, cut to 200 characters.

`R0014` is a runtime error like the others. In `elomar test`, a broken
contract fails the test and shows the message. Under `elomar run`, the
program stops with exit code 1.

## Where contracts show

- **Errors:** the "signature:" hint (as in `E2002`) lists the clauses.
- **The editor:** hover and signature help show the clauses under the
  signature.
- **AI tools (`ai.run`, `agent.run`):** today, wrong arguments from a
  model are not run, and an error goes back to the model so it can correct
  itself (§4.6.3). A broken `requires` on a tool function is handled the
  same way: the tool is not run, and the model receives the clause and its
  message, for example `requires b != 0: cannot divide by zero`. The
  model's mistake then never stops the program. The clauses are also added
  to the tool's description, so the model sees the rule before calling.
  This is the AI-native part of the feature: contracts become rules the
  model is told and that the engine enforces.

## Switching contracts off

Contracts are **on by default**, in `run`, `test`, the playground and
both engines.

- `elomar run --contracts=requires` checks only `requires`. A library's
  promises are then trusted, and its callers are still checked.
- `elomar run --contracts=off` checks nothing, for measured hot paths.
- `elomar test` always checks every contract and ignores these flags.

The flags exist because a check costs one evaluation of the condition per
call. Measuring that cost on `examples/` is part of the implementation.

## Implementation plan

1. **Lexer and parser.**
   - Add `requires` and `ensures` as contextual identifiers.
   - Add `contracts: Vec<Contract>` to `FnDecl`, where
     `Contract { kind, cond: Expr, message: Option<Expr>, span }`.
   - Allow line breaks between the signature, the clauses and the `{`.
2. **Checker.**
   - Check each condition against `Bool`, with the parameters in scope and
     `result` in scope for `ensures`.
   - Infer the condition's effects and report `E3005` when it has any.
   - Show the clauses in the hover and signature text (`ide.rs`, the
     `E2002` hint).
3. **Tree engine.** In `enter_fn`, check `requires` after binding the
   parameters. Check `ensures` where the call's value is produced, which
   covers `return`, the end of the body and `?`. On failure, raise
   `R0014` with the call span or the clause span.
4. **VM.** Compile `requires` into the function's prologue. Compile
   `ensures` before every `Return` instruction, with `result` in the return
   register. For the blame, the call instruction's span is passed to the
   check.
5. **AI tools.** Before running a tool function, check its `requires`, and
   on failure send the message back to the model. Add the clauses to the
   tool description.
6. **Formatter.** Indent each clause one level and put the body's `{` on
   its own line after the last clause.
7. **Flags.** Add `--contracts=on|requires|off` to `run`. Tests always use
   `on`.
8. **Tests.**
   - An engine-agreement program (`tests/engines/contracts.elo`).
   - Failing programs for `E3005` and for a non-`Bool` condition.
   - Runtime tests for both `R0014` messages and their spans.
   - The parser, the formatter, a hover, and an `ai.run` mock script where
     the model breaks a `requires` and then corrects itself.
9. **Docs.** The specification (`docs/grammar.md`), a new section in
   lesson 3 (`site/en/03-control.md`), the CHANGELOG and the news.

## Later (not in 2.1)

Contract testing and invariants on types are in 2.2, contracts on trait
methods and checks of constants in 2.3; see
[where-and-fuzz.md](where-and-fuzz.md).

- **Contracts on trait methods.** Every implementation would inherit them,
  so a caller of `Shape.area` could rely on `ensures result >= 0.0` for
  any shape.
- **Contract testing.** `elomar test --contracts-fuzz` would call each
  `pub` function with generated arguments that satisfy its `requires`, and
  report any `ensures` that fails. It is property testing with the
  properties already written down, and the closest step toward
  verification that needs no proofs.
- **Simple static checks.** A call whose arguments are constants that
  break a simple `requires` (`divide(1, 0)`) could be reported by
  `elomar check` before running.
- **Invariants on types.** `type Percent = Float where self >= 0.0 && self
  <= 100.0` would be checked when a value is made, including values from
  `ai.infer<Percent>`.

## Not in this proposal

- **Proofs.** Contracts are checked by running the program, so they show
  that a contract was broken, not that it never can be. That is the gap
  Rattle closes with AnTT, and it is out of scope here.
