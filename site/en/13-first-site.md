---
layout: default
title: A website in ten minutes
lang: en
slug: 13-first-site
---

# 12. A website in ten minutes

This lesson builds a whole website, step by step: accounts, a private page
for each member, and posts that members write. You will run it, change its
look, add something new to it with a test, and see how to put it on the
internet. All you need is Elomar installed (see
[Getting started](01-start.html)). The site is written in Arabic; the
[web lesson](08-web.html) explains every part of it in English.

## 1. Make the site

```bash
elomar new mysite --web
cd mysite
elomar test
```

`elomar test` ends with `test result: ok. 17 passed; 0 failed`: the site
already signs up, logs in, limits wrong passwords, ends old sessions and
keeps posts, and its tests say so. Now start it:

```bash
elomar run src/main.elo
```

Open `http://127.0.0.1:8080` in your browser. Make an account (any name, a
password of 8 characters or more), then follow **اكتب منشورًا** ("write a
post"), give it a title and a few lines, and press **انشر** ("publish").
The text can use Markdown: `**bold**`, `*italic*`, `- lists` and
`[links](https://example.com)`.
The post gets its own page, `/posts/1`, and shows on the home page and on
your public page. Stop the site with `Ctrl+C` when you want; the accounts
and posts are kept in `data/site.db`, so they are there the next time.

## 2. What is in the project

| File | What it does |
|---|---|
| `src/main.elo` | Opens the database and starts the server |
| `src/site.elo` | The site: one function, `عالج` ("handle"), answers every request |
| `templates/*.html` | The HTML of the pages, with `{% raw %}{{name}}{% endraw %}` where values go |
| `public/style.css` | The stylesheet, sent as it is |
| `tests/site_test.elo` | The tests: each one calls the site with a request built in the test |
| `elomar.toml` | What the site may do: listen on `127.0.0.1:8080`, read `public` and `templates`, write in `data` |
| `data/` | The database, kept out of version control |

Nothing else is allowed: the site cannot open other files, call other
servers or run programs, because `elomar.toml` does not list them.

## 3. Make it yours

Every page is filled from `templates/page.html`. Give the site a name at
the top of every page by adding one line after `<body>`:

```html
<body>
<header><a href="/">My blog</a></header>
```

And change its color in `public/style.css`:

```css
  --accent: #7c3aed;
```

Reload the page in the browser: templates and stylesheets are read on each
request, so there is no need to restart. Changes to `.elo` files need a
restart (`Ctrl+C`, then `elomar run src/main.elo` again).

## 4. Add something: the date of each post

The posts table already keeps when each post was written, in the column
`at`. Let us show it on the post's page. Start with a test, so you know
when it works. At the top of `tests/site_test.elo`, next to the other `use`
lines, add `استخدم قياسي.وقت` (`use std.time`), and at the end add:

```elomar
دالة اختبار_تاريخ_المنشور() {
    ليكن قاعدة = افتح()
    ليكن جلسة = جلسة_من(site.عالج(قاعدة, طلب("POST", "/register", "", "name=maha&password=12345678")))
    site.عالج(قاعدة, طلب("POST", "/new", جلسة, "title=hi&body=there"))
    تأكد(site.عالج(قاعدة, طلب("GET", "/posts/1", "", "")).body.contains(وقت.اليوم()))
}
```

It registers a member, writes a post, and checks that the post's page
contains today's date (`time.today()`, like `2026-12-06`). Run
`elomar test`: this test fails, as it should, because the page does not
show the date yet:

```text
---- اختبار_تاريخ_المنشور ----
error[R0004]: assertion failed
...
test result: FAILED. 17 passed; 1 failed
```

Now make it pass. Three small changes in `src/site.elo` and one in
`templates/post.html`:

1. The type of a whole post gets the column `at`:

   ```elomar
   نوع مقال = { title: نص, author: نص, body: نص, at: صحيح }
   ```

2. The query in `صفحة_منشور` reads it:

   ```elomar
   "SELECT title, author, body, at FROM posts WHERE id = :id"
   ```

3. The values given to the template get the date, written with
   `time.format_as` (`وقت.نسق_بصيغة`), after the text (which
   `خادم.ماركداون` turns from Markdown into HTML):

   ```elomar
   "body": خادم.ماركداون(م.body), "date": وقت.نسق_بصيغة(م.at, "YYYY-MM-DD")])
   ```

4. And `templates/post.html` shows it after the writer's name:

   ```html
   {% raw %}{{author}}</a> في {{date}}</p>{% endraw %}
   ```

   (`في` means "on".)

Run `elomar test` again: `18 passed; 0 failed`. Restart the site and open
a post: the date is under the title. This is the way to change the site
every time: a test that fails, the change, and every test passing.

## 5. Put it on the internet

On a server you rent, the site keeps listening on `127.0.0.1:8080`, and an
**HTTPS proxy** such as Caddy answers the visitors and passes their
requests to it. With Caddy the whole configuration is:

```text
example.com {
    reverse_proxy 127.0.0.1:8080
}
```

The site then marks every cookie `Secure`, so the session never travels
over plain HTTP. [Publishing your site](08-web.html#deploy) has the steps:
installing Elomar on the server, a systemd service that keeps the site
running, the nginx line if you use nginx, and backing up `data/`.

## Where to go next

- The [web lesson](08-web.html) explains each part you used: forms and
  cookies, templates, paths like `/posts/:id`, limits on logins, sessions
  and posts.
- Ideas to try, each with a test first: let a writer edit a post, show only
  10 posts per page with links to the next ones, or add comments.
- Questions and ideas are welcome in the
  [issues](https://github.com/abobasel86/elomar-lang/issues).
