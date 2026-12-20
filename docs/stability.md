# Stability: what 2.0 promises

Elomar-Lang 2.0 makes one promise: **a program that works with 2.0 keeps
working with every later 2.x version**, with the same results. You can
upgrade `elomar` without rewriting anything.

This applies to the specification ([`grammar.md`](grammar.md), version
`2.0.0`) and to the `elomar` program from version 2.0.0 on.

## What stays the same in every 2.x

- **The language:** its syntax, keywords, types, type rules, effects and
  what every expression and statement does.
- **The standard library:** every module and function documented in
  `grammar.md` (`std.fs`, `std.json`, `std.csv`, `std.time`, `std.ai`, …),
  with the same parameters and results.
- **Error codes:** `E…`, `W…` and `R…` keep their meaning, so programs and
  tools that look for a code keep working.
- **The command line:** the commands (`run`, `check`, `build`, `test`,
  `fmt`, `new`, `repl`, `add`, …) and their options.
- **Project files:** the keys of `elomar.toml` and the format of
  `elomar.lock`.
- **Editors:** `elomar lsp` and `elomar dap` keep speaking the standard
  protocols.

## What may change in a 2.x version

- **New things are added** in ways that do not break existing programs: new
  functions, modules, methods, commands and options. A new keyword is added
  only if no program could already use it as a name.
- **New warnings** (`W…`) may appear. Warnings never stop a program.
- **Messages** may be reworded or made clearer.
  Tools should rely on codes, not on the wording.
- **Speed and memory use** may change (they are meant to improve).
- **Bug fixes:** if the interpreter does something different from
  `grammar.md`, it is fixed to match it, and the change is listed in the
  changelog.
- **Security fixes**, even if a program relied on the hole.

## Removing something

Nothing documented is removed in 2.x. Something that should go is first
marked deprecated with a warning for at least one minor version, and is
only removed in 3.0.

## From 1.x to 2.0

2.0 removed one thing: writing programs in Arabic (Arabic keywords such as
`دالة`, Arabic names for built-ins such as `اطبع`, the `اختبار_` test
prefix, `elomar --lang ar` and `elomar fmt --keywords`). Names and strings
may still use any letters. To move a program written with Arabic keywords
or built-in names, run `elomar fmt --keywords en` with `elomar` 1.36 before
upgrading; everything else written for 1.x works unchanged.

## Not covered

- The Rust crates inside the repository (`elomar-parser`, …): they are not
  a public library.
- The browser playground and the exercises on the website.
- Section 9 of `grammar.md` ("not implemented yet"): planned features may
  arrive in a form different from what is described.
