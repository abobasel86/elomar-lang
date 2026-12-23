---
layout: default
title: Decisions, loops and functions
lang: en
slug: 03-control
---

# 3. Decisions, loops and functions

## if and else

```elomar
fn main() {
    let temperature = 31
    if temperature > 30 {
        print("hot")
    } else if temperature > 15 {
        print("nice")
    } else {
        print("cold")
    }
}
```

Conditions must be `Bool`. Combine them with `&&` (and), `||` (or) and `!`
(not).

Where a value is expected, `if ... else ...` gives one (since 1.35): each
branch is one value in braces, and `else` is required.

```elomar
fn main() {
    let age = 20
    let group = if age >= 18 { "adult" } else { "minor" }
    print(group)
    print(if age % 2 == 0 { "even" } else { "odd" })
}
```

## match: choosing between many cases

```elomar
fn main() {
    let day = "Fri"
    let kind = match day {
        "Fri" => "weekend"
        "Sat" => "weekend"
        _ => "workday"
    }
    print(kind)
}
```

`_` matches anything else. A `match` must cover every case; the checker
tells you when one is missing. A `match` on a `Bool` chooses between two
values too, as `if ... else ...` does:

```elomar
fn main() {
    let age = 20
    print(match age >= 18 {
        true => "adult"
        false => "minor"
    })
}
```

Several cases can share an arm with `|`, and whole numbers can match a
range:

```elomar
fn main() {
    let day = "Sat"
    print(match day {
        "Fri" | "Sat" => "weekend"
        _ => "workday"
    })
    let score = 84
    print(match score {
        90..=100 => "excellent"
        70..90 => "good"
        _ => "keep going"
    })
}
```

`70..90` includes 70 but not 90; `90..=100` includes both ends.

## Loops

```elomar
fn main() {
    for i in 1..4 {          // 1, 2, 3
        print(i)
    }
    for i in 1..=3 {         // 1, 2, 3 (includes the end)
        print(i * i)
    }
    for fruit in ["apple", "fig"] {
        print("I like {fruit}")
    }
    var n = 3
    while n > 0 {
        print(n)
        n -= 1
    }
}
```

`break` leaves a loop and `continue` skips to the next round.

## Functions

```elomar
fn area(width: Float, height: Float) -> Float {
    return width * height
}

fn greet(name: String) {
    print("Hello, {name}")
}

fn main() {
    print(area(2.0, 3.5))
    greet("Omar")
}
```

Parameters always have types. `-> Float` is the type of the result; a
function without `->` returns nothing.

### Calling with names

Arguments can be named, which helps when there are several:

```elomar
fn order(item: String, count: Int) -> String {
    return "{count} x {item}"
}

fn main() {
    print(order(count: 2, item: "coffee"))
}
```

A parameter can have a default value (since 1.36), used when a call leaves
it out. Parameters with defaults come last, and a default is a constant,
such as a number, text, `None` or `[]`:

```elomar
fn order(item: String, count: Int = 1, size: String = "medium") -> String {
    return "{count} x {item} ({size})"
}

fn main() {
    print(order("tea"))                  // 1 x tea (medium)
    print(order("coffee", 2))            // 2 x coffee (medium)
    print(order("juice", size: "large")) // 1 x juice (large)
}
```

### Contracts: requires and ensures {#contracts}

Since 2.1, a function can say which values it accepts and what it promises
to return. The clauses go between the signature and the body:

```elomar
fn divide(a: Int, b: Int) -> Int
    requires b != 0, "cannot divide by zero"
    ensures result * b + a % b == a
{
    return a div b
}

fn main() {
    print(divide(7, 2))  // 3
    print(divide(1, 0))  // stops with error R0014
}
```

- `requires` is checked when the call starts. If it is false, the caller
  made the mistake, and the error points at the call:

  ```text
  error[R0014]: `divide` was called with values its contract does not allow
  ```

  with a note: `requires b != 0` is false (b = 0): cannot divide by zero.
- `ensures` is checked each time the function returns, with the returned
  value named `result`. If it is false, the function made the mistake, and
  the error points at the clause.
- The message after the comma is optional, and can use the parameters:
  `requires n >= 0, "n is {n}"`.
- A condition only looks at values: it cannot print, read files or call a
  model (`E3005`). It can call your own functions that do none of that.
- A mistake that constants already show, such as `divide(1, 0)`, is the
  warning `W1004` in `elomar check` and in the editor, before you run.
- A trait can put contracts on its methods, for every type that implements
  it: see [lesson 5](05-types.html#trait-contracts).
- `requires` and `ensures` are special only in this place; elsewhere they
  are ordinary names.

Contracts are part of the function's signature: the editor shows them when
you hover over a call. When a model calls a function as a tool
([lesson 9](09-ai.html)) with values its `requires` does not allow, the
function does not run, and the model is told the rule so it can try again.

Contracts are on by default. `elomar run --contracts=requires` checks only
`requires`, and `elomar run --contracts=off` checks none; `elomar test`
always checks them all.

A parameter or result whose type has rules (`where`, see
[lesson 5](05-types.html#where)) is checked the same way, so
`fn average(xs: List<Percent>) -> Percent` needs no `requires` of its own.

#### Testing contracts with made-up values {#fuzz}

Since 2.2, `elomar test --fuzz` uses the contracts as tests. It calls each
function that has a contract many times, with made-up arguments: small
values and edge cases such as `0`, `-1`, `""` and `[]` first, then larger
ones. Arguments that break the function's `requires` are thrown away; any
other failure is a bug:

```text
fuzz divide ... ok (100 cases, 2 rejected by `requires`)
fuzz average ... FAILED

---- fuzz average ----
failing call: average([])
error[R0001]: division by zero
```

The failing call is made as small as possible before it is shown, so the
bug is easy to see. Values for a type with rules are made until they
satisfy them.

- It runs your tests first, then the functions of the project's entry file
  and the modules your tests use (or of the one file you name).
- Functions that are `async`, generic, or have effects (printing, files,
  network, models) are skipped, and the output says why.
- `--cases 500` runs more calls per function (100 by default); a call that
  runs longer than 2 seconds is a failure.
- The values come from a seed, so a run can be repeated exactly:
  `--seed 7` (1 by default).

### Names in any language

Your own names can use letters from any language:

```elomar
fn fläche(länge: Float, breite: Float) -> Float {
    return länge * breite
}

fn main() {
    print(fläche(3.0, 4.0))
}
```
