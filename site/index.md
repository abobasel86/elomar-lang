---
layout: default
title: Elomar-Lang
lang: en
---

# Elomar-Lang

A simple, typed programming language with AI built in, designed to be easy
to learn.

```elomar
use std.ai

type Ticket = { category: String, urgent: Bool }

fn main() {
    let name = "Lina"
    print("Hello, {name}!")
    print([3, 1, 2].sorted().map(|x| x * 10))
}
```

<div class="cards">
  <div class="card">
    <h3>Start learning</h3>
    <p>Short lessons from your first program to web servers and AI-powered programs.</p>
    <p><a href="en/">The tutorial →</a></p>
  </div>
  <div class="card">
    <h3>Try it now</h3>
    <p>Write and run programs in your browser, with nothing to install.</p>
    <p><a href="en/playground.html">The playground →</a></p>
  </div>
</div>

## Why Elomar-Lang

- **Easy to read.** Plain syntax and clear error messages that point at the
  problem and say how to fix it.
- **Safe by default.** Static types, no `null`, errors as values, and
  programs may only touch the files, hosts, ports and programs you allow.
- **AI as part of the language.** `ai.infer<T>` returns a checked value of
  your type; agents use your functions and MCP tools, with approvals in code.
- **Batteries included.** Files, JSON, HTTP client and server, SQLite,
  regex, time, crypto, Python, packages, a formatter, tests and a VS Code
  extension.

## See it work

<p><img class="demo" src="assets/demo.gif" width="1040" height="580" alt="A terminal: elomar new helpdesk --ai mock creates a project; its Ticket type and ai.infer call; elomar run prints [URGENT] billing; then a type error found before the program runs"></p>

Or run short programs in your browser, with nothing to install: the
[playground's gallery](en/playground.html#ex-hello).

## Install

On Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/abobasel86/elomar-lang/main/install.ps1 | iex
```

On Linux or macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/abobasel86/elomar-lang/main/install.sh | sh
```

Or with Scoop (`scoop bucket add elomar https://github.com/abobasel86/elomar-lang`, then `scoop install elomar`)
or Homebrew (`brew tap abobasel86/elomar https://github.com/abobasel86/elomar-lang`, then `brew install elomar`).
Every way is in [Getting started](en/01-start.html).

## Sponsors

Elomar-Lang is free and open source. Sponsors make its development possible.

<div class="sponsors">
{%- for s in site.data.sponsors %}
  <a class="sponsor" href="{{ s.url }}">{% if s.logo %}<img src="{{ s.logo | relative_url }}" alt="{{ s.name }}">{% else %}{{ s.name }}{% endif %}</a>
{%- endfor %}
</div>

<p><a class="sponsor-button" href="https://github.com/sponsors/abobasel86">♥ Sponsor Elomar-Lang</a></p>
