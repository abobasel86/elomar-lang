//! `elomar new <name> --web`: a website with accounts that runs and passes
//! its tests at once. Its site and tests are those of
//! `examples/login`, so the two never drift apart.

const SITE: &str = include_str!("../../../examples/login/src/site.elo");
const TEST: &str = include_str!("../../../examples/login/tests/site_test.elo");
const STYLE: &str = include_str!("../../../examples/login/public/style.css");
const PAGE: &str = include_str!("../../../examples/login/templates/page.html");
const FORM: &str = include_str!("../../../examples/login/templates/form.html");
const POST: &str = include_str!("../../../examples/login/templates/post.html");
const POST_FORM: &str = include_str!("../../../examples/login/templates/post-form.html");

const MAIN: &str = r#"// A website with accounts: sign up, log in, a private page, posts, log out.
//
//   elomar run src/main.elo
//   then open http://127.0.0.1:8080 in a browser.
//
// The pages are in src/site.elo, their templates (HTML) in templates/, and
// their tests in tests/ (`elomar test`). Files in public (such as style.css)
// are sent as they are. The data lives in data/site.db, so accounts remain
// after the site stops.
use app.site
use std.server
use std.db

fn main() {
    let conn = match db.open("data/site.db") {
        Ok(c) => c
        Err(e) => {
            print("Could not open the database: {e.message()}")
            return
        }
    }
    match site.setup(conn) {
        Ok(_) => {}
        Err(e) => {
            print(e.message())
            return
        }
    }
    print("The site is running at http://127.0.0.1:8080 (Ctrl+C to stop)")
    match server.serve("127.0.0.1:8080", |req| site.handle(conn, req)) {
        Ok(_) => {}
        Err(e) => print("Server error: {e.message()}")
    }
}
"#;

fn config(name: &str) -> String {
    format!(
        r#"# A website with accounts. Run it with `elomar run src/main.elo`, test it with `elomar test`.
[package]
name = "{name}"
version = "0.1.0"
entry = "src/main.elo"

# Everything is denied unless listed here (spec §16.3).
[permissions]
listen = ["127.0.0.1:8080"]      # the address the site listens on
filesystem_read = ["public", "templates"]  # stylesheets and images, and page templates
filesystem_write = ["data"]      # the database, data/site.db
network_hosts = []
python = false
"#
    )
}

/// The files of a web project.
pub(crate) fn files(name: &str) -> Vec<(&'static str, String)> {
    let test = TEST.replacen(
        "// Run these from examples/login with `elomar test`",
        "// Run these from the project folder with `elomar test`",
        1,
    );
    vec![
        ("elomar.toml", config(name)),
        ("src/main.elo", MAIN.to_string()),
        ("src/site.elo", SITE.to_string()),
        ("tests/site_test.elo", test),
        ("public/style.css", STYLE.to_string()),
        ("templates/page.html", PAGE.to_string()),
        ("templates/form.html", FORM.to_string()),
        ("templates/post.html", POST.to_string()),
        ("templates/post-form.html", POST_FORM.to_string()),
        // The database stays out of version control; the folder stays in.
        ("data/.gitignore", "*\n!.gitignore\n".to_string()),
    ]
}
