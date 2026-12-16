---
layout: default
title: Web servers and HTTP
lang: en
slug: 08-web
---

# 8. Web servers and HTTP

## A web server in a few lines

```elomar
use std.server

fn handle(req: HttpRequest) -> HttpResponse {
    return match req.path {
        "/" => server.html(200, "<h1>Welcome</h1>")
        "/hello" => server.text(200, "Hello, {req.query.get_or("name", "guest")}!")
        "/api/status" => server.json(200, { ok: true, version: "1.0" })
        _ => server.text(404, "Not found: {req.path}")
    }
}

fn main() {
    print("Open http://127.0.0.1:8080")
    match server.serve("127.0.0.1:8080", handle) {
        Ok(_) => {}
        Err(e) => print("cannot start: {e.message()}")
    }
}
```

Allow the address in `elomar.toml`:

```toml
[permissions]
listen = ["127.0.0.1:8080"]
```

Run it, then open `http://127.0.0.1:8080/hello?name=Lina` in a browser.
`127.0.0.1` accepts connections only from your own computer; use
`0.0.0.0:8080` (in the code and in `listen`) to accept them from other
machines.

## Requests and responses

| `HttpRequest` field | Example |
|---|---|
| `method` | `"GET"`, `"POST"` |
| `path` | `"/hello"` |
| `query` | `["name": "Lina"]` from `?name=Lina` |
| `headers` | names in lower case: `req.headers.get("user-agent")` |
| `body` | the text sent with `POST` or `PUT` |

A handler returns an `HttpResponse`, a record `{ status, headers, body }`.
The helpers `server.text`, `server.html`, `server.json` and
`server.redirect` build one for you, or you can write the record yourself:

```elomar
use std.server

fn handle(req: HttpRequest) -> HttpResponse {
    return ({ status: 418, headers: ["X-Reason": "teapot"], body: "I am a teapot" })
}

fn main() {
    print(handle({ method: "GET", path: "/", query: [:], headers: [:], body: "" }).status)
}
```

Because a handler is an ordinary function, you can test it without
starting a server, as the last line shows.

## A JSON API with a database

The repository has a complete example in
[`examples/web-api`](https://github.com/abobasel86/elomar-lang/tree/main/examples/web-api):
it stores notes in SQLite and answers `GET /notes`, `POST /notes` and
`GET /notes/1`. The trick for keeping state between requests is to pass the
database into the handler with a closure:

```text
server.serve("127.0.0.1:8080", |req| handle(conn, req))
```

## Logging in {#login}

A login page needs three things the browser sends or keeps (since 1.20):

- `server.form(req)` reads what an HTML `<form method="post">` sent, as a
  map: `name=Lina&password=...` becomes `["name": "Lina", ...]`.
- `server.cookies(req)` reads the cookies the browser sent back.
- `server.with_cookie(reply, name, value)` adds a cookie to a reply. It is
  `HttpOnly` (page scripts cannot read it) and `SameSite=Lax` (other sites
  cannot send it with their forms). An empty value deletes the cookie,
  which is how you log out. Without a fourth argument the browser forgets
  the cookie when it closes; with a duration, such as
  `server.with_cookie(reply, "session", id, 720h)`, it keeps it that long
  (`Max-Age`, since 1.28).

```elomar
use std.server

fn main() {
    let req = { method: "POST", path: "/login", query: [:], headers: ["cookie": "theme=dark"], body: "name=Lina&password=secret+123" }
    let form = server.form(req)
    print(form["name"], form["password"])
    print(server.cookies(req)["theme"])
    let reply = server.with_cookie(server.redirect("/"), "session", "abc")
    print(reply.headers["Set-Cookie"])
}
```

Together with `crypto.hash_password` (see the
[toolbox lesson](10-toolbox.html#passwords)) and a database, that is a
whole site with accounts. The repository has one, written all in Arabic:
[`examples/login`](https://github.com/abobasel86/elomar-lang/tree/main/examples/login)
signs up, logs in, shows a private page, lets members write posts, changes a password and logs out, and its tests
(`elomar test` in that folder) call the site with requests built in the
test, without a network.

To start a site of your own from it, one command makes the project (since
1.21):

```bash
elomar new mysite --web
cd mysite
elomar test                 # 23 passed
elomar run src/main.elo     # then open http://127.0.0.1:8080
```

The project has that site in `src/site.elo`, its pages' HTML in
`templates/`, its tests in `tests/`, and an `elomar.toml` that allows only
what it needs: listening on `127.0.0.1:8080`, reading `public/` (its
stylesheet) and `templates/`, and writing in `data/`, where the accounts
are kept (`data/site.db`), so they stay after you stop the site. Change the
pages in `templates/` and `src/site.elo` and keep `elomar test` passing.
[A website in ten minutes](13-first-site.html) walks through it step by step.

## Stylesheets and images {#static}

`server.static(req, folder)` (since 1.22) answers a request with a file from
a folder: `/style.css` gets `public/style.css`, `/img/logo.png` gets
`public/img/logo.png`, and `/` gets `public/index.html`. It gives `None`
when there is no such file, so the handler goes on to its own pages:

```elomar
use std.server

fn handle(req: HttpRequest) -> HttpResponse !{fs} {
    match server.static(req, "public") {
        Some(file) => return file
        None => {}
    }
    return server.html(200, "<link rel=\"stylesheet\" href=\"/style.css\"><h1>Hello</h1>")
}
```

The folder must be listed in `filesystem_read` in `elomar.toml`
(`filesystem_read = ["public"]`); reading anything else is an error. The
file is sent with its type (`text/css`, `image/png`, `text/javascript`, …).
Only `GET` and `HEAD` requests are answered, and a path that tries to leave
the folder (`/../elomar.toml`) or names a hidden file (`/.env`) finds
nothing. The `--web` project and `examples/login` use it for their
stylesheet.

## Safe HTML {#escape}

A name a visitor typed can hold HTML of its own: `<script>…</script>`. Put
it in a page as it is, and it runs in every browser that opens the page.
`server.escape(text)` (since 1.23) turns `&`, `<`, `>`, `"` and `'` into
their HTML entities, so the text shows as text:

```elomar
use std.server

fn main() {
    let name = "<script>alert('hi')</script>"
    print(server.escape(name))
    let page = server.html(200, "<p>Hello, {server.escape(name)}</p>")
    print(page.body)
}
```

Escape every text that came from outside (a form, the address, the
database) before it goes into HTML, as an element's content or inside a
quoted attribute (`value="{server.escape(name)}"`). In Arabic it is
`خادم.آمن`. Templates, next, do it for you.

## Page templates {#templates}
{% raw %}

A whole page in a string is hard to read and easy to get wrong. Put the
HTML in a file of its own instead, `templates/page.html`, with a name in
double braces where each value goes:

```html
<!doctype html>
<html>
<head><title>{{title}}</title></head>
<body>
<h1>{{title}}</h1>
{{{content}}}
</body>
</html>
```

`server.render(file, values)` (since 1.24) reads the file and fills it from
a map, and gives the HTML as a string:

```elomar
use std.server

fn page(title: String, content: String) -> HttpResponse !{fs} {
    return server.html(200, server.render("templates/page.html", ["title": title, "content": content]))
}
```

- `{{name}}` is replaced by the value **escaped**, as by `server.escape`,
  so a value can never inject HTML. Spaces inside are allowed:
  `{{ name }}`.
- `{{{name}}}`, with three braces, puts the value in as it is. Use it only
  for HTML you made yourself, such as another template's result.
- A name used in the file but missing from the map is an error, so a typo
  shows up in your tests at once. Values the file does not use are
  ignored.
- The folder must be in `filesystem_read` (`filesystem_read = ["public",
  "templates"]`).

The file is read on every call, so a change to a template shows on the next
request, without restarting the site. In Arabic it is `خادم.قالب`. The
`--web` site and `examples/login` keep their pages in `templates/`.

{% endraw %}
## Markdown {#markdown}

`server.markdown(text)` (Arabic: `خادم.ماركداون`, since 1.29) turns
Markdown into HTML you can put in a page: headings (`#`), **bold**
(`**bold**`), *italic*, lists, links, quotes (`>`), code, tables and
~~strikethrough~~. It is made for text that visitors write, so it is safe
like a template's {% raw %}`{{value}}`{% endraw %}: HTML written in the text is
shown as text, and a link or image whose address is not `http:`, `https:`,
`mailto:` or a path on your site (`javascript:`, for example) points to `#`.

```elomar
use std.server

fn main() {
    print(server.markdown("# Hello\n\nSome **bold** text and a [link](https://example.com)."))
    print(server.markdown("Hi <script>alert(1)</script> and [click](javascript:alert(1))"))
}
```

```text
<h1>Hello</h1>
<p>Some <strong>bold</strong> text and a <a href="https://example.com">link</a>.</p>

<p>Hi &lt;script&gt;alert(1)&lt;/script&gt; and <a href="#">click</a></p>
```

Put the result in a template with three braces, {% raw %}`{{{body}}}`{% endraw %},
because it is HTML already.

## Paths with variables {#paths}

A page for each post or each member has the variable in its path:
`/posts/42`, `/u/Lina`. `server.match_path(pattern, path)` (since 1.25)
compares a path with a pattern in which `:name` stands for any part, and
gives the parts as a map, or `None` if the path has another shape:

```elomar
use std.server

fn handle(req: HttpRequest) -> HttpResponse {
    match server.match_path("/posts/:id", req.path) {
        Some(parts) => return server.text(200, "post number {parts["id"]}")
        None => {}
    }
    return server.text(404, "not found")
}

fn main() {
    let req = { method: "GET", path: "/posts/42", query: [:], headers: [:], body: "" }
    print(handle(req).body)
    print(server.match_path("/u/:name/posts/:n", "/u/Lina/posts/7"))
    print(server.match_path("/posts/:id", "/posts/1/edit"))
}
```

Both are split at `/`, and the path must have exactly as many parts as the
pattern; a trailing `/` does not matter. The other parts of the pattern
must be equal. `req.path` is already URL-decoded, so `/u/%D9%84...` gives
the Arabic name itself; to put a name in a link, encode it with
`encoding.url_encode`. In Arabic it is `خادم.طابق_مسار`. `examples/login`
uses it for a public page for each member, `/u/name`.

## Limiting login attempts {#attempts}

Argon2id makes each password check slow, but someone can still try
password after password against one name. `examples/login` and the
`--web` site keep every failed attempt in a table, and after 5 failures
for one name within 15 minutes they answer `429` for that name, even when
the password is right, until the minutes pass:

```elomar
use std.db
use std.time

let max_failures = 5
let window = 15 * 60 * 1000    // 15 minutes, in milliseconds like time.now()

fn too_many(conn: Db, name: String) -> Bool !{db} {
    let since = time.now() - window
    return match db.query_one<Int>(conn, "SELECT COUNT(*) FROM failures WHERE name = :name AND at > :since", { name: name, since: since }) {
        Ok(Some(n)) => n >= max_failures
        _ => false
    }
}

fn main() {
    match db.open(":memory:") {
        Ok(conn) => {
            db.execute(conn, "CREATE TABLE failures (name TEXT NOT NULL, at INTEGER NOT NULL)")
            for _ in 0..5 {
                db.execute(conn, "INSERT INTO failures (name, at) VALUES (:name, :at)", { name: "lina", at: time.now() })
            }
            print(too_many(conn, "lina"), too_many(conn, "omar"))
        }
        Err(e) => print(e.message())
    }
}
```

A failed attempt adds a row (and removes the rows older than the window);
a successful login removes that name's rows. The limit is per name, so one
person guessing cannot lock out the others, and an unknown name counts
like a known one, so the answers do not tell which names exist. Behind a
proxy you can also limit by address there: Caddy and nginx both have
rate limits.

## Sessions that end, and changing a password {#sessions}

A session cookie that never expires stays good forever if it is ever
stolen. So `examples/login` and the `--web` site keep when each session
began, and a session older than 30 days logs no one in; the member logs in
again. The cookie itself lasts as long (`720h`, the fourth argument of
`server.with_cookie`). Each new login also deletes the sessions that have
ended, so the table does not grow:

```elomar
use std.db
use std.time

let session_life = 30 * 24 * 60 * 60 * 1000    // 30 days, in milliseconds

fn user(conn: Db, id: String) -> Option<String> !{db} {
    let since = time.now() - session_life
    return match db.query_one<String>(conn, "SELECT name FROM sessions WHERE id = :id AND at > :since", { id: id, since: since }) {
        Ok(name) => name
        Err(_) => None
    }
}

fn main() {
    match db.open(":memory:") {
        Ok(conn) => {
            db.execute(conn, "CREATE TABLE sessions (id TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL)")
            db.execute(conn, "INSERT INTO sessions (id, name, at) VALUES ('new', 'lina', :now)", { now: time.now() })
            db.execute(conn, "INSERT INTO sessions (id, name, at) VALUES ('old', 'omar', :then)", { then: time.now() - 31 * 24 * 60 * 60 * 1000 })
            print(user(conn, "new"), user(conn, "old"))    // Some(lina) None
        }
        Err(e) => print(e.message())
    }
}
```

A member who has logged in can change their password at `/password`. The
page asks for the current password too, so someone who finds the computer
left logged in cannot change it, and a wrong current password counts as a
failed attempt, [like a login](#attempts). After the change the site
deletes the member's other sessions: whoever logged in with the old
password elsewhere is logged out, and this session stays.

A database made by a version before 1.27 has no `at` column in `sessions`;
`site.جهز` adds it, and the sessions that were there end.

## Posts by members {#posts}

The `--web` site and `examples/login` are also a small blog. A member who
has logged in writes a post at `/new` (a title up to 100 characters and a
text up to 10,000); it gets its own page at `/posts/1`, `/posts/2` and so
on, the home page lists the posts newest first, and each member's page
lists their posts, 10 to a page (since 1.31), with "newer" and "older"
links to `/?page=2` and on. The writer edits a post at `/posts/1/edit` (since 1.30): a form
filled with the title and text; after saving, the post's page shows
"edited on" and the date. Only the writer sees the edit link and the
delete button, and only the writer's request edits or deletes the post;
anyone else gets `403`.

Each part uses what the lessons above show: the posts are a table, the
page of one post comes from `server.match_path("/posts/:id", req.path)`
and `parse_int`, and it is filled from `templates/post.html`, so a title
with `<script>` in it is shown, not run. The text is Markdown, turned into
HTML by [`server.markdown`](#markdown). The page number comes from
`req.query`, and is 1 unless it is a positive number, so `?page=abc` does
not break the page; the query asks for 11 posts (`LIMIT :n OFFSET :skip`)
to know whether another page follows. Deleting checks the writer in the
SQL itself, and so does editing
(`UPDATE posts SET ... WHERE id = :id AND author = :name`):

```elomar
use std.db

fn delete_post(conn: Db, id: Int, name: String) -> Bool !{db} {
    // Deletes only if `name` wrote it: one row changed, or none.
    return match db.execute(conn, "DELETE FROM posts WHERE id = :id AND author = :name", { id: id, name: name }) {
        Ok(1) => true
        _ => false
    }
}

fn main() {
    match db.open(":memory:") {
        Ok(conn) => {
            db.execute(conn, "CREATE TABLE posts (id INTEGER PRIMARY KEY, author TEXT NOT NULL, title TEXT NOT NULL)")
            db.execute(conn, "INSERT INTO posts (author, title) VALUES ('lina', 'Hello')")
            print(delete_post(conn, 1, "omar"), delete_post(conn, 1, "lina"))    // false true
        }
        Err(e) => print(e.message())
    }
}
```

### Comments {#comments}

Since 1.33 members comment under every post (up to 2,000 characters);
visitors who have not logged in read the comments and see a link to log
in. A comment is plain text escaped with `server.escape`, not Markdown,
and its lines are kept by `white-space: pre-line` in `style.css`. The
comment's writer or the post's writer deletes it, checked in the SQL
itself:

```sql
DELETE FROM comments WHERE id = :id
  AND (author = :name OR post IN (SELECT id FROM posts WHERE author = :name))
```

Deleting a post deletes its comments too.

### Posting limits {#limits}

Since 1.34 each member may write 5 posts and 20 comments an hour, just as
[logins are limited](#attempts), so one account cannot flood the site.
More gets `429` with the form as they wrote it, to send a little later.
The count comes from the same tables, since every post and comment keeps
its time in the `at` column, and the numbers are constants at the top of
`src/site.elo` (`حد_المنشورات` and `حد_التعليقات`) for you to change.

To change the status of a response you already have, copy it with another
[status](05-types.html) (since 1.36):

```elomar
use std.server

fn main() {
    let resp = server.html(200, "<p>Too many, try again soon.</p>")
    let limited = { ...resp, status: 429 }
    print(limited.status)    // 429
}
```

## A feed of posts {#feed}

Since 1.32 a `--web` site has an [Atom](https://www.rfc-editor.org/rfc/rfc4287)
feed at `/feed.xml` with the latest 20 posts. Readers follow it in a feed
reader (Thunderbird, for one) and hear of every new post. The head of
every page points to it:
`<link rel="alternate" type="application/atom+xml" href="/feed.xml">`.

The feed is XML text sent with its type, `application/atom+xml`, in a
response the site builds itself. Three things are worth a look:

- **Every value is escaped** with `server.escape`, so a title like
  `A & <b>` does not break the file. The post's HTML from `server.markdown`
  is escaped once more inside `<content type="html">`, as Atom asks.
- **Links are absolute**, since a feed reader does not know your site's
  address: they are built from the `host` header, with `https` when the
  `x-forwarded-proto` header says so (an HTTPS proxy sets it,
  [as in publishing](#deploy)).
- **Times are in RFC 3339**, written by `time.format_as`:

```elomar
use std.time

fn main() {
    print(time.format_as(time.make(2026, 12, 7, 10, 30), "YYYY-MM-DDTHH:mm:ssZ"))    // 2026-12-07T10:30:00Z
}
```

## Publishing your site {#deploy}

On your computer the site answers at `http://127.0.0.1:8080`. To put it on
the internet, run it on a server (a Linux machine you rent, for example)
behind an **HTTPS proxy**: a program such as Caddy or nginx that holds the
certificate, answers the visitors over HTTPS, and passes each request to
your site. Your site keeps listening on `127.0.0.1:8080`, which nobody
outside the machine can reach, so `elomar.toml` does not change.

1. Install Elomar on the server and copy the project to it:

   ```bash
   curl -fsSL https://raw.githubusercontent.com/abobasel86/elomar-lang/main/install.sh | sh
   cd mysite
   elomar test
   ```

2. Keep it running, and start it again after a restart, with a systemd
   service, `/etc/systemd/system/mysite.service`:

   ```ini
   [Unit]
   Description=mysite
   After=network.target

   [Service]
   WorkingDirectory=/home/me/mysite
   ExecStart=/home/me/.elomar/bin/elomar run src/main.elo
   Restart=always
   User=me

   [Install]
   WantedBy=multi-user.target
   ```

   then `sudo systemctl enable --now mysite`. `WorkingDirectory` matters:
   the paths in `elomar.toml` (`public`, `data`) are read from it.

3. Put the proxy in front. With Caddy, which gets the certificate by
   itself, the whole `Caddyfile` is:

   ```text
   example.com {
       reverse_proxy 127.0.0.1:8080
   }
   ```

   With nginx, add `proxy_set_header X-Forwarded-Proto $scheme;` next to
   `proxy_pass http://127.0.0.1:8080;`.

Caddy and that nginx line tell the site that the visitor came over HTTPS
(the `X-Forwarded-Proto: https` header). Then every cookie the site sets
also gets `Secure` (since 1.23), so the browser never sends the session
over plain HTTP. Keep `data/` in your backups: the accounts are in
`data/site.db`.

To accept connections from other machines without a proxy (on your home
network, for a test), listen on `0.0.0.0:8080` in `src/main.elo` and in
`listen` in `elomar.toml`. Do not do that on the internet: without HTTPS,
passwords and sessions travel in the clear.

## Calling other servers

```elomar
use std.http
use std.json

type Answer = { ok: Bool }

fn main() {
    match http.get("https://example.com/api/status") {
        Ok(resp) => {
            print(resp.status)
            print(json.parse<Answer>(resp.body))
        }
        Err(e) => print(e.kind(), e.message())
    }
}
```

Hosts must be allowed first: `network_hosts = ["example.com"]` under
`[permissions]`. HTTPS trusts the certificates bundled with Elomar and the
ones your system trusts, so it works behind antivirus programs and company
proxies that inspect secure connections.
