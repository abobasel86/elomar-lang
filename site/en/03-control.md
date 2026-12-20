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
