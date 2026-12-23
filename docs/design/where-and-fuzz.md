# Design: types with rules (`where`) and `elomar test --fuzz`

Status: **implemented** for Elomar-Lang 2.2 (see `docs/grammar.md` §4.18
and §4.18.1). Both come from the "Later" list of
[contracts.md](contracts.md).

## Why

Contracts (2.1) put rules on functions. Many rules belong to a kind of
value instead: a percent is between 0 and 100 wherever it appears. Written
as `requires`, the same rule is repeated on every function that takes a
percent, and forgotten on some. Written once on the type, it is checked
everywhere, including in the answers of a model, where wrong values are
most likely.

Contracts only catch a mistake when a program happens to run into it.
Fuzzing runs into it on purpose: the conditions are already written, so
they can be tested with many made-up arguments without writing a test.

## Types with rules

```elomar
type Percent = Float where self >= 0.0 && self <= 100.0, "a percent is between 0 and 100"
```

### Decisions

- **The type stays a type alias.** Aliases in Elomar-Lang are structural:
  a `Percent` is a `Float`. A new nominal type would need conversions in
  and out (`Percent(50.0)`, `p.value`) and would break code that passes
  floats around. So a value cannot carry "already checked"; instead it is
  checked where it enters a place whose **written** type holds the type.
- **Where values are checked:** `let`/`var` with a written type, constants,
  assignments to such variables (`x += 1.0` becomes `x = x + 1.0`),
  parameters (as `requires`, before the written ones) and results (as
  `ensures`), the answers of `ai.infer<T>`/`agent.run<T>`, and
  `json.parse<T>`. Lambda parameters are not checked; the next checked
  place catches them. (Values changed in place are checked since 2.3.)
- **Deep checks.** The checker turns each written type into a `Shape`: where
  in the value the rules are (`List(Where("Percent", Any))`). Parts with no
  rules become `Any` and cost nothing; a type with no rules anywhere adds
  no check at all. Enums get a table of shapes per variant
  (`Program.enum_shapes`), with `Param(i)` for their type parameters, so
  recursive and generic enums work.
- **How the run time sees it.** Nothing new runs at run time except
  `ExprKind::Checked { value, shape, what }`, which the checker wraps
  around `let` and `=` values, and the `requires`/`ensures` clauses it
  adds to functions (their condition is a `Checked`). So both engines, the
  `--contracts` switch, tool calls and fuzzing all handle rules through the
  contract code. The VM has one new instruction, `Check`.
- **Errors.** `R0015`, separate from `R0014`, because the fix is different:
  the value is wrong, not the call. The message says where the value went
  ("argument `xs` of `average`") and whether the bad part is inside it
  ("holds a value that is not a valid `Percent`").
- **Models.** The rules are added to the instructions ("Rules for the
  answer: ..."), so a model can get them right the first time; an answer
  that still breaks one is `InvalidStructuredOutput`, exactly like an answer
  of the wrong shape. Values from models and JSON are checked even with
  `--contracts=off`: they come from outside, like the shape checks.

## `elomar test --fuzz`

### Decisions

- **Which functions:** every function with a contract, including rules
  from parameter types, that is not `async`, not generic and performs no
  effects (calling a function that prints or calls a model hundreds of
  times would be slow, costly or harmful). The skipped ones are listed
  with the reason, so nothing is left out silently.
- **Values from types.** The checker gives the CLI a `Gen` per parameter,
  built from its resolved type, with `Where` where the written type has
  rules. Values for a type with rules are made again until they satisfy
  them (up to 30 times), so `List<Percent>` is not almost always rejected.
- **Small first.** Edge values (`0`, `-1`, `""`, `[]`, `None`, `100.0`)
  come often and sizes grow during the run; most bugs show on small or
  empty values.
- **Rejected is not failed.** Arguments that break the function's own
  `requires` are thrown away: the function never promised anything for
  them. Every other error is a failure, including a broken `requires` of a
  function it calls.
- **Shrinking.** A failing call is made smaller (numbers toward 0, shorter
  text and lists, fewer elements, smaller fields) while it fails with the
  same error code, so the report shows `average([])`, not a list of seven
  random floats.
- **Repeatable.** Values come from `--seed` and the function's name with a
  small fixed generator, so the same run gives the same values on any
  machine, and adding a function does not change the values of the others.
- **Limits.** 2 seconds per call (a loop that never ends is a failure), at
  most 20 attempts per case, at most 400 calls for shrinking.

## Later

- Fuzzing functions with effects by giving them a mock model and a
  temporary folder.

## Added in 2.3

- **Constants** (`W1004`, `elomar-types/src/constants.rs`). A pass after
  checking works out conditions from literals, operators and a few pure
  methods; "not known" reports nothing. A warning, not an error, because
  2.x promises that programs keep running.
- **Changes in place.** The checker wraps a place that is about to change
  in `Checked` with its variable's shape. The engines check only what is
  new, then the rules of the values around it, so `push` in a loop does
  not check the whole list each time.
- **Trait methods.** A trait's clauses are copied to each `impl` when
  `impl` blocks become functions, and are checked in the trait's module.
