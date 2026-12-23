# Changelog

The extension's version follows Elomar-Lang's; a patch version (such as
0.3.1) changes only the extension. See the language's
[changelog](https://github.com/abobasel86/elomar-lang/blob/main/CHANGELOG.md)
for what each version adds.

## 2.3.0

Works with Elomar-Lang 2.3.0. Constants that are certain to break a rule or
a contract are underlined while you type (`W1004`).

## 2.2.0

Works with Elomar-Lang 2.2.0. Colours `where`, and adds the `twhere`
snippet for a type with a rule.

## 2.1.0

Works with Elomar-Lang 2.1.0. Colours `requires` and `ensures`, and adds
the `cfn` snippet for a function with contracts.

## 2.0.0

Works with Elomar-Lang 2.0.0. The `elomar.language` setting and the Arabic
keywords, built-in names and snippets are removed.

## 1.36.0

Works with Elomar-Lang 1.36.0.

## 1.35.0

Works with Elomar-Lang 1.35.0.

## 1.34.0

Works with Elomar-Lang 1.34.0.

## 1.33.0

Works with Elomar-Lang 1.33.0.

## 1.32.0

Works with Elomar-Lang 1.32.0.

## 1.31.0

Works with Elomar-Lang 1.31.0.

## 1.30.0

Works with Elomar-Lang 1.30.0.

## 1.29.0

Works with Elomar-Lang 1.29.0.

## 1.28.0

Works with Elomar-Lang 1.28.0.

## 1.27.0

Works with Elomar-Lang 1.27.0.

## 1.26.0

Works with Elomar-Lang 1.26.0.

## 1.25.0

Works with Elomar-Lang 1.25.0: completion for `server.match_path`
(`خادم.طابق_مسار`).

## 1.24.0

Works with Elomar-Lang 1.24.0: completion for `server.render`
(`خادم.قالب`).

## 1.23.0

Works with Elomar-Lang 1.23.0: completion for `server.escape`
(`خادم.آمن`).

## 1.22.0

Works with Elomar-Lang 1.22.0: completion for `server.static`
(`خادم.ملف_ثابت`).

## 1.21.0

Works with Elomar-Lang 1.21.0 (`elomar new --web`); no changes in the
extension.

## 1.20.0

Works with Elomar-Lang 1.20.0: completion for `server.form`, `server.cookies`
and `server.with_cookie` (`خادم.نموذج`, `خادم.ملفات_ارتباط`,
`خادم.مع_ملف_ارتباط`).

## 1.19.0

Works with Elomar-Lang 1.19.0: completion for `crypto.hash_password` and
`crypto.verify_password` (`تشفير.جزئ_كلمة_مرور`, `تشفير.طابق_كلمة_مرور`).

## 1.18.0

Works with Elomar-Lang 1.18.0: highlighting for the remaining built-in types
(`طلب_ويب`, `رد_ويب`, `خطأ_ملفات`, ...), and completion for `قياسي` and the
Arabic fields of module records (`الرد.الحالة`).

## 1.17.0

Works with Elomar-Lang 1.17.0: highlighting and completion for the Arabic names
of standard modules and effects (`استخدم std.ملفات`, `ملفات.اقرأ_نص`,
`!{ملفات}`), and highlighting for the `mcp` and `process` effects.

## 1.16.0

Works with Elomar-Lang 1.16.0 (`elomar fmt --keywords` also converts built-in
names and methods).

## 1.15.0

Works with Elomar-Lang 1.15.0: completion for the Arabic names of methods
(`.طول`, `.أضف`, `.حول`, …).

## 1.14.0

Works with Elomar-Lang 1.14.0: highlighting and completion for the Arabic names
of built-in functions and types (`اطبع`, `نص`, `قائمة`, `قيمة`, …).

## 1.13.1

Works with Elomar-Lang 1.13.1 (`elomar fmt --keywords` also inside strings).

## 1.13.0

Works with Elomar-Lang 1.13.0: highlighting and snippets for Arabic keywords
(`دالة`, `ليكن`, `إذا`, `لكل`, …), with or without hamza, harakat or tatweel.
The language server completes keywords in both spellings.

## 1.12.1

Works with Elomar-Lang 1.12.1 (ARM builds for Linux and Windows).

## 1.12.0

Works with Elomar-Lang 1.12.0 (`elomar upgrade`, a wider `elomar doctor`).

## 1.11.0

Works with Elomar-Lang 1.11.0 (`elomar new --ai`, `elomar doctor`).

## 1.10.0

Works with Elomar-Lang 1.10.0 (local models without a key, `[ai.cache]`).

## 1.9.0

Works with Elomar-Lang 1.9.0 (built-in functions as values, `ai.search`).

## 1.8.0

Works with Elomar-Lang 1.8.0 (functions with trait bounds as values, batched `ai.embed`).

## 1.7.0

Works with Elomar-Lang 1.7.0 (`ai.stream`, `ai.embed`, `impl<T: A>`, map and set methods).

## 1.6.0

Works with Elomar-Lang 1.6.0 (five more `par_` list methods, faster record fields).

## 1.5.0

Works with Elomar-Lang 1.5.0 (more `par_` list methods, faster string building and indexing).

## 1.4.0

Works with Elomar-Lang 1.4.0 (`par_filter` and `par_fold` on several processor cores).

## 1.3.0

Works with Elomar-Lang 1.3.0 (`list.par_map` on several processor cores).

## 1.2.0

Works with Elomar-Lang 1.2.0 (`await all` on several processor cores).

## 1.1.1

Works with Elomar-Lang 1.1.1 (two fixes in the formatter and the checker).

## 1.1.0

Works with Elomar-Lang 1.1, whose programs run about twice as fast. No new
features in the extension.

## 1.0.0

Works with Elomar-Lang 1.0, the first stable version. No new features since
0.9.0.

## 0.9.0

**Find All References** (Shift+F12), **Rename** (F2) across the project's
files, and **parameter hints** while typing a call. Needs `elomar` 0.9.0.

## 0.7.0

Works with the 0.7.0 language: `timeout`, `std.csv`, the new file and date
functions, and `elomar build`. `all` and `timeout` are colored as built-in
functions.

## 0.5.1

A **Sponsor** button on the extension's page, linking to
[GitHub Sponsors](https://github.com/sponsors/abobasel86). Nothing else
changes.

## 0.5.0

Debugging: press **F5** to stop at breakpoints, step through the program
and look at its variables (it runs `elomar dap`). **Ctrl+F5** still runs
the file in a terminal. Needs `elomar` 0.5.0.

## 0.4.0

Works with the 0.4.0 language: `elomar repl` and the list methods `zip`,
`windows`, `sum_by`, `min_by` and `max_by`.

## 0.3.2

The setup steps say where to install the extension: Open VSX, or the
`.vsix` file of a release for Visual Studio Code.

## 0.3.1

A new icon: `{EL}` with the name Elomar Lang.

## 0.3.0

Works with the 0.3.0 language: tuples, pattern alternatives and ranges,
default trait methods, generic impls and `await all`.

## 0.2.0

Highlighting for string interpolation (`"Hello {name}"`), raw strings
(`r"..."`) and the new built-in types; a store icon and metadata.

## 0.1.0

First release: highlighting, diagnostics in English or Arabic, hover, go to
definition, outline, completion, formatting, snippets and a Run button.
