---
layout: default
title: What's new
lang: en
other: ar/news.html
---

# What's new

## 2.3: Rules and contracts reach further

- `elomar check` and the editor warn about a constant that is certain to
  break a rule, before you run: `let p: Percent = 150.0` and
  `divide(1, 0)` are `W1004`.
- Changes in place are checked: `s.grade = 200.0` and `xs.push(-1.0)` stop
  at that line when the variable's type has rules. See
  [Types with rules](05-types.html#where).
- A trait can put `requires` and `ensures` on its methods, and every type
  that implements it must keep them. See
  [Contracts on a trait's methods](05-types.html#trait-contracts).

## 2.2: Types with rules, and testing contracts with made-up values

- A type can say which of its values are allowed:
  `type Percent = Float where self >= 0.0 && self <= 100.0`. The rule is
  checked wherever a value goes into a variable, parameter or result of
  that type, even inside lists and records, and a model's answer that
  breaks it is not accepted. See [Types with rules](05-types.html#where).
- `elomar test --fuzz` calls every function that has a contract with
  many made-up arguments and shows the smallest one that breaks it, such
  as `average([])`. See [Testing contracts](03-control.html#fuzz).

## 2.1: Contracts: requires and ensures

- A function can state which values it accepts and what it promises to
  return: `requires b != 0, "cannot divide by zero"` and
  `ensures result >= 0` go between the signature and the body, and are
  checked while the program runs. A broken `requires` points at the call,
  a broken `ensures` at the function, and a model that calls a tool with
  values its `requires` does not allow is told the rule instead of
  stopping the program. See [Contracts](03-control.html#contracts).

## 2.0: English only

- Elomar-Lang 2.0 is written in English only: the Arabic keywords, the
  Arabic names of built-in functions and methods, `--lang ar` and
  `elomar fmt --keywords` are removed. Names and strings may still use
  letters from any language, and everything else written for 1.x works
  unchanged.
- Moving a program that uses Arabic keywords: run
  `elomar fmt --keywords en` with `elomar` 1.36 on it before upgrading.
  See the [stability promise](https://github.com/abobasel86/elomar-lang/blob/main/docs/stability.md).

## 1.36: Copying a record with other values

- `{ ...lina, grade: 96 }` is a copy of the record `lina` with another
  `grade`, and `lina` stays as it was. A field the record does not have is
  an error before the program runs. See [Records](05-types.html).

## 1.36: Default values for parameters

- `fn order(item: String, count: Int = 1)`: a call may leave `count` out,
  so `order("tea")` is `order("tea", 1)`. See
  [Calling with names](03-control.html).

## 1.35: `if ... else ...` gives a value

- Where a value is expected, `if` now gives one:
  `let kind = if n % 2 == 0 { "even" } else { "odd" }`, and in Arabic
  `ليكن نوعه = إذا ع % 2 == 0 { "زوجي" } وإلا { "فردي" }`. `else` is
  required, and `else if` chains. See [if and else](03-control.html).

## 1.34: Posting limits

- In `--web` sites, each member may write 5 posts and 20 comments an hour,
  so one account cannot flood the site. See
  [Posting limits](08-web.html#limits).

## 1.33: Comments

- In `--web` sites, members comment under posts; the comment's writer or
  the post's writer may delete it. See [Comments](08-web.html#comments).

## 1.32: A feed of posts

- `--web` sites have an Atom feed at `/feed.xml`, so readers follow new
  posts in a feed reader. See [A feed of posts](08-web.html#feed).

## 1.31: Pages of posts

- In `--web` sites, the home page and each member's page show 10 posts at a
  time, with links to newer and older ones, so no post is out of reach. See
  [Posts by members](08-web.html#posts).

## 1.30: Editing posts

- In `--web` sites, members edit their own posts at `/posts/1/edit`, and
  the post shows when it was edited. Only the writer may edit. See
  [Posts by members](08-web.html#posts).

## Web exercises in the browser

- The [web lesson](08-web.html) ends with three exercises you solve on the
  page: reading a number from a path, escaping a list of names, and a post
  as HTML. The [playground](playground.html) has a new example, **Safe web
  pages**.

## 1.29: Markdown in posts

- **`server.markdown(text)`** turns Markdown into HTML that is safe to put
  in a page, even when visitors wrote it. In Arabic: `خادم.ماركداون`. The
  posts of `--web` sites use it. See [Markdown](08-web.html#markdown).

## A new lesson: a website in ten minutes

- [A website in ten minutes](13-first-site.html) builds a site with accounts
  and posts step by step: make it, change its look, add the date of each
  post with a test first, and put it on the internet.

## 1.28: Posts by members, and cookies that last

- The `elomar new --web` site and `examples/login` are now a small blog:
  members write posts, each with its own page, and only the writer can
  delete one. See [Posts by members](08-web.html#posts).
- **`server.with_cookie(reply, name, value, 720h)`**: an optional fourth
  argument says how long the browser keeps the cookie.

## 1.27: Sessions that end, and changing a password

- In the `elomar new --web` site and `examples/login`, a session ends 30
  days after login, and a member can change their password at `/password`,
  which logs out their other sessions. See
  [Sessions that end](08-web.html#sessions).

## 1.26: Limited login attempts

- The `elomar new --web` site and `examples/login` refuse a name for 15
  minutes after 5 failed logins, so a password cannot be guessed endlessly.
  See [Limiting login attempts](08-web.html#attempts).

## 1.25: Paths with variables

- **`server.match_path("/posts/:id", req.path)`** gives `Some(["id": "42"])`
  for `/posts/42`, or `None`. In Arabic: `خادم.طابق_مسار`. See
  [Paths with variables](08-web.html#paths).
- The `elomar new --web` site and `examples/login` have a public page for
  each member, `/u/name`.

## 1.24: Page templates
{% raw %}

- **`server.render("templates/page.html", values)`** fills an HTML file:
  `{{name}}` with the value escaped, `{{{name}}}` with HTML as it is. In
  Arabic: `خادم.قالب`. See [Page templates](08-web.html#templates).
- The `elomar new --web` site and `examples/login` keep their pages in
  `templates/`.

{% endraw %}
## 1.23: Safe HTML and publishing

- **`server.escape(text)`** makes a text safe to put inside HTML, so a name
  a visitor typed cannot inject a script. In Arabic: `خادم.آمن`. See
  [Safe HTML](08-web.html#escape).
- Behind an HTTPS proxy (Caddy, nginx), every cookie gets `Secure`.
- A new section, [Publishing your site](08-web.html#deploy): keep the site
  running with systemd and put Caddy or nginx in front.

## 1.22: Stylesheets and images

- **`server.static(req, "public")`** answers a request with a file from a
  folder: stylesheets, scripts and images, with their type. In Arabic:
  `خادم.ملف_ثابت`. Paths cannot leave the folder or name hidden files. See
  the [web lesson](08-web.html#static).
- The `elomar new --web` site and `examples/login` now have a stylesheet.

## 1.21: A website in one command

- **`elomar new mysite --web`** creates a website with accounts, written
  in Arabic: sign up, log in, a private page and log out, with its tests,
  its accounts kept in `data/site.db`, and permission for only its address
  and that folder. See the [web lesson](08-web.html#login).

## 1.20: Logging in

- **`server.form(req)`** reads an HTML form, **`server.cookies(req)`** the
  cookies a browser sent, and **`server.with_cookie(reply, name, value)`**
  sets one, safe by default (HttpOnly, SameSite=Lax). In Arabic:
  `خادم.نموذج`, `خادم.ملفات_ارتباط`, `خادم.مع_ملف_ارتباط`.
- A whole site with accounts, written all in Arabic:
  [`examples/login`](https://github.com/abobasel86/elomar-lang/tree/main/examples/login).
  See the [web lesson](08-web.html#login).
- `elomar test` also finds tests named `اختبار_...`.

## 1.19: Storing passwords

- **`crypto.hash_password(password)`** gives a text to store instead of the
  password, and **`crypto.verify_password(password, stored)`** checks a
  login against it. In Arabic: `تشفير.جزئ_كلمة_مرور` and
  `تشفير.طابق_كلمة_مرور`.
- Argon2id, with a new random salt each time; other languages read the
  result. See the [toolbox lesson](10-toolbox.html#passwords).

## 1.18: The last English names

- **`استخدم قياسي.ملفات`**: `std` is `قياسي`.
- Errors: `خطأ_ملفات.غير_موجود(رسالة)` is `FsError.NotFound(message)`.
- The fields of what modules give: `الرد.الحالة` is `response.status`,
  `التاريخ.السنة` is `date.year`; a web handler can return
  `{ الحالة: 200, الترويسات: [:], المحتوى: "..." }`. Your own records are
  not touched.
- All of them are in the [reference](12-reference.html#arabic-errors).

## 1.17: Arabic names for standard modules

- **`استخدم std.ملفات` is `use std.fs`**, and `ملفات.اقرأ_نص` is
  `fs.read_text`: all 18 modules, their functions and the effects
  (`!{ملفات}`) have Arabic names. Nothing in a program has to be English now.
- The switch on the lessons converts them too.
- All of them are in the [reference](12-reference.html#arabic-modules).

## 1.16: The Arabic switch converts everything

- **«دالة ليكن إذا»** on the lessons and **fn ⇄ دالة** in the playground now
  write the whole program in Arabic: `print` becomes `اطبع`, `List<Int>`
  becomes `قائمة<صحيح>`, `.length` becomes `.طول`. And back.
- `elomar fmt --keywords ar` (or `en`) does the same to your files.
- A name stays as written where your program has its own thing with that
  name, so the program always means the same.

## 1.15: Arabic names for methods

- **`.طول` is `.length`, `.حول` is `.map`**: every method of the built-in
  types has an Arabic name, so a program can now be written wholly in
  Arabic, as the [gallery](playground.html#example=keywords) one is.
- `.أضف` is `push` on a list and `add` on a set: the type of the value
  decides. A record field with the same name still wins.
- All of them are in the [reference](12-reference.html#arabic-methods).

## 1.14: Arabic names for built-ins

- **`اطبع` is `print`, `نص` is `String`**: the built-in functions, `قيمة` /
  `لاشيء` / `نجاح` / `فشل` (`Some` / `None` / `Ok` / `Err`) and the core
  types (`صحيح`, `نص`, `قائمة<…>`, `نتيجة<…>`, …) have Arabic names. With the
  Arabic keywords, a whole program can now be in Arabic; the
  [gallery](playground.html#example=keywords) has one.
- They are not reserved: a variable named `نص` in your program still works,
  and hides the type only where it is visible.
- All of them are in the [reference](12-reference.html#arabic-names).
- A string inside a list or `Err(...)` now prints its harakat as written.

## 1.13.1: Arabic keywords on every lesson page

- Above every lesson, **«fn let if» / «دالة ليكن إذا»** switches all the
  examples between English and Arabic keywords; the choice is remembered
  on your device. Code with Arabic keywords reads right to left.
- The [playground](playground.html) has a **fn ⇄ دالة** button that
  rewrites your program with Arabic keywords, or back.
- `elomar fmt --keywords` now also changes keywords inside a string's
  `{...}`.

## 1.13: Arabic keywords

- **Write the whole program in Arabic**: `دالة` is `fn`, `ليكن` is `let`,
  `إذا` is `if`, `لكل … في` is `for … in`, and so on for every keyword. A
  program may start in `رئيسية` instead of `main`. Mix the two languages
  freely. All of them are in the [table of keywords](12-reference.html#keywords),
  and the [gallery](playground.html#example=keywords) has a program to run.
- `elomar fmt --keywords ar` rewrites a file with Arabic keywords, and
  `--keywords en` with English ones.
- Hamza, harakat and tatweel do not matter: `ارجع` and `أرجع`, `نفّذ` and
  `نفذ` are the same keyword.
- Since Arabic keywords are reserved, a variable named `نوع` or `في` needs
  another name; the error message tells you which.

## Scoop and Homebrew, a gallery, and a demo

- **Install with Scoop or Homebrew**:
  `scoop bucket add elomar https://github.com/abobasel86/elomar-lang` then `scoop install elomar` on Windows;
  `brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang` then `brew install elomar` on macOS
  and Linux. Each release updates them, so `scoop update` and
  `brew upgrade` find the new version. See [Getting started](01-start.html).
- **A gallery of programs** under the [playground](playground.html#ex-hello):
  Arabic text, JSON read into your own types, dates, every processor core,
  and typed AI answers. A card opens its program and runs it; its link
  (`playground.html#example=json`, for instance) opens it for anyone.
- **A short demo** on the [home page](index.html): a new AI project, its
  types, its output, and an error message in Arabic.

## 1.12.1: ARM, and two fixes

- **Linux and Windows on ARM**: ready-made builds for Raspberry Pi, ARM
  servers and Windows on ARM laptops. The one-line installers pick them.
- A module may again be named like a standard module (`src/csv.elo` with
  `use app.csv`, or a package's `csvkit.csv`); only a file that imports both
  `std.csv` and `app.csv` is an error.
- The installers and `elomar upgrade` no longer fail with HTTP 403 on
  shared networks.

## 1.12: install in one line, upgrade in one word

- **Install with one line.** On Windows (PowerShell):
  `irm https://raw.githubusercontent.com/abobasel86/elomar-lang/main/install.ps1 | iex`. On Linux or macOS:
  `curl -fsSL https://raw.githubusercontent.com/abobasel86/elomar-lang/main/install.sh | sh`. The installer checks the download against the release's
  checksums and adds `elomar` to your `PATH`.
- **`elomar upgrade`** moves you to the newest version
  (`elomar upgrade --check` only tells you whether there is one).
- **`elomar doctor` checks the whole project**: besides the AI setup,
  packages, Python, the programs MCP servers need, and the folders a
  program may use.
- **Contributing**: a [guide](https://github.com/abobasel86/elomar-lang/blob/main/CONTRIBUTING.md),
  a [security policy](https://github.com/abobasel86/elomar-lang/blob/main/SECURITY.md)
  and issue forms, in English and Arabic.

## 1.11: from nothing to a working AI project

- **`elomar new helpdesk --ai ollama`** (or `mock`, `openai`,
  `anthropic`) creates a project that calls a model: `elomar.toml` set for
  that provider, a module that classifies requests with `ai.infer`, a
  search with `ai.search`, and tests that pass offline.
- **`elomar doctor`** says what is missing before you run: a key that is
  not set or that the provider rejects, a host that is not allowed, a
  server that is not running, or a model id the provider does not have
  (with similar ids, or the `ollama pull` to run). It asks only for the
  list of models, which costs nothing, and never prints a key.
- [The AI lesson](09-ai.html) has three exercises you solve in the
  browser.

## 1.10: a free model on your computer

- **Models on your computer, no key**: point an `openai` model at
  [Ollama](https://ollama.com) (`base_url = "http://localhost:11434/v1"`)
  and `ai.infer`, `ai.stream`, `ai.embed` and `ai.search` run on your own
  machine, with no key and no cost per call. The same program runs on
  OpenAI or Claude by changing `elomar.toml` alone.
- **Embedding cache**: `[ai.cache] embeddings = "embeddings.cache.json"`
  keeps vectors between runs, so searching the same notes again sends
  nothing. On a test machine the second run took 70 ms instead of 3.4 s.

[The AI lesson](09-ai.html) shows both, and
[`examples/ai-local`](https://github.com/abobasel86/elomar-lang/tree/main/examples/ai-local)
is ready to run.

## 1.9: every function is a value, and search by meaning

- **Built-in functions are values**: `xs.map(to_string)`,
  `xs.fold(0, max)`, `["1", "x"].map(parse_int)` and `let say = print`.
  With 1.8's functions with bounds, every function in the language can now
  be passed as a value, and the specification's "not implemented yet"
  list is empty.
- **`ai.search(model, query, texts)`** returns the texts closest in
  meaning to a question, with their scores, in one call. The texts are
  embedded together, so an OpenAI model needs one request for up to 256.
- The fuzzer now also builds programs around traits and function values
  and checks that both engines agree on them.

[Lesson 4](04-collections.html) passes built-in functions, and
[the AI lesson](09-ai.html) shows `ai.search`.

## 1.8: bounded functions as values, and embedding in batches

- **Functions with trait bounds are values**: `[1, 2].map(show)`,
  `let f = show` and `apply(show, 3)` work when `show` is
  `fn show<T: Describe>`.
- **`await all` embeds together**: the `ai.embed` calls in one `all` go to
  each model at once, and an OpenAI model embeds up to 256 texts in one
  request.
- **HTTPS behind antivirus programs and proxies**: `std.http` and the AI
  providers trust your system's certificates too, so calls work where a
  program such as Kaspersky inspects secure connections.
- **Clearer model errors**: if the vendor rejects a model id, the error
  says to check `model` in `elomar.toml`.
- Streaming and embeddings were checked against the real OpenAI and Claude
  services.

[The AI lesson](09-ai.html) shows batching and how each user sets their
own key.

## 1.7: streaming, meaning, and generic traits

- **`ai.stream`** shows an answer while the model writes it: your function
  gets each piece as it arrives, and the result is the whole text. OpenAI
  and Claude stream for real; the mock model streams word by word.
- **`ai.embed`** turns a text into numbers that stand for its meaning, and
  **`ai.similarity`** compares two, so a program can search notes by
  meaning. The mock model does it offline, from the words.
- **`impl<T: Describe>`**: a generic type can implement a trait when its
  contents do, as `Box<T>` describing itself with its item's description,
  nested as deep as you like.
- **Maps and sets** have `filter`, `any`, `all` and `count`, maps
  `map_values` and sets `map`.
- The specification is now also [in English](https://github.com/abobasel86/elomar-lang/blob/main/docs/grammar.en.md),
  and lesson 11 has exercises.

[The AI lesson](09-ai.html) shows streaming and embeddings.

## Every core, the same answers

*Elomar-Lang 1.1 to 1.6: how the language became many times faster without
changing what a single program prints.*

A year's worth of speed came in a few weeks of versions. The rule behind
all of it is simple: **a faster program must print exactly what the slower
one printed, and fail with exactly the same error at the same place.**
Nothing you write has to change to get the speed.

### 1.1: a bytecode engine

Each function is now compiled into instructions over numbered registers
the first time it is called. A variable is read by its number instead of
being searched for by name, and a loop is a jump. Programs run about twice
as fast as in 1.0, loops about five times.

### 1.2: `await all` on every core

`await all([...])` runs neighbouring `async` calls at the same time, each
on its own core, when they are **isolated**: they print nothing, read no
input, and touch no file, database, process or AI model. Eight heavy
computations take 139 ms instead of 1787 ms in 1.0.

### 1.3 to 1.6: the `par_` methods

A list method whose name starts with `par_` gives what the same method
without it gives, with the work split over the cores:

| Over 300,000 numbers | One core | Every core |
|---|---|---|
| `par_map` (Collatz steps) | 1199 ms | 193 ms |
| `par_filter` (primes) | 434 ms | 70 ms |
| `par_fold` (longest path) | 4669 ms | 533 ms |
| `par_count` (primes) | 298 ms | 55 ms |
| `par_sort_by` (Collatz keys) | 1040 ms | 152 ms |
| `par_sum_by` (Collatz steps) | 1248 ms | 140 ms |
| `par_max_by` (Collatz steps) | 1252 ms | 149 ms |

There are thirteen of them now: `par_map`, `par_filter`, `par_fold`,
`par_any`, `par_all`, `par_find`, `par_count`, `par_sort_by`,
`par_min_by`, `par_max_by`, `par_sum_by`, `par_flat_map` and
`par_group_by`. [Speed and parallelism](11-speed.html) shows them all.

### How the answers stay the same

- Only isolated functions run on the cores; anything else runs one item
  after another, so what it prints keeps its order.
- When several items fail, the error is the first one's, and the parts
  after it are stopped. `par_find` stops at the first part that finds its
  item, so an error or an endless loop after it never shows, just as
  `find` would never reach it.
- `par_fold` splits a list into parts that depend on its length alone, so
  it gives the same result on every computer.
- A fuzzer writes thousands of programs aimed at the `par_` methods, with
  conditions that fail at one item or never end after another, and runs
  each on every core and on one: in more than 9,000 such programs, the two
  never differed.

### Text and records, too

- 1.5: `s += t` appends in place, so building a large text in a loop takes
  9 ms instead of 571 ms; going through a long text by index with `slice`
  takes 5 ms instead of 37 seconds, Arabic text with marks included.
- 1.6: reading a field remembers where the field was, and records are
  built with one allocation: reading the sixth field of a record a million
  times takes 20 ms instead of 29 ms.

## Versions

| Version | What it brought |
|---|---|
| **2.3** | Constant mistakes found before running; checks in place; contracts on traits |
| 2.2 | Types with rules (`where`); `elomar test --fuzz` |
| 2.1 | Contracts: `requires` and `ensures` |
| 2.0 | English only: Arabic keywords and built-in names are removed |
| 1.36 | Copying a record with other values; default values for parameters |
| 1.35 | `if ... else ...` gives a value |
| 1.34 | Posting limits in `--web` sites: 5 posts and 20 comments an hour |
| 1.33 | Comments on posts in `--web` sites |
| 1.32 | An Atom feed of posts (`/feed.xml`) in `--web` sites |
| 1.31 | Posts in pages of 10 in `--web` sites |
| 1.30 | Members edit their own posts in `--web` sites; exercises for the web lesson |
| 1.29 | `server.markdown`; Markdown in posts; the lesson "A website in ten minutes" |
| 1.28 | Posts by members in `--web` sites; `server.with_cookie` with a lifetime |
| 1.27 | `--web` sites end sessions after 30 days; changing a password |
| 1.26 | `--web` sites limit login attempts |
| 1.25 | `server.match_path`: paths with variables; a page for each member |
| 1.24 | `server.render`: HTML templates whose values are escaped |
| 1.23 | `server.escape` for safe HTML; `Secure` cookies behind HTTPS proxies; publishing a site |
| 1.22 | `server.static`: stylesheets, scripts and images from a folder; a stylesheet for `--web` sites |
| 1.21 | `elomar new --web`: a website with accounts, in Arabic, in one command |
| 1.20 | Logging in: `server.form`, `server.cookies`, `server.with_cookie`; `examples/login`, a site with accounts in Arabic |
| 1.19 | Storing passwords: `crypto.hash_password` and `crypto.verify_password` (Argon2id) |
| 1.18 | Arabic names for `std`, the remaining types, error variants and module record fields (`خطأ_ملفات.غير_موجود`, `الرد.الحالة`) |
| 1.17 | Arabic names for standard modules and effects (`استخدم std.ملفات`, `!{ملفات}`) |
| 1.16 | The Arabic switch and `fmt --keywords` convert built-in names and methods too |
| 1.15 | Arabic names for methods (`.طول`, `.أضف`, `.حول`, …) |
| 1.14 | Arabic names for built-in functions and types (`اطبع`, `نص`, `قائمة`, …) |
| 1.13 | Arabic keywords (`دالة`, `ليكن`, `إذا`, …); `elomar fmt --keywords`; Scoop and Homebrew; the playground gallery; the keyword switch on lessons (1.13.1) |
| 1.12 | One-line installers; `elomar upgrade`; `elomar doctor` for the whole project; ARM builds (1.12.1) |
| 1.11 | `elomar new --ai`; `elomar doctor`; exercises for the AI lesson |
| 1.10 | Local models (Ollama) without a key; an embedding cache |
| 1.9 | Built-in functions as values; `ai.search` |
| 1.8 | Functions with trait bounds as values; `ai.embed` in batches; HTTPS behind antivirus programs and proxies |
| 1.7 | `ai.stream`, `ai.embed`, `ai.similarity`; `impl<T: A>`; map and set methods; the specification in English |
| 1.6 | `par_flat_map`, `par_group_by`, `par_sum_by`, `par_min_by`, `par_max_by`; faster fields and records; the [reference](12-reference.html) and [speed](11-speed.html) pages |
| 1.5 | `par_any`, `par_all`, `par_find`, `par_count`, `par_sort_by`; appending in place; fast indexing into text |
| 1.4 | `par_filter` and `par_fold` |
| 1.3 | `par_map` |
| 1.2 | `await all` on every core |
| 1.1.1 | Fixes in `elomar fmt` and `group_by` |
| 1.1 | The bytecode engine |
| 1.0 | The first stable version: programs that work with 1.0 keep working with every 1.x |

Every change, in detail, is in the
[changelog](https://github.com/abobasel86/elomar-lang/blob/main/CHANGELOG.md).
