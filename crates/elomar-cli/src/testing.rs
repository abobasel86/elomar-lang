//! `elomar test`: runs the `test_*` functions in the project's `tests/`
//! folder (spec §20.1).
//!
//! Every `.elo` file under `tests/` is a test file. Each top-level function
//! whose name starts with `test_` and that takes no parameters is a test. A
//! test fails if it hits a runtime error (such as a failed `assert` or
//! `assert_eq`) or returns `Err(...)`. Tests run one by one, each in a fresh
//! interpreter with its own AI budget; their output is shown only when they
//! fail. Test files reach the project's code with `use app.<module>`.
//!
//! With `--fuzz` (since 2.2), every function that has a contract, in the
//! test files, the modules they use and the project's entry file, is also
//! called with many made-up arguments (see `fuzz.rs`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use elomar_ast::Item;
use elomar_interpreter::{BufferHost, RuntimeError, Value};

use crate::fuzz::{self, Found};
use crate::{Reporter, find_config, load_ai_runtime, project_root};

enum Outcome {
    Passed,
    /// The test returned `Err(...)`; the text is the error value.
    ReturnedErr(String),
    Crashed(RuntimeError),
}

/// The project's entry file, from `entry = "..."` in `[package]` of
/// `elomar.toml`.
fn entry_file(root: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(root.join("elomar.toml")).ok()?;
    let mut in_package = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package
            && let Some(rest) = line.strip_prefix("entry")
            && let Some(value) = rest.trim_start().strip_prefix('=')
        {
            let value = value.trim().trim_matches('"');
            let p = root.join(value);
            return p.is_file().then_some(p);
        }
    }
    None
}

/// Test files under `<project>/tests`, or just `path` if it is a file.
fn test_files(path: &Path) -> (PathBuf, Vec<PathBuf>) {
    if path.is_file() {
        return (project_root(path), vec![path.to_path_buf()]);
    }
    let root = find_config(&path.join("_.elo"))
        .and_then(|c| c.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| path.to_path_buf());
    let mut files = Vec::new();
    collect(&root.join("tests"), &mut files);
    files.sort();
    (root, files)
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|e| e == "elo") {
            out.push(p);
        }
    }
}

/// A short path for messages: relative to `root` when possible, with `/`.
fn shown(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/")
}

pub(crate) fn run_tests(
    path: &Path,
    filter: Option<&str>,
    fuzz_opts: Option<fuzz::Options>,
    reporter: &Reporter,
) -> ExitCode {
    let (root, mut files) = test_files(path);
    // With `--fuzz`, the entry file's functions are fuzzed too (it has no
    // tests of its own to run).
    let mut entry = None;
    if fuzz_opts.is_some()
        && path.is_dir()
        && let Some(e) = entry_file(&root)
    {
        entry = Some(e.clone());
        files.insert(0, e);
    }
    if files.is_empty() {
        reporter.out("no test files found: put files with `fn test_...()` functions in `tests/`");
        return ExitCode::SUCCESS;
    }

    let (mut passed, mut failed, mut filtered_out, mut broken_files) = (0, 0, 0, 0);
    let mut fuzzed: Vec<String> = Vec::new();
    for file in &files {
        let is_entry = entry.as_ref() == Some(file);
        let name = shown(file, &root);
        let Ok(ai) = load_ai_runtime(file) else {
            reporter.say("error: invalid elomar.toml; run `elomar check` for details");
            return ExitCode::from(2);
        };
        // Paths in messages: relative to the current folder when possible.
        let cwd = std::env::current_dir().unwrap_or_default();
        let entry = PathBuf::from(
            file.strip_prefix(&cwd)
                .unwrap_or(file)
                .display()
                .to_string()
                .replace('\\', "/"),
        );
        crate::packages::fetch_for(file, reporter);
        let loaded = match elomar_loader::load(&entry, &project_root(file)) {
            Ok(l) => l,
            Err(e) => {
                reporter.say(&format!("error: cannot read `{name}`: {e}"));
                broken_files += 1;
                continue;
            }
        };
        let sources = loaded.sources;
        let mut program = loaded.program;
        let mut diags = loaded.diagnostics;
        let mut fuzz_info = elomar_types::FuzzInfo::default();
        if diags.iter().all(|d| !d.is_error()) {
            let (found, info) = elomar_types::check_for_fuzz(
                &mut program,
                elomar_types::CheckOptions {
                    require_main: false,
                    cloud_models: ai.cloud_models.clone(),
                },
            );
            diags.extend(found);
            fuzz_info = info;
        }
        for d in &diags {
            reporter.emit(d, &sources);
        }
        if diags.iter().any(|d| d.is_error()) {
            reporter.out(&format!("{name}: has errors; its tests were not run"));
            broken_files += 1;
            continue;
        }

        if let Some(opts) = &fuzz_opts {
            let (ok, bad) = fuzz_file(
                &program,
                &fuzz_info,
                &mut fuzzed,
                file,
                &name,
                opts,
                filter,
                &sources,
                reporter,
            );
            passed += ok;
            failed += bad;
        }
        if is_entry {
            continue;
        }

        let tests: Vec<String> = program
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Fn(f)
                    if f.name.name.starts_with("test_")
                        && !f.name.name.contains('.')
                        && f.params.is_empty() =>
                {
                    Some(f.name.name.clone())
                }
                _ => None,
            })
            .collect();
        let selected: Vec<&String> = tests
            .iter()
            .filter(|t| filter.is_none_or(|f| t.contains(f)))
            .collect();
        filtered_out += tests.len() - selected.len();
        if selected.is_empty() {
            continue;
        }
        reporter.out(&format!("\nrunning {} test(s) from {name}", selected.len()));

        let mut failures = Vec::new();
        for test in selected {
            let outcome = run_one(&program, test, file);
            let ok = matches!(outcome.0, Outcome::Passed);
            let status = if ok { "ok" } else { "FAILED" };
            reporter.out(&format!("test {test} ... {status}"));
            if ok {
                passed += 1;
            } else {
                failed += 1;
                failures.push((test.clone(), outcome));
            }
        }
        for (test, (outcome, output)) in failures {
            reporter.out(&format!("\n---- {test} ----"));
            if !output.is_empty() {
                print!("{output}");
            }
            match outcome {
                Outcome::Crashed(err) => reporter.emit_out(&err.to_diagnostic(), &sources),
                Outcome::ReturnedErr(value) => reporter.out(&format!("the test returned {value}")),
                Outcome::Passed => {}
            }
        }
    }

    let all_ok = failed == 0 && broken_files == 0;
    let word_en = if all_ok { "ok" } else { "FAILED" };
    let mut en = format!("\ntest result: {word_en}. {passed} passed; {failed} failed");
    if filtered_out > 0 {
        en.push_str(&format!("; {filtered_out} filtered out"));
    }
    if broken_files > 0 {
        en.push_str(&format!("; {broken_files} file(s) with errors"));
    }
    reporter.out(&en);
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// Fuzzes the functions of `program` not fuzzed yet (their names are added
/// to `fuzzed`); returns how many passed and failed.
#[allow(clippy::too_many_arguments)]
fn fuzz_file(
    program: &elomar_ast::Program,
    info: &elomar_types::FuzzInfo,
    fuzzed: &mut Vec<String>,
    file: &Path,
    name: &str,
    opts: &fuzz::Options,
    filter: Option<&str>,
    sources: &elomar_diagnostics::SourceMap,
    reporter: &Reporter,
) -> (usize, usize) {
    let targets: Vec<_> = fuzz::targets(info, fuzzed)
        .into_iter()
        .filter(|t| filter.is_none_or(|f| t.name.contains(f)))
        .cloned()
        .collect();
    for (f, why) in &info.skipped {
        if !fuzzed.contains(f) && filter.is_none_or(|x| f.contains(x)) {
            reporter.out(&format!("fuzz {f} ... skipped: {why}"));
            fuzzed.push(f.clone());
        }
    }
    if targets.is_empty() {
        return (0, 0);
    }
    reporter.out(&format!(
        "\nfuzzing {} function(s) from {name} (seed {})",
        targets.len(),
        opts.seed
    ));
    let Ok(ai) = load_ai_runtime(file) else {
        unreachable!("elomar.toml was valid a moment ago");
    };
    let (mut runtime, fs) = (ai.runtime, ai.fs);
    let results: Vec<(String, Found)> = elomar_interpreter::with_large_stack(|| {
        let mut host = BufferHost::default();
        elomar_interpreter::with_caller(program, &mut host, &mut runtime, fs, |caller| {
            targets
                .iter()
                .map(|t| (t.name.clone(), fuzz::fuzz(caller, info, t, opts)))
                .collect()
        })
        .unwrap_or_else(|err| {
            targets
                .iter()
                .map(|t| {
                    let found = Found::Failed {
                        call: "(setting up the constants)".into(),
                        error: err.clone(),
                    };
                    (t.name.clone(), found)
                })
                .collect()
        })
    });
    let (mut ok, mut bad) = (0, 0);
    let mut failures = Vec::new();
    for (f, found) in results {
        fuzzed.push(f.clone());
        match found {
            Found::Passed { cases, rejected } => {
                ok += 1;
                let mut line = format!("fuzz {f} ... ok ({cases} cases");
                if rejected > 0 {
                    line.push_str(&format!(", {rejected} rejected by `requires`"));
                }
                line.push(')');
                if cases == 0 {
                    line.push_str("; no made-up arguments passed `requires`");
                }
                reporter.out(&line);
            }
            Found::Failed { call, error } => {
                bad += 1;
                reporter.out(&format!("fuzz {f} ... FAILED"));
                failures.push((f, call, error));
            }
        }
    }
    for (f, call, error) in failures {
        reporter.out(&format!("\n---- fuzz {f} ----"));
        reporter.out(&format!("failing call: {call}"));
        reporter.emit_out(&error.to_diagnostic(), sources);
    }
    (ok, bad)
}

/// Runs one test in a fresh interpreter; returns the outcome and what it printed.
fn run_one(program: &elomar_ast::Program, test: &str, file: &Path) -> (Outcome, String) {
    // A fresh runtime per test, so call budgets do not carry over.
    let Ok(ai) = load_ai_runtime(file) else {
        unreachable!("elomar.toml was valid a moment ago");
    };
    let (mut runtime, fs) = (ai.runtime, ai.fs);
    elomar_interpreter::with_large_stack(|| {
        let mut host = BufferHost::default();
        let outcome =
            match elomar_interpreter::run_function(program, test, &mut host, &mut runtime, fs) {
                Ok(v @ Value::Result(Err(_))) => Outcome::ReturnedErr(v.to_string()),
                Ok(_) => Outcome::Passed,
                Err(err) => Outcome::Crashed(err),
            };
        (outcome, host.output)
    })
}
