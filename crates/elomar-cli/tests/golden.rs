//! End-to-end tests through the `elomar` binary:
//! - every `examples/*/main.elo` must run and print `expected.out`;
//! - every `tests/fail/*.elo` must fail with the codes on its `// expect:` line.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn elomar(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_elomar"))
        .args(["--no-color"])
        .args(args)
        .output()
        .expect("run elomar")
}

/// Normalizes line endings so expected files work on every platform.
fn lines(s: &str) -> String {
    s.replace("\r\n", "\n")
}

#[test]
fn examples_produce_expected_output() {
    let mut count = 0;
    for entry in std::fs::read_dir(root().join("examples")).unwrap() {
        let dir = entry.unwrap().path();
        // Single-file examples have `main.elo`; projects have `src/main.elo`.
        let main = [dir.join("main.elo"), dir.join("src/main.elo")]
            .into_iter()
            .find(|p| p.exists())
            .unwrap_or_else(|| dir.join("main.elo"));
        let expected = dir.join("expected.out");
        if !main.exists() || !expected.exists() {
            continue;
        }
        let out = elomar(&["run", main.to_str().unwrap()]);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{} failed:\n{stderr}", main.display());
        assert_eq!(
            lines(&stdout),
            lines(&std::fs::read_to_string(&expected).unwrap()),
            "output of {}",
            main.display()
        );
        count += 1;
    }
    assert!(count >= 5, "expected at least 5 examples, found {count}");
}

/// Runs `main` with `ELOMAR_ENGINE` set to `engine`; the tree walker also
/// runs the calls in `await all` one after another.
fn run_in(engine: &str, main: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_elomar"))
        .args(["--no-color", "run"])
        .arg(main)
        .env("ELOMAR_ENGINE", engine)
        .env("ELOMAR_PARALLEL", if engine == "tree" { "0" } else { "1" })
        .output()
        .expect("run elomar")
}

/// The bytecode engine (with `await all` on several cores) and the
/// tree-walking interpreter (one call after another) must print the same
/// and fail with the same errors, on the programs in `tests/engines`
/// (which also print their `.out` file) and on the examples.
#[test]
fn engines_agree() {
    let mut programs: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    for entry in std::fs::read_dir(root().join("tests/engines")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "elo") {
            programs.push((path.clone(), Some(path.with_extension("out"))));
        }
    }
    for entry in std::fs::read_dir(root().join("examples")).unwrap() {
        let dir = entry.unwrap().path();
        if !dir.join("expected.out").exists() {
            continue;
        }
        if let Some(main) = [dir.join("main.elo"), dir.join("src/main.elo")]
            .into_iter()
            .find(|p| p.exists())
        {
            programs.push((main, None));
        }
    }
    assert!(programs.len() >= 10);
    for (main, expected) in programs {
        let bytecode = run_in("bytecode", &main);
        let tree = run_in("tree", &main);
        let show = |o: &std::process::Output| {
            format!(
                "exit {:?}\n{}\n{}",
                o.status.code(),
                lines(&String::from_utf8_lossy(&o.stdout)),
                lines(&String::from_utf8_lossy(&o.stderr))
            )
        };
        assert_eq!(show(&bytecode), show(&tree), "{}", main.display());
        if let Some(expected) = expected {
            assert_eq!(
                lines(&String::from_utf8_lossy(&bytecode.stdout)),
                lines(&std::fs::read_to_string(&expected).unwrap()),
                "output of {}",
                main.display()
            );
        }
    }
}

#[test]
fn failing_programs_report_expected_codes() {
    let mut count = 0;
    for entry in std::fs::read_dir(root().join("tests/fail")).unwrap() {
        let path = entry.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        let expected: Vec<&str> = src
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("// expect:"))
            .expect("first line must be `// expect: CODE...`")
            .split_whitespace()
            .collect();
        let out = elomar(&["run", path.to_str().unwrap()]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let codes: Vec<&str> = stderr
            .lines()
            .filter_map(|l| l.strip_prefix("error["))
            .filter_map(|l| l.split(']').next())
            .collect();
        assert!(!out.status.success(), "{} should fail", path.display());
        assert_eq!(codes, expected, "codes for {}:\n{stderr}", path.display());
        count += 1;
    }
    assert!(count >= 10);
}

#[test]
fn check_does_not_run_the_program() {
    let main = root().join("examples/hello/main.elo");
    let out = elomar(&["check", main.to_str().unwrap()]);
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no errors"));
}

#[test]
fn version_and_missing_file() {
    let out = elomar(&["--version"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("spec 2.0.0"));
    let out = elomar(&["run", "does-not-exist.elo"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn invalid_config_is_reported() {
    let main = root().join("tests/config-bad/main.elo");
    let out = elomar(&["run", main.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("unknown error kind `Oops`"), "{stderr}");
    assert!(out.stdout.is_empty());
}

// ----- OpenAI provider, end to end against a local fake server -------------

mod fake_openai {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};

    /// Answers every request with `content` as the assistant message, until
    /// the test process exits. Returns the port.
    pub fn start(content: &'static str) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut raw = Vec::new();
                let mut buf = [0u8; 8192];
                while let Ok(n) = stream.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&raw);
                    if let Some(end) = text.find("\r\n\r\n") {
                        let len = text[..end]
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if raw.len() >= end + 4 + len {
                            break;
                        }
                    }
                }
                let authorized = String::from_utf8_lossy(&raw).contains("Bearer sk-test-key");
                let (status, body) = if authorized {
                    let body = format!(
                        r#"{{"choices":[{{"message":{{"role":"assistant","content":{}}},"finish_reason":"stop"}}]}}"#,
                        serde_json_string(content)
                    );
                    (200, body)
                } else {
                    (
                        401,
                        r#"{"error":{"message":"bad key","code":"invalid_api_key"}}"#.to_string(),
                    )
                };
                let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                );
            }
        });
        port
    }

    fn serde_json_string(s: &str) -> String {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }

    /// Writes a project with an OpenAI model pointing at the fake server.
    pub fn project(name: &str, port: u16, allow: bool, effects: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let hosts = if allow {
            format!("network_hosts = [\"127.0.0.1:{port}\"]")
        } else {
            "network_hosts = []".to_string()
        };
        std::fs::write(
            dir.join("elomar.toml"),
            format!(
                "[ai.models.assistant]\nprovider = \"openai\"\nmodel = \"test-model\"\nbase_url = \"http://127.0.0.1:{port}/v1\"\napi_key_env = \"ELOMAR_TEST_OPENAI_KEY\"\n\n[permissions]\n{hosts}\n"
            ),
        )
        .unwrap();
        std::fs::write(
            dir.join("main.elo"),
            format!(
                "use std.ai\n\ntype Answer = {{ label: String, confidence: Float }}\n\npub async fn label(text: String) -> Result<Answer, AIError> {effects} {{\n    return await ai.infer<Answer>(\"assistant\", \"Label the text.\", text, timeout: 5s)\n}}\n\nasync fn main() {{\n    match await label(\"hello\") {{\n        Ok(a) => print(\"label:\", a.label, a.confidence)\n        Err(e) => print(\"error:\", e.kind())\n    }}\n}}\n"
            ),
        )
        .unwrap();
        dir.join("main.elo")
    }
}

fn run_with_key(main: &Path, key: Option<&str>) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_elomar"));
    cmd.args(["--no-color", "run", main.to_str().unwrap()]);
    match key {
        Some(k) => cmd.env("ELOMAR_TEST_OPENAI_KEY", k),
        None => cmd.env_remove("ELOMAR_TEST_OPENAI_KEY"),
    };
    cmd.output().unwrap()
}

#[test]
fn openai_end_to_end() {
    let port = fake_openai::start(r#"{"label": "greeting", "confidence": 0.75}"#);

    let ok = fake_openai::project("openai-ok", port, true, "!{ai, net}");
    let out = run_with_key(&ok, Some("sk-test-key"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "label: greeting 0.75\n"
    );

    let out = run_with_key(&ok, None);
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "error: Authentication\n"
    );

    let out = run_with_key(&ok, Some("sk-wrong"));
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "error: Authentication\n"
    );

    let denied = fake_openai::project("openai-denied", port, false, "!{ai, net}");
    let out = run_with_key(&denied, Some("sk-test-key"));
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "error: PolicyDenied\n"
    );
}

#[test]
fn cloud_models_require_the_net_effect() {
    let main = fake_openai::project("openai-no-net", 9, true, "!{ai}");
    let out = run_with_key(&main, Some("sk-test-key"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("error[E3001]") && stderr.contains("effect `net`"),
        "{stderr}"
    );
}

#[test]
fn openai_config_errors() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("openai-bad-config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("elomar.toml"),
        "[ai.models.a]\nprovider = \"openai\"\nmodel = \"x\"\nbase_url = \"http://api.example.com/v1\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("main.elo"), "fn main() {}\n").unwrap();
    let out = run_with_key(&dir.join("main.elo"), None);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("must use https"), "{stderr}");
}

// ----- Multi-file modules ----------------------------------------------------

/// Writes a project under the test temp folder and returns its main file.
fn module_project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir.join("src/main.elo")
}

fn check_codes(main: &Path) -> (Vec<String>, String) {
    let out = elomar(&["check", main.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let codes = stderr
        .lines()
        .filter_map(|l| l.strip_prefix("error["))
        .filter_map(|l| l.split(']').next())
        .map(str::to_string)
        .collect();
    (codes, stderr)
}

const LIB: &str = "pub fn shout(s: String) -> String {\n    return s.upper() + suffix()\n}\n\nfn suffix() -> String {\n    return \"!\"\n}\n\npub enum Mood {\n    Happy\n    Sad\n}\n";

#[test]
fn modules_run_and_respect_pub() {
    let ok = module_project(
        "modules-ok",
        &[
            ("elomar.toml", ""),
            ("src/lib.elo", LIB),
            (
                "src/main.elo",
                "use app.lib\nfn main() {\n    print(lib.shout(\"hi\"), lib.Mood.Sad)\n    match lib.Mood.Happy {\n        lib.Mood.Happy => print(\"happy\")\n        lib.Mood.Sad => print(\"sad\")\n    }\n}\n",
            ),
        ],
    );
    let out = elomar(&["run", ok.to_str().unwrap()]);
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "HI! lib.Mood.Sad\nhappy\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let private = module_project(
        "modules-private",
        &[
            ("elomar.toml", ""),
            ("src/lib.elo", LIB),
            (
                "src/main.elo",
                "use app.lib\nfn main() {\n    print(lib.suffix())\n}\n",
            ),
        ],
    );
    let (codes, stderr) = check_codes(&private);
    assert_eq!(codes, vec!["E1012"], "{stderr}");
    assert!(stderr.contains("mark it `pub` in src/lib.elo"), "{stderr}");
}

/// An app module may share a std module's name (`src/csv.elo`); only a
/// file that imports both is `E1002`, whichever comes first.
#[test]
fn module_named_like_a_std_module() {
    const CSV: &str = "pub fn parse(text: String) -> String {\n    return \"mine: \" + text\n}\n";
    let ok = module_project(
        "modules-std-name",
        &[
            ("elomar.toml", ""),
            ("src/csv.elo", CSV),
            (
                "src/main.elo",
                "use app.csv\nfn main() {\n    print(csv.parse(\"a,b\"))\n}\n",
            ),
        ],
    );
    let out = elomar(&["run", ok.to_str().unwrap()]);
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "mine: a,b\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    for (name, main) in [
        (
            "modules-std-name-1",
            "use std.csv\nuse app.csv\nfn main() {}\n",
        ),
        (
            "modules-std-name-2",
            "use app.csv\nuse std.csv\nfn main() {}\n",
        ),
    ] {
        let both = module_project(
            name,
            &[
                ("elomar.toml", ""),
                ("src/csv.elo", CSV),
                ("src/main.elo", main),
            ],
        );
        let (codes, stderr) = check_codes(&both);
        assert_eq!(codes, vec!["E1002"], "{stderr}");
        assert!(stderr.contains("src/main.elo:2:9"), "{stderr}");
    }
}

#[test]
fn module_errors() {
    let missing = module_project(
        "modules-missing",
        &[
            ("elomar.toml", ""),
            ("src/main.elo", "use app.nothing\nfn main() {}\n"),
        ],
    );
    let (codes, stderr) = check_codes(&missing);
    assert_eq!(codes, vec!["E1011"], "{stderr}");
    assert!(stderr.contains("src/nothing.elo"), "{stderr}");

    // Errors inside a module point at the module's file.
    let broken = module_project(
        "modules-broken",
        &[
            ("elomar.toml", ""),
            ("src/lib.elo", "pub fn f() -> Int {\n    return \"x\"\n}\n"),
            (
                "src/main.elo",
                "use app.lib\nfn main() {\n    print(lib.f())\n}\n",
            ),
        ],
    );
    let (codes, stderr) = check_codes(&broken);
    assert_eq!(codes, vec!["E2001"], "{stderr}");
    assert!(stderr.contains("src/lib.elo:2:12"), "{stderr}");

    // Imports are per file: `lib` does not see `std.ai` imported by main.
    let isolated = module_project(
        "modules-isolated",
        &[
            ("elomar.toml", ""),
            (
                "src/lib.elo",
                "pub async fn ask() -> Result<String, AIError> !{ai} {\n    return await ai.infer<String>(\"mock\", \"hi\", \"x\")\n}\n",
            ),
            (
                "src/main.elo",
                "use std.ai\nuse app.lib\nasync fn main() {\n    print(await lib.ask())\n}\n",
            ),
        ],
    );
    let (codes, stderr) = check_codes(&isolated);
    assert_eq!(codes, vec!["E1001"], "{stderr}");

    // Unknown items and private types.
    let unknown = module_project(
        "modules-unknown",
        &[
            ("elomar.toml", ""),
            (
                "src/lib.elo",
                "type Secret = { x: Int }\npub fn shout() {}\n",
            ),
            (
                "src/main.elo",
                "use app.lib\nfn main() {\n    lib.shuot()\n    let s: lib.Secret = { x: 1 }\n}\n",
            ),
        ],
    );
    let (codes, stderr) = check_codes(&unknown);
    assert_eq!(codes, vec!["E1008", "E1012"], "{stderr}");
    assert!(stderr.contains("did you mean `lib.shout`?"), "{stderr}");
}

// ----- Editor support: `check --format json` ----------------------------------

fn check_json(main: &Path, stdin_text: &str) -> serde_json::Value {
    use std::io::Write as _;
    let mut child = Command::new(env!("CARGO_BIN_EXE_elomar"))
        .args(["check", "--format", "json", "--stdin"])
        .arg(main)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin_text.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout).expect("valid JSON")
}

#[test]
fn json_diagnostics_for_editors() {
    let main = module_project(
        "editor-json",
        &[
            ("elomar.toml", ""),
            ("src/lib.elo", "pub fn f() -> Int {\n    return \"x\"\n}\n"),
            ("src/main.elo", "fn main() {}\n"),
        ],
    );
    // The unsaved buffer (stdin) is checked, not the file on disk.
    // The emoji is two UTF-16 units wide, as editors count: `"😀"` spans 17..21.
    let result = check_json(
        &main,
        "use app.lib\nfn main() {\n    let ok = 1\n    let x: Int = \"😀\"\n}\n",
    );
    let diags = result["diagnostics"].as_array().unwrap();
    let codes: Vec<&str> = diags.iter().map(|d| d["code"].as_str().unwrap()).collect();
    assert!(codes.contains(&"E2001"), "{result}");
    let in_main = diags
        .iter()
        .find(|d| d["file"].as_str().unwrap().ends_with("main.elo") && d["code"] == "E2001")
        .unwrap();
    assert_eq!(
        in_main["range"]["start"],
        serde_json::json!({ "line": 3, "character": 17 })
    );
    assert_eq!(
        in_main["range"]["end"],
        serde_json::json!({ "line": 3, "character": 21 })
    );
    // Errors inside an imported module carry that module's path.
    assert!(
        diags
            .iter()
            .any(|d| d["file"].as_str().unwrap().ends_with("lib.elo")),
        "{result}"
    );

    // A module file can be checked on its own: no `main` needed.
    let lib = main.parent().unwrap().join("lib.elo");
    let result = check_json(&lib, "pub fn g() -> Int {\n    return 1\n}\n");
    assert_eq!(result["diagnostics"], serde_json::json!([]), "{result}");

    let result = check_json(&main, "fn main() {\n    print(nope)\n}\n");
    assert_eq!(result["diagnostics"][0]["message"], "unknown name `nope`");
}

// ----- elomar new / elomar test --------------------------------------------

fn elomar_in(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_elomar"))
        .args(["--no-color"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn new_project_runs_and_passes_its_tests() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("new-project");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();

    let out = elomar_in(&base, &["new", "myapp"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let app = base.join("myapp");
    for f in [
        "elomar.toml",
        "src/main.elo",
        "src/greeting.elo",
        "tests/greeting_test.elo",
    ] {
        assert!(app.join(f).is_file(), "missing {f}");
    }
    let run = elomar_in(&app, &["run", "src/main.elo"]);
    assert_eq!(
        lines(&String::from_utf8_lossy(&run.stdout)),
        "Hello, world!\n"
    );
    let test = elomar_in(&app, &["test"]);
    let stdout = String::from_utf8_lossy(&test.stdout);
    assert!(test.status.success(), "{stdout}");
    assert!(
        stdout.contains("test result: ok. 2 passed; 0 failed"),
        "{stdout}"
    );

    // An existing, non-empty folder is never overwritten.
    let again = elomar_in(&base, &["new", "myapp"]);
    assert_eq!(again.status.code(), Some(2));
    let bad = elomar_in(&base, &["new", "../escape"]);
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn new_web_project_checks_and_passes_its_tests() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("new-web-project");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();

    let out = elomar_in(&base, &["new", "mysite", "--web"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("http://127.0.0.1:8080"));
    let app = base.join("mysite");
    for f in [
        "elomar.toml",
        "src/main.elo",
        "src/site.elo",
        "tests/site_test.elo",
        "public/style.css",
        "templates/page.html",
        "templates/form.html",
        "templates/post.html",
        "templates/post-form.html",
        "data/.gitignore",
    ] {
        assert!(app.join(f).is_file(), "missing {f}");
    }
    let check = elomar_in(&app, &["check", "src/main.elo"]);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let test = elomar_in(&app, &["test"]);
    let stdout = String::from_utf8_lossy(&test.stdout);
    assert!(test.status.success(), "{stdout}");
    assert!(
        stdout.contains("test result: ok. 23 passed; 0 failed"),
        "{stdout}"
    );
    // The project's permissions cover its database and its address.
    let doctor = elomar_in(&app, &["doctor"]);
    assert!(
        doctor.status.success(),
        "{}{}",
        String::from_utf8_lossy(&doctor.stdout),
        String::from_utf8_lossy(&doctor.stderr)
    );

    // `--web` and `--ai` make different projects.
    let both = elomar_in(&base, &["new", "x", "--web", "--ai", "mock"]);
    assert_eq!(both.status.code(), Some(2));
}

#[test]
fn new_ai_projects_check_and_pass_their_tests() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("new-ai-projects");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    for provider in ["mock", "ollama", "openai", "anthropic"] {
        let name = format!("app-{provider}");
        let out = elomar_in(&base, &["new", &name, "--ai", provider]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let app = base.join(&name);
        let check = elomar_in(&app, &["check", "src/main.elo"]);
        assert!(
            check.status.success(),
            "{provider}: {}",
            String::from_utf8_lossy(&check.stderr)
        );
        let test = elomar_in(&app, &["test"]);
        assert!(
            String::from_utf8_lossy(&test.stdout).contains("test result: ok. 2 passed"),
            "{provider}: {}",
            String::from_utf8_lossy(&test.stdout)
        );
    }
    // The mock project runs offline.
    let run = elomar_in(&base.join("app-mock"), &["run", "src/main.elo"]);
    assert_eq!(
        lines(&String::from_utf8_lossy(&run.stdout)),
        "[URGENT] billing\nclosest note: refund for a double charge\n"
    );
    let bad = elomar_in(&base, &["new", "x", "--ai", "nope"]);
    assert_eq!(bad.status.code(), Some(2));

    // `elomar doctor`: ready offline; a missing key and a placeholder model
    // id are problems, found before any request.
    let doctor = |dir: &Path| {
        Command::new(env!("CARGO_BIN_EXE_elomar"))
            .args(["--no-color", "doctor"])
            .env_remove("OPENAI_API_KEY")
            .current_dir(dir)
            .output()
            .unwrap()
    };
    let ok = doctor(&base.join("app-mock"));
    assert!(ok.status.success());
    assert!(String::from_utf8_lossy(&ok.stdout).contains("Everything looks ready."));
    let missing = doctor(&base.join("app-openai"));
    let text = String::from_utf8_lossy(&missing.stdout);
    assert_eq!(missing.status.code(), Some(1), "{text}");
    assert!(text.contains("write the vendor's model id"), "{text}");
    assert!(text.contains("`OPENAI_API_KEY` is not set"), "{text}");
}

#[test]
fn test_command_reports_failures() {
    let main = module_project(
        "test-failures",
        &[
            ("elomar.toml", ""),
            (
                "src/lib.elo",
                "pub fn double(x: Int) -> Int {\n    return x * 2\n}\n",
            ),
            ("src/main.elo", "fn main() {}\n"),
            (
                "tests/lib_test.elo",
                "use app.lib\n\nfn test_ok() {\n    assert_eq(lib.double(2), 4)\n}\n\nfn test_wrong() {\n    print(\"about to fail\")\n    assert_eq(lib.double(2), 5)\n}\n\nfn test_err() -> Result<Int, String> {\n    return Err(\"nope\")\n}\n\nfn not_a_test() {}\n",
            ),
        ],
    );
    let project = main.parent().unwrap().parent().unwrap();
    let out = elomar_in(project, &["test"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("test test_ok ... ok"), "{stdout}");
    assert!(stdout.contains("test test_wrong ... FAILED"), "{stdout}");
    assert!(
        stdout.contains("about to fail"),
        "output of failed tests is shown: {stdout}"
    );
    assert!(
        stdout.contains("actual:   4") && stdout.contains("expected: 5"),
        "{stdout}"
    );
    assert!(
        stdout.contains("the test returned Err(\"nope\")"),
        "{stdout}"
    );
    assert!(
        stdout.contains("test result: FAILED. 1 passed; 2 failed"),
        "{stdout}"
    );
    assert!(!stdout.contains("not_a_test"), "{stdout}");

    let filtered = elomar_in(project, &["test", "--filter", "ok"]);
    assert!(filtered.status.success());
    assert!(
        String::from_utf8_lossy(&filtered.stdout).contains("1 passed; 0 failed; 2 filtered out")
    );
}

#[test]
fn contracts_end_to_end() {
    let main = module_project(
        "contracts",
        &[
            ("elomar.toml", ""),
            (
                "src/lib.elo",
                "pub fn divide(a: Int, b: Int) -> Int\n    requires b != 0, \"cannot divide by zero\"\n{\n    return a div b\n}\n\npub fn half(n: Int) -> Int\n    ensures result * 2 <= n\n{\n    if n < 0 {\n        return 0\n    }\n    return n div 2\n}\n",
            ),
            (
                "src/main.elo",
                "use app.lib\n\nfn main() {\n    print(lib.half(-4))\n    print(lib.divide(1, 0))\n}\n",
            ),
            (
                "tests/lib_test.elo",
                "use app.lib\n\nfn test_divide() {\n    assert_eq(lib.divide(6, 0), 0)\n}\n",
            ),
        ],
    );
    // `ensures` is the function's fault: the error is at the clause.
    let out = elomar(&["run", main.to_str().unwrap()]);
    let stderr = lines(&String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("error[R0014]: `lib.half` returned a value its contract does not allow"),
        "{stderr}"
    );
    assert!(
        stderr.contains("`ensures result * 2 <= n` is false (result = 0, n = -4)"),
        "{stderr}"
    );
    // `--contracts=requires` trusts `ensures`; `requires` is the caller's
    // fault: the error is at the call.
    let out = elomar(&["run", "--contracts=requires", main.to_str().unwrap()]);
    let stderr = lines(&String::from_utf8_lossy(&out.stderr));
    assert_eq!(lines(&String::from_utf8_lossy(&out.stdout)), "0\n");
    assert!(
        stderr.contains(
            "error[R0014]: `lib.divide` was called with values its contract does not allow"
        ),
        "{stderr}"
    );
    assert!(
        stderr.contains("`requires b != 0` is false (b = 0): cannot divide by zero"),
        "{stderr}"
    );
    assert!(stderr.contains("main.elo:5:11"), "{stderr}");
    // `--contracts=off` checks nothing: the division itself fails.
    let out = elomar(&["run", "--contracts=off", main.to_str().unwrap()]);
    let stderr = lines(&String::from_utf8_lossy(&out.stderr));
    assert!(stderr.contains("error[R0001]"), "{stderr}");
    // In `elomar test`, a broken contract fails the test.
    let project = main.parent().unwrap().parent().unwrap();
    let out = elomar_in(project, &["test"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("test test_divide ... FAILED"), "{stdout}");
    assert!(stdout.contains("R0014"), "{stdout}");
}

#[test]
fn trait_methods_see_their_own_module() {
    let main = module_project(
        "trait-module",
        &[
            (
                "src/shapes.elo",
                "let LOW: Float = 0.0\n\nfn extra() -> Float {\n    return 1.0\n}\n\npub trait Shape {\n    fn area(self) -> Float\n        ensures result >= LOW && result >= extra() - 1.0\n\n    fn more(self) -> Float {\n        return self.area() + extra()\n    }\n}\n",
            ),
            (
                "src/main.elo",
                "use app.shapes.{Shape}\n\ntype Sq = { side: Float }\n\nimpl Shape for Sq {\n    fn area(self) -> Float {\n        return self.side\n    }\n}\n\nfn main() {\n    let s: Sq = { side: 2.0 }\n    print(s.area(), s.more())\n    let t: Sq = { side: -2.0 }\n    print(t.area())\n}\n",
            ),
            ("elomar.toml", ""),
        ],
    );
    let out = elomar(&["run", main.to_str().unwrap()]);
    let stderr = lines(&String::from_utf8_lossy(&out.stderr));
    assert_eq!(lines(&String::from_utf8_lossy(&out.stdout)), "2.0 3.0\n");
    assert!(stderr.contains("error[R0014]"), "{stderr}");
}

#[test]
fn where_and_fuzz_end_to_end() {
    let main = module_project(
        "where-fuzz",
        &[
            (
                "elomar.toml",
                "[package]\nname = \"where-fuzz\"\nversion = \"0.1.0\"\nentry = \"src/main.elo\"\n",
            ),
            (
                "src/grades.elo",
                "pub type Percent = Float where self >= 0.0 && self <= 100.0, \"a percent is between 0 and 100\"\n\npub fn average(xs: List<Percent>) -> Percent {\n    return xs.sum() / xs.length.to_float()\n}\n\npub fn clamp(x: Float) -> Percent {\n    if x < 0.0 {\n        return 0.0\n    }\n    if x > 100.0 {\n        return 100.0\n    }\n    return x\n}\n",
            ),
            (
                "src/main.elo",
                "use app.grades\nuse std.json\n\nfn double(n: Int) -> Int\n    ensures result == n * 2\n{\n    return n + n\n}\n\nfn ask(q: String) -> String\n    requires q != \"\"\n{\n    return input(q)\n}\n\nfn main() {\n    print(json.parse<List<grades.Percent>>(\"[1.0, 500.0]\").is_ok())\n    let p: grades.Percent = grades.clamp(250.0)\n    print(p)\n    let q: grades.Percent = 150.0\n    print(q)\n}\n",
            ),
            (
                "tests/grades_test.elo",
                "use app.grades\n\nfn test_clamp() {\n    assert_eq(grades.clamp(-1.0), 0.0)\n}\n",
            ),
        ],
    );
    // A value that breaks a type's `where` is `R0015`, at the value.
    let out = elomar(&["run", main.to_str().unwrap()]);
    let stderr = lines(&String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "false\n100.0\n"
    );
    assert!(
        stderr.contains("error[R0015]: the value of `q` is not a valid `Percent`"),
        "{stderr}"
    );
    assert!(
        stderr.contains(
            "`where self >= 0.0 && self <= 100.0` is false (self = 150.0): a percent is between 0 and 100"
        ),
        "{stderr}"
    );
    assert!(stderr.contains("main.elo:20:29"), "{stderr}");
    // `--contracts=off` turns the program's own checks off, but parsed
    // JSON is still checked.
    let out = elomar(&["run", "--contracts=off", main.to_str().unwrap()]);
    assert!(out.status.success());
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "false\n100.0\n150.0\n"
    );
    // `elomar test --fuzz` runs the tests, then fuzzes the entry file and
    // the modules: `average([])` divides by zero.
    let project = main.parent().unwrap().parent().unwrap();
    let out = elomar_in(project, &["test", "--fuzz", "--cases", "50"]);
    let stdout = lines(&String::from_utf8_lossy(&out.stdout));
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    for line in [
        "fuzz ask ... skipped: it performs effect `io`",
        "fuzzing 3 function(s) from src/main.elo (seed 1)",
        "fuzz double ... ok (50 cases)",
        "fuzz grades.average ... FAILED",
        "fuzz grades.clamp ... ok (50 cases)",
        "failing call: average([])",
        "error[R0001]: division by zero",
        "test test_clamp ... ok",
        "test result: FAILED. 3 passed; 1 failed",
    ] {
        assert!(stdout.contains(line), "missing `{line}` in:\n{stdout}");
    }
    // The same seed makes the same values; plain `elomar test` does not fuzz.
    let again = elomar_in(project, &["test", "--fuzz", "--cases", "50"]);
    assert_eq!(lines(&String::from_utf8_lossy(&again.stdout)), stdout);
    let out = elomar_in(project, &["test"]);
    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stdout).contains("fuzz"));
}

#[test]
fn example_project_tests_pass() {
    let out = elomar(&["test", root().join("examples/school").to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}");
    assert!(stdout.contains("4 passed; 0 failed"), "{stdout}");
}

#[test]
fn login_example_tests_pass() {
    let out = elomar(&["test", root().join("examples/login").to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}");
    assert!(
        stdout.contains("test test_register_logout_and_login ... ok"),
        "{stdout}"
    );
    assert!(stdout.contains("23 passed; 0 failed"), "{stdout}");
}

// ----- elomar fmt -------------------------------------------------------------

#[test]
fn fmt_command() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fmt-project");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let messy = "fn main( ){\nlet x=1+2;   // sum\nprint( x )\n}\n";
    let tidy = "fn main() {\n    let x = 1 + 2 // sum\n    print(x)\n}\n";
    std::fs::write(dir.join("src/main.elo"), messy).unwrap();
    std::fs::write(dir.join("src/ok.elo"), tidy).unwrap();
    std::fs::write(dir.join("src/broken.elo"), "let s = \"open\n").unwrap();

    // --check reports without writing.
    let out = elomar_in(&dir, &["fmt", "--check", "src/main.elo", "src/ok.elo"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("would reformat src/main.elo"));
    assert_eq!(
        std::fs::read_to_string(dir.join("src/main.elo")).unwrap(),
        messy
    );

    // Formatting a folder rewrites files; broken files are reported, not touched.
    let out = elomar_in(&dir, &["fmt"]);
    assert_eq!(out.status.code(), Some(1), "broken.elo cannot be formatted");
    assert_eq!(
        std::fs::read_to_string(dir.join("src/main.elo")).unwrap(),
        tidy
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("src/broken.elo")).unwrap(),
        "let s = \"open\n"
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("error[E0002]"));

    // --stdin prints the result (used by the VS Code extension).
    use std::io::Write as _;
    let mut child = Command::new(env!("CARGO_BIN_EXE_elomar"))
        .args(["fmt", "--stdin"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(messy.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), tidy);
}

#[test]
fn repository_elo_files_are_formatted() {
    let out = elomar(&[
        "fmt",
        "--check",
        root().join("examples").to_str().unwrap(),
        root().join("tests").to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "run `elomar fmt examples tests`:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn named_imports() {
    let main = module_project(
        "named-imports",
        &[
            ("elomar.toml", ""),
            (
                "src/lib.elo",
                "pub type Point = { x: Int, y: Int }\npub enum Dir {\n    Up\n    Down\n}\npub let ORIGIN: Point = { x: 0, y: 0 }\npub fn moved(p: Point, d: Dir) -> Point {\n    return match d {\n        Dir.Up => ({ x: p.x, y: p.y + 1 })\n        Dir.Down => ({ x: p.x, y: p.y - 1 })\n    }\n}\nfn secret() {}\n",
            ),
            (
                "src/main.elo",
                "use app.lib.{Point, Dir, ORIGIN, moved}\nfn main() {\n    let p: Point = moved(ORIGIN, Dir.Up)\n    match Dir.Down {\n        Dir.Up => print(\"up\")\n        Dir.Down => print(p)\n    }\n}\n",
            ),
        ],
    );
    let out = elomar(&["run", main.to_str().unwrap()]);
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "{ x: 0, y: 1 }\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let bad = module_project(
        "named-imports-bad",
        &[
            ("elomar.toml", ""),
            ("src/lib.elo", "pub fn shout() {}\nfn secret() {}\n"),
            (
                "src/main.elo",
                "use app.lib.{shuot, secret, shout}\nfn shout() {}\nfn main() {}\n",
            ),
        ],
    );
    let (codes, stderr) = check_codes(&bad);
    assert_eq!(codes, vec!["E1008", "E1012", "E1002"], "{stderr}");
    assert!(stderr.contains("did you mean `shout`?"), "{stderr}");
}

#[test]
fn packages_add_use_and_remove() {
    let main = module_project(
        "packages",
        &[
            ("app/elomar.toml", "[package]\nname = \"app\"\n"),
            (
                "app/src/main.elo",
                "use geo.shapes\n\nfn main() {\n    print(shapes.area(2.0, 3.0), shapes.label())\n}\n",
            ),
            (
                "geo/elomar.toml",
                "[package]\nname = \"geo\"\n\n[dependencies]\nunits = { path = \"../units\" }\n",
            ),
            (
                "geo/src/shapes.elo",
                "use app.helpers\nuse units.names\n\npub fn area(w: Float, h: Float) -> Float {\n    return helpers.times(w, h)\n}\n\npub fn label() -> String {\n    return names.unit()\n}\n",
            ),
            (
                "geo/src/helpers.elo",
                "pub fn times(a: Float, b: Float) -> Float {\n    return a * b\n}\n",
            ),
            ("units/elomar.toml", ""),
            (
                "units/src/names.elo",
                "pub fn unit() -> String {\n    return \"m2\"\n}\n",
            ),
        ],
    );
    let root = main.parent().unwrap().parent().unwrap();
    let app = root.join("app");
    let run_in = |dir: &Path, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_elomar"))
            .args(["--no-color"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap()
    };
    // Not a dependency yet: an unknown module.
    let out = run_in(&app, &["check", "src/main.elo"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("E1009"));

    let out = run_in(&app, &["add", "geo", "--path", "../geo"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let toml = std::fs::read_to_string(app.join("elomar.toml")).unwrap();
    assert!(
        toml.contains("[dependencies]\ngeo = { path = \"../geo\" }"),
        "{toml}"
    );
    let out = run_in(&app, &["run", "src/main.elo"]);
    assert_eq!(
        lines(&String::from_utf8_lossy(&out.stdout)),
        "6.0 m2\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let out = run_in(&app, &["remove", "geo"]);
    assert!(out.status.success());
    assert!(
        !std::fs::read_to_string(app.join("elomar.toml"))
            .unwrap()
            .contains("geo =")
    );
    assert!(!run_in(&app, &["remove", "geo"]).status.success());
    assert!(
        !run_in(&app, &["add", "App", "--path", "../geo"])
            .status
            .success()
    );
}

#[test]
fn registry_publish_search_add_and_run() {
    let has_git = Command::new("git").arg("--version").output().is_ok();
    if !has_git {
        return;
    }
    let main = module_project(
        "registry",
        &[
            (
                "strings/elomar.toml",
                "[package]\nname = \"strings\"\nversion = \"1.2.0\"\ndescription = \"Text helpers\"\n",
            ),
            (
                "strings/src/text.elo",
                "pub fn shout(s: String) -> String {\n    return s.upper() + \"!\"\n}\n",
            ),
            ("index/README.md", "An Elomar registry index.\n"),
            (
                "app/elomar.toml",
                "[package]\nname = \"app\"\n\n[registry]\nindex = \"../index\"\n",
            ),
            (
                "app/src/main.elo",
                "use strings.text\n\nfn main() {\n    print(text.shout(\"hi\"))\n}\n",
            ),
        ],
    );
    let root = main.parent().unwrap().parent().unwrap().to_path_buf();
    let home = root.join("home");
    let run_in = |dir: &Path, args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_elomar"))
            .args(["--no-color"])
            .args(args)
            .current_dir(dir)
            .env("ELOMAR_HOME", &home)
            .env_remove("ELOMAR_REGISTRY")
            .output()
            .unwrap();
        (
            out.status.success(),
            lines(&String::from_utf8_lossy(&out.stdout)),
            lines(&String::from_utf8_lossy(&out.stderr)),
        )
    };
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(root.join("strings"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let pkg = root.join("strings");
    let app = root.join("app");
    let url = format!(
        "file:///{}",
        pkg.to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches('/')
    );

    // Uncommitted work cannot be published.
    git(&["init", "--quiet"]);
    let index = root.join("index");
    let index_arg = index.to_str().unwrap();
    let (ok, _, err) = run_in(&pkg, &["publish", "--index", index_arg, "--git", &url]);
    assert!(!ok && err.contains("uncommitted"), "{err}");
    git(&["add", "."]);
    git(&["commit", "--quiet", "-m", "1.2.0"]);
    let (ok, out, err) = run_in(&pkg, &["publish", "--index", index_arg, "--git", &url]);
    assert!(ok, "{err}");
    assert!(out.contains("added strings 1.2.0"), "{out}");
    assert!(err.contains("not on any remote branch"), "{err}");
    let (ok, _, err) = run_in(&pkg, &["publish", "--index", index_arg, "--git", &url]);
    assert!(!ok && err.contains("already published"), "{err}");

    let (ok, out, _) = run_in(&app, &["search", "text"]);
    assert!(ok);
    assert_eq!(out, "strings 1.2.0 - Text helpers\n");

    let (ok, out, err) = run_in(&app, &["add", "strings@2"]);
    assert!(
        !ok && err.contains("no version of `strings` matches `2`"),
        "{out}{err}"
    );
    let (ok, out, err) = run_in(&app, &["add", "strings"]);
    assert!(ok, "{err}");
    assert!(out.contains("added `strings` 1.2.0"), "{out}");
    let toml = std::fs::read_to_string(app.join("elomar.toml")).unwrap();
    assert!(toml.contains("strings = \"^1.2.0\""), "{toml}");
    let (ok, out, err) = run_in(&app, &["run", "src/main.elo"]);
    assert!(ok, "{err}");
    assert_eq!(out, "HI!\n");
    let (_, _, err) = run_in(&app, &["add", "nothing"]);
    assert!(err.contains("not in the registry"), "{err}");
}

/// Every complete program (a block with `fn main`) in the tutorial at
/// `site/` must type-check, so the lessons stay true as the language grows.
/// Blocks that use `app.*` modules belong to a project and are skipped.
#[test]
fn tutorial_programs_check() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tutorial");
    std::fs::create_dir_all(&dir).unwrap();
    let mut pages = Vec::new();
    for lang in ["en"] {
        for entry in std::fs::read_dir(root().join("site").join(lang)).unwrap() {
            pages.push(entry.unwrap().path());
        }
    }
    pages.push(root().join("site/index.md"));
    let mut checked = 0;
    let mut failures = Vec::new();
    for page in pages {
        let text = lines(&std::fs::read_to_string(&page).unwrap());
        let mut in_block = false;
        let mut block = String::new();
        let mut start = 0;
        for (n, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if !in_block && trimmed == "```elomar" {
                in_block = true;
                block.clear();
                start = n + 1;
                continue;
            }
            if in_block && trimmed == "```" {
                in_block = false;
                if !block.contains("fn main") || block.contains("use app.") {
                    continue;
                }
                let file = dir.join("main.elo");
                std::fs::write(&file, &block).unwrap();
                let out = elomar(&["check", file.to_str().unwrap()]);
                if !out.status.success() {
                    failures.push(format!(
                        "{}:{start}\n{}",
                        page.display(),
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
                checked += 1;
                continue;
            }
            if in_block {
                // Lessons indent code inside lists; remove that indent.
                block.push_str(line.strip_prefix("   ").unwrap_or(line));
                block.push('\n');
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        failures.is_empty(),
        "tutorial programs with errors:\n{}",
        failures.join("\n")
    );
    assert!(checked >= 10, "expected tutorial programs, found {checked}");
}

#[test]
fn build_makes_a_standalone_executable() {
    let dir = std::env::temp_dir().join(format!("elomar-build-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("proj");
    let run_dir = dir.join("elsewhere");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::create_dir_all(run_dir.join("data")).unwrap();
    std::fs::write(
        project.join("elomar.toml"),
        "[permissions]\nfilesystem_read = [\"data\"]\n",
    )
    .unwrap();
    std::fs::write(
        project.join("src/main.elo"),
        "use app.greet\nuse std.os\nuse std.fs\n\nfn main() {\n    print(greet.hello(os.args()))\n    print(fs.read_text(\"data/n.txt\"))\n    let xs: List<Int> = []\n    print(xs[1])\n}\n",
    )
    .unwrap();
    std::fs::write(
        project.join("src/greet.elo"),
        "pub fn hello(names: List<String>) -> String {\n    return \"Hello, \" + names.join(\" & \") + \"!\"\n}\n",
    )
    .unwrap();
    std::fs::write(run_dir.join("data/n.txt"), "42").unwrap();

    let exe = run_dir.join(format!("hello{}", std::env::consts::EXE_SUFFIX));
    let out = elomar(&[
        "build",
        project.join("src/main.elo").to_str().unwrap(),
        "-o",
        exe.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Moved away from the project, with the project gone.
    std::fs::remove_dir_all(&project).unwrap();
    let ran = std::process::Command::new(&exe)
        .args(["Lina", "--help"])
        .current_dir(&run_dir)
        .output()
        .unwrap();
    assert_eq!(
        lines(&String::from_utf8_lossy(&ran.stdout)),
        "Hello, Lina & --help!\nOk(\"42\")\n"
    );
    let err = String::from_utf8_lossy(&ran.stderr);
    assert!(
        err.contains("R0003") && err.contains("src/main.elo:9"),
        "{err}"
    );
    assert_eq!(ran.status.code(), Some(1));

    // A program with errors is not built.
    let bad = dir.join("bad.elo");
    std::fs::write(&bad, "fn main() {\n    print(1 + \"a\")\n}\n").unwrap();
    let bad_exe = dir.join(format!("bad{}", std::env::consts::EXE_SUFFIX));
    let out = elomar(&[
        "build",
        bad.to_str().unwrap(),
        "-o",
        bad_exe.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(!bad_exe.exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// Everything the language offers is on the site: every built-in function,
/// every method of every type and every function of the standard modules
/// is named in the reference page. Adding one without a line there fails
/// here.
#[test]
fn site_reference_is_complete() {
    for lang in ["en"] {
        let page = root().join(format!("site/{lang}/12-reference.md"));
        let text = std::fs::read_to_string(&page).unwrap();
        let mut missing = Vec::new();
        for name in elomar_types::BUILTIN_FUNCTIONS {
            if !text.contains(&format!("`{name}(")) {
                missing.push(name.to_string());
            }
        }
        for (ty, methods) in elomar_types::TYPE_METHODS {
            for m in methods.iter().filter(|m| !m.contains('.')) {
                let named = [format!("`{m}("), format!("`.{m}`"), format!("`{m}`")];
                if !named.iter().any(|n| text.contains(n.as_str())) {
                    missing.push(format!("{ty}.{m}"));
                }
            }
        }
        for module in elomar_types::STD_MODULES {
            if !text.contains(&format!("`std.{module}`")) {
                missing.push(format!("std.{module}"));
            }
            for f in elomar_types::module_functions(module) {
                if !text.contains(&format!("`{module}.{f}")) {
                    missing.push(format!("{module}.{f}"));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "{} does not name: {}",
            page.display(),
            missing.join(", ")
        );
    }
}
