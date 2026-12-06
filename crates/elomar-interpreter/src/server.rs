//! `std.server`: a small HTTP/1.1 server for web APIs and pages.
//!
//! - It listens only on addresses listed in `[permissions] listen`.
//! - Requests are handled one at a time by calling the program's handler,
//!   so handlers never run concurrently (no shared-state races).
//! - Each connection carries one request (`Connection: close`). Bodies need
//!   `Content-Length` (chunked uploads get 411), and size and time limits
//!   protect the program from slow or huge requests.
//! - An error inside the handler becomes a 500 response; the error is
//!   printed and the server keeps running.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::time::Duration;

use elomar_ast::Span;
use elomar_diagnostics::Text;

use crate::value::Function;
use crate::{Exec, Flow, Interpreter, MapKey, RuntimeError, Value};

const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_HEADERS: usize = 100;
const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(10);

fn error(kind: &str, message: String) -> Value {
    Value::Result(Err(Rc::new(Value::enum_value(
        "HttpError",
        kind,
        vec![Value::str(message)],
    ))))
}

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        _ => "",
    }
}

fn text_map(pairs: Vec<(String, String)>) -> Value {
    let map: BTreeMap<MapKey, Value> = pairs
        .into_iter()
        .map(|(k, v)| (MapKey::from_value(&Value::str(k)), Value::str(v)))
        .collect();
    Value::Map(Rc::new(map))
}

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Rc::new(
        fields.into_iter().map(|(n, v)| (Rc::from(n), v)).collect(),
    ))
}

/// A response record, as `server.text` and the other helpers build it.
pub(crate) fn reply(status: i64, content_type: &str, body: String) -> Value {
    record(vec![
        ("status", Value::Int(status)),
        (
            "headers",
            text_map(vec![("Content-Type".into(), content_type.into())]),
        ),
        ("body", Value::str(body)),
    ])
}

/// A field of a request or response record.
fn field<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    match v {
        Value::Record(fields) => fields.iter().find(|(k, _)| &**k == name).map(|(_, v)| v),
        _ => None,
    }
}

/// `name=value` pairs separated by `;`, as a browser sends cookies.
fn parse_cookies(header: &str) -> Vec<(String, String)> {
    header
        .split(';')
        .filter_map(|pair| {
            let (name, value) = pair.split_once('=')?;
            let name = name.trim();
            let value = value.trim().trim_matches('"');
            let value = percent_encoding::percent_decode_str(value)
                .decode_utf8()
                .ok()?;
            (!name.is_empty()).then(|| (name.to_string(), value.into_owned()))
        })
        .collect()
}

/// Characters a cookie value may hold as they are; others are encoded.
const COOKIE_VALUE: &percent_encoding::AsciiSet = &percent_encoding::CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b',')
    .add(b';')
    .add(b'\\')
    .add(b'%');

/// `server.with_cookie(reply, name, value[, life])`: adds a `Set-Cookie`
/// header, HttpOnly and SameSite=Lax; an empty value deletes the cookie.
/// With `life` (a `Duration`) the browser keeps it that long (`Max-Age`, in
/// whole seconds). Several cookies on one reply are kept on separate lines
/// of the one header.
fn with_cookie(args: &[Value], span: Span) -> Result<Value, RuntimeError> {
    let name = text(&args[1]);
    let token = |c: char| c.is_ascii_alphanumeric() || "!#$&'*+-.^_`|~".contains(c);
    if name.is_empty() || !name.chars().all(token) {
        return Err(RuntimeError::new(
            "R0006",
            span,
            Text::new(
                format!("`{name}` is not a valid cookie name (use letters, digits, `-` and `_`)"),
                format!(
                    "`{name}` ليس اسمًا صالحًا لملف ارتباط (استخدم الحروف اللاتينية والأرقام و`-` و`_`)"
                ),
            ),
        ));
    }
    let value = text(&args[2]);
    let mut cookie = format!(
        "{name}={}; Path=/; HttpOnly; SameSite=Lax",
        percent_encoding::utf8_percent_encode(value, COOKIE_VALUE)
    );
    if value.is_empty() {
        cookie.push_str("; Max-Age=0");
    } else if let Some(Value::Duration(ms)) = args.get(3) {
        cookie.push_str(&format!("; Max-Age={}", (*ms).max(0) / 1000));
    }
    let Value::Record(fields) = &args[0] else {
        unreachable!("checked reply")
    };
    let mut fields = (**fields).clone();
    for (k, v) in fields.iter_mut() {
        if &**k == "headers"
            && let Value::Map(m) = v
        {
            let mut m = (**m).clone();
            let key = MapKey::from_value(&Value::str("Set-Cookie"));
            let line = match m.get(&key) {
                Some(Value::Str(old)) if !old.is_empty() => format!("{old}\n{cookie}"),
                _ => cookie.clone(),
            };
            m.insert(key, Value::str(line));
            *v = Value::Map(Rc::new(m));
        }
    }
    Ok(Value::Record(Rc::new(fields)))
}

/// `server.escape(text)`: the text made safe to put inside HTML, as an
/// element's content or a quoted attribute value.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// `server.match_path(pattern, path)`: the variables of `path` if it has
/// the shape of `pattern`. Both are split at `/` (empty parts are skipped,
/// so a trailing `/` does not matter); a pattern part `:name` takes any
/// non-empty part of the path, and every other part must be equal.
fn match_path(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let want: Vec<&str> = pattern.split('/').filter(|p| !p.is_empty()).collect();
    let have: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if want.len() != have.len() {
        return None;
    }
    let mut vars = Vec::new();
    for (w, h) in want.iter().zip(&have) {
        match w.strip_prefix(':') {
            Some(name) if !name.is_empty() => vars.push((name.to_string(), h.to_string())),
            _ if w == h => {}
            _ => return None,
        }
    }
    Some(vars)
}

/// `server.markdown(text)`: Markdown as HTML that is safe to put in a page.
/// HTML written in the text is shown as text, not used, and a link or image
/// whose address is not `http:`, `https:`, `mailto:` or relative (such as
/// `javascript:`) points to `#` instead.
fn markdown(source: &str) -> String {
    use pulldown_cmark::{CowStr, Event, Options, Parser, Tag};
    fn safe(url: CowStr<'_>) -> CowStr<'_> {
        let lower = url.trim().to_ascii_lowercase();
        let scheme_end = lower.find(':');
        let relative = match scheme_end {
            None => true,
            Some(i) => lower[..i].contains(['/', '?', '#']),
        };
        if relative
            || ["http:", "https:", "mailto:"]
                .iter()
                .any(|s| lower.starts_with(s))
        {
            url
        } else {
            CowStr::Borrowed("#")
        }
    }
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    let events = Parser::new_ext(source, options).map(|event| match event {
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Link {
            link_type,
            dest_url: safe(dest_url),
            title,
            id,
        }),
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Image {
            link_type,
            dest_url: safe(dest_url),
            title,
            id,
        }),
        other => other,
    });
    let mut out = String::new();
    pulldown_cmark::html::push_html(&mut out, events);
    out
}

/// `server.text`, `html`, `json`, `redirect`, `form`, `cookies`,
/// `with_cookie`, `escape`, `markdown` and `match_path`.
pub(crate) fn helper(func: &str, args: &[Value], span: Span) -> Result<Value, RuntimeError> {
    let status = match args.first() {
        Some(Value::Int(n)) => *n,
        _ => 200,
    };
    Ok(match func {
        "form" => text_map(
            url::form_urlencoded::parse(field(&args[0], "body").map_or("", text).as_bytes())
                .into_owned()
                .collect(),
        ),
        "cookies" => {
            let header = match field(&args[0], "headers") {
                Some(Value::Map(m)) => m
                    .iter()
                    .find(|(k, _)| text(&k.to_value()).eq_ignore_ascii_case("cookie"))
                    .map(|(_, v)| text(v).to_string())
                    .unwrap_or_default(),
                _ => String::new(),
            };
            text_map(parse_cookies(&header))
        }
        "with_cookie" => return with_cookie(args, span),
        "escape" => Value::str(escape(text(&args[0]))),
        "markdown" => Value::str(markdown(text(&args[0]))),
        "match_path" => match match_path(text(&args[0]), text(&args[1])) {
            Some(parts) => Value::some(text_map(parts)),
            None => Value::none(),
        },
        "text" => reply(status, "text/plain; charset=utf-8", text(&args[1]).into()),
        "html" => reply(status, "text/html; charset=utf-8", text(&args[1]).into()),
        "json" => reply(
            status,
            "application/json",
            crate::ai::to_json(&args[1]).to_string(),
        ),
        _ => record(vec![
            ("status", Value::Int(303)),
            (
                "headers",
                text_map(vec![("Location".into(), text(&args[0]).into())]),
            ),
            ("body", Value::str("")),
        ]),
    })
}

/// The header through which `server.static` hands a file that is not text
/// to the server, which sends the file itself. It is never sent on, and the
/// path is checked against `filesystem_read` again before sending.
const FILE_HEADER: &str = "X-Elomar-File";

/// The `Content-Type` for a file name.
fn content_type(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "txt" | "md" => "text/plain; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "xml" => "application/xml",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}

/// `server.static(req, folder)`: the file under `folder` that a `GET` or
/// `HEAD` request asks for, or `None`. A path that would leave the folder or
/// name a hidden file (`..`, `.env`) finds nothing; a folder gives its
/// `index.html`. Reading outside `filesystem_read` is runtime error R0006.
pub(crate) fn static_file(
    policy: &elomar_policy::FsPolicy,
    args: &[Value],
    span: Span,
) -> Result<Value, RuntimeError> {
    let method = field(&args[0], "method").map_or("", text);
    if method != "GET" && method != "HEAD" {
        return Ok(Value::none());
    }
    let folder = text(&args[1]).trim_end_matches(['/', '\\']);
    let path = field(&args[0], "path").map_or("", text);
    let mut parts = Vec::new();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if part.starts_with('.') || part.contains(['\\', ':', '\0']) {
            return Ok(Value::none());
        }
        parts.push(part);
    }
    let mut rel = if parts.is_empty() {
        folder.to_string()
    } else {
        format!("{folder}/{}", parts.join("/"))
    };
    let denied = |message: String| {
        RuntimeError::new(
            "R0006",
            span,
            Text::new(
                format!("server.static: {message}"),
                format!(
                    "server.static: قراءة `{folder}` غير مسموحة؛ أضفه إلى `filesystem_read` في `[permissions]` في elomar.toml"
                ),
            ),
        )
    };
    let mut resolved = policy
        .check(&rel, elomar_policy::Access::Read)
        .map_err(denied)?;
    if resolved.is_dir() {
        rel.push_str("/index.html");
        resolved = policy
            .check(&rel, elomar_policy::Access::Read)
            .map_err(denied)?;
    }
    if !resolved.is_file() {
        return Ok(Value::none());
    }
    let Ok(bytes) = std::fs::read(&resolved) else {
        return Ok(Value::none());
    };
    let kind = content_type(&rel);
    let mut headers = vec![
        ("Content-Type".to_string(), kind.to_string()),
        ("X-Content-Type-Options".to_string(), "nosniff".to_string()),
        ("Cache-Control".to_string(), "no-cache".to_string()),
    ];
    let body = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            headers.push((FILE_HEADER.to_string(), rel));
            String::new()
        }
    };
    Ok(Value::some(record(vec![
        ("status", Value::Int(200)),
        ("headers", text_map(headers)),
        ("body", Value::str(body)),
    ])))
}

/// `server.render(file, values)`: the template in `file` with each
/// `{{name}}` replaced by `values[name]`, escaped as by `server.escape`, and
/// each `{{{name}}}` by the value as it is. A `{{` that is not followed by a
/// name and `}}` stays as it is. Reading outside `filesystem_read`, a file
/// that cannot be read and a name missing from `values` are runtime error
/// R0006.
pub(crate) fn render(
    policy: &elomar_policy::FsPolicy,
    args: &[Value],
    span: Span,
) -> Result<Value, RuntimeError> {
    let file = text(&args[0]);
    let fail = |en: String, ar: String| {
        RuntimeError::new(
            "R0006",
            span,
            Text::new(
                format!("server.render: {en}"),
                format!("server.render: {ar}"),
            ),
        )
    };
    let resolved = policy.check(file, elomar_policy::Access::Read).map_err(|_| {
        fail(
            format!("reading `{file}` is not permitted; add its folder to `filesystem_read` under `[permissions]` in elomar.toml"),
            format!("قراءة `{file}` غير مسموحة؛ أضف مجلده إلى `filesystem_read` في `[permissions]` في elomar.toml"),
        )
    })?;
    let template = std::fs::read_to_string(&resolved).map_err(|e| {
        fail(
            format!("cannot read `{file}`: {e}"),
            format!("تعذرت قراءة `{file}`: {e}"),
        )
    })?;
    let values = match &args[1] {
        Value::Map(m) => m.clone(),
        _ => unreachable!("checked values"),
    };
    let lookup = |name: &str| -> Result<String, RuntimeError> {
        match values.get(&MapKey::from_value(&Value::str(name))) {
            Some(v) => Ok(text(v).to_string()),
            None => Err(fail(
                format!("`{file}` uses `{name}`, which is not in the values"),
                format!("`{file}` يستعمل `{name}` وليس في القيم"),
            )),
        }
    };
    let is_name = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::with_capacity(template.len());
    let mut rest = template.as_str();
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let raw = after.starts_with("{{{");
        let (open, close) = if raw { ("{{{", "}}}") } else { ("{{", "}}") };
        let inner = &after[open.len()..];
        match inner.find(close) {
            Some(end) if is_name(inner[..end].trim()) => {
                let value = lookup(inner[..end].trim())?;
                if raw {
                    out.push_str(&value);
                } else {
                    out.push_str(&escape(&value));
                }
                rest = &inner[end + close.len()..];
            }
            _ => {
                out.push_str("{{");
                rest = &after[2..];
            }
        }
    }
    out.push_str(rest);
    Ok(Value::str(out))
}

struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: String,
}

/// Why a request could not be read: the status to answer with.
struct Reject(u16, &'static str);

fn read_request(stream: &TcpStream) -> Result<Request, Reject> {
    let mut reader = BufReader::new(stream.take((MAX_HEADER_BYTES + MAX_BODY_BYTES) as u64 + 1));
    let mut head_bytes = 0;
    let mut line = String::new();
    let mut read_line = |reader: &mut BufReader<_>, line: &mut String| -> Result<(), Reject> {
        line.clear();
        let n = reader
            .read_line(line)
            .map_err(|_| Reject(400, "could not read the request"))?;
        head_bytes += n;
        if head_bytes > MAX_HEADER_BYTES {
            return Err(Reject(431, "request headers are too large"));
        }
        if n == 0 {
            return Err(Reject(400, "incomplete request"));
        }
        Ok(())
    };
    read_line(&mut reader, &mut line)?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(Reject(400, "malformed request line"));
    };
    if !version.starts_with("HTTP/1.") {
        return Err(Reject(505, "only HTTP/1.x is supported"));
    }
    let method = method.to_ascii_uppercase();
    let target = target.to_string();
    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        read_line(&mut reader, &mut line)?;
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if headers.len() >= MAX_HEADERS {
            return Err(Reject(431, "too many request headers"));
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            return Err(Reject(400, "malformed header"));
        };
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    let header = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    };
    if header("transfer-encoding").is_some() {
        return Err(Reject(411, "send the body with a Content-Length header"));
    }
    let length = match header("content-length") {
        Some(v) => v
            .parse::<usize>()
            .map_err(|_| Reject(400, "invalid Content-Length"))?,
        None => 0,
    };
    if length > MAX_BODY_BYTES {
        return Err(Reject(413, "the request body is too large"));
    }
    let mut body = vec![0u8; length];
    reader
        .read_exact(&mut body)
        .map_err(|_| Reject(400, "incomplete request body"))?;
    let body = String::from_utf8(body).map_err(|_| Reject(415, "the body must be UTF-8 text"))?;

    let (raw_path, raw_query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target.as_str(), ""),
    };
    let path = percent_encoding::percent_decode_str(raw_path)
        .decode_utf8()
        .map_err(|_| Reject(400, "the path is not UTF-8"))?
        .into_owned();
    let query = url::form_urlencoded::parse(raw_query.as_bytes())
        .into_owned()
        .collect();
    Ok(Request {
        method,
        path,
        query,
        headers,
        body,
    })
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        505 => "HTTP Version Not Supported",
        _ => "",
    }
}

/// Adds `Secure` to every cookie, for a request that reached the server
/// through an HTTPS proxy (`X-Forwarded-Proto: https`).
fn secure_cookies(headers: &mut [(String, String)]) {
    for (name, value) in headers.iter_mut() {
        if name.eq_ignore_ascii_case("set-cookie") {
            *value = value
                .split('\n')
                .map(|line| {
                    if line.is_empty()
                        || line
                            .split(';')
                            .any(|a| a.trim().eq_ignore_ascii_case("secure"))
                    {
                        line.to_string()
                    } else {
                        format!("{line}; Secure")
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
}

fn write_response(
    mut stream: &TcpStream,
    status: u16,
    headers: &[(String, String)],
    body: &[u8],
    head_only: bool,
) {
    let mut out = format!("HTTP/1.1 {status} {}\r\n", reason(status));
    let mut has_type = false;
    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        // Several cookies: one `Set-Cookie` line each.
        if lower == "set-cookie" && value.contains('\n') {
            for line in value
                .split('\n')
                .filter(|l| !l.is_empty() && !l.contains('\r'))
            {
                out.push_str(&format!("{name}: {line}\r\n"));
            }
            continue;
        }
        // Header injection: a value may not start a new line.
        if name.is_empty() || name.contains([':', '\r', '\n']) || value.contains(['\r', '\n']) {
            continue;
        }
        if lower == "content-length" || lower == "connection" {
            continue;
        }
        has_type |= lower == "content-type";
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    if !has_type {
        out.push_str("Content-Type: text/plain; charset=utf-8\r\n");
    }
    out.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ));
    let _ = stream.write_all(out.as_bytes());
    if !head_only {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

impl Interpreter<'_, '_> {
    /// `server.serve(address, handler[, max_requests])`. Returns when
    /// `max_requests` (if given and above 0) have been answered.
    pub(crate) fn serve(&mut self, args: Vec<Value>, span: Span) -> Exec<Value> {
        let address = text(&args[0]).to_string();
        let Some(Value::Function(handler)) = args.get(1) else {
            unreachable!("checked handler")
        };
        let handler: Rc<Function> = handler.clone();
        let limit = match args.get(2) {
            Some(Value::Int(n)) if *n > 0 => Some(*n as u64),
            _ => None,
        };
        if !self.ai.permissions().allows_listen(&address) {
            return Ok(error(
                "PolicyDenied",
                format!(
                    "listening on `{address}` is not permitted; add \"{address}\" to `listen` under `[permissions]` in elomar.toml"
                ),
            ));
        }
        let listener = match TcpListener::bind(&address) {
            Ok(l) => l,
            Err(e) => {
                return Ok(error(
                    "Network",
                    format!("cannot listen on `{address}`: {e}"),
                ));
            }
        };
        let mut served = 0u64;
        for incoming in listener.incoming() {
            let Ok(stream) = incoming else { continue };
            let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
            let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
            match read_request(&stream) {
                Err(Reject(status, why)) => {
                    write_response(&stream, status, &[], why.as_bytes(), false);
                }
                Ok(req) => {
                    let head_only = req.method == "HEAD";
                    // Behind an HTTPS proxy, cookies are sent only over HTTPS.
                    let https = req.headers.iter().any(|(n, v)| {
                        n == "x-forwarded-proto"
                            && v.split(',')
                                .next()
                                .is_some_and(|p| p.trim().eq_ignore_ascii_case("https"))
                    });
                    let label = format!("{} {}", req.method, req.path);
                    let value = record(vec![
                        ("method", Value::str(req.method)),
                        ("path", Value::str(req.path)),
                        ("query", text_map(req.query)),
                        ("headers", text_map(req.headers)),
                        ("body", Value::str(req.body)),
                    ]);
                    match self.call_value(&handler, vec![value], span) {
                        Ok(Value::Record(fields)) => {
                            let field = |n: &str| {
                                fields
                                    .iter()
                                    .find(|(k, _)| &**k == n)
                                    .map(|(_, v)| v.clone())
                            };
                            let status = match field("status") {
                                Some(Value::Int(s)) if (100..=599).contains(&s) => s as u16,
                                _ => 500,
                            };
                            let mut headers: Vec<(String, String)> = match field("headers") {
                                Some(Value::Map(m)) => m
                                    .iter()
                                    .map(|(k, v)| (text(&k.to_value()).to_string(), v.to_string()))
                                    .collect(),
                                _ => Vec::new(),
                            };
                            let mut body = field("body")
                                .map(|b| b.to_string().into_bytes())
                                .unwrap_or_default();
                            // A file from `server.static` that is not text.
                            if let Some(i) = headers.iter().position(|(n, _)| n == FILE_HEADER) {
                                let (_, path) = headers.remove(i);
                                match self.fs.check(&path, elomar_policy::Access::Read) {
                                    Ok(resolved) => match std::fs::read(resolved) {
                                        Ok(bytes) => body = bytes,
                                        Err(_) => body.clear(),
                                    },
                                    Err(_) => body.clear(),
                                }
                                if body.is_empty() {
                                    write_response(&stream, 404, &[], b"Not Found", head_only);
                                    served += 1;
                                    if limit.is_some_and(|max| served >= max) {
                                        break;
                                    }
                                    continue;
                                }
                            }
                            if https {
                                secure_cookies(&mut headers);
                            }
                            write_response(&stream, status, &headers, &body, head_only);
                        }
                        Ok(_) => write_response(&stream, 500, &[], b"Internal Server Error", false),
                        Err(Flow::Error(e)) if e.exit.is_some() => {
                            write_response(&stream, 503, &[], b"Service Unavailable", false);
                            return Err(Flow::Error(e));
                        }
                        Err(Flow::Error(e)) => {
                            self.host.print(&format!(
                                "error while handling {label}: {}\n",
                                e.message.en
                            ));
                            write_response(&stream, 500, &[], b"Internal Server Error", false);
                        }
                        Err(other) => return Err(other),
                    }
                }
            }
            served += 1;
            if limit.is_some_and(|max| served >= max) {
                break;
            }
        }
        Ok(Value::Result(Ok(Rc::new(Value::Unit))))
    }
}
