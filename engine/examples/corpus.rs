//! cargo run --release -p ravel-engine --example corpus
//! Node loads the repository's existing fixture definitions. The native
//! engine executes both the original and the generated variants in process.
use ravel_engine::{compile_bundle, eval, standard_library, Diagnostic, Files, Program};
use serde::Deserialize;
use serde_json::{json, Value};
use std::process::Command;

#[derive(Deserialize)]
struct Case {
    id: String,
    title: String,
    files: Files,
    library: Option<Files>,
    invalid: Option<Value>,
    #[serde(default)]
    runs: Vec<Run>,
}
#[derive(Deserialize)]
struct Run {
    resources: Files,
    expect: Value,
}

fn check(result: Result<Value, Diagnostic>, expected: &Value, lines: usize, name: &str) -> Value {
    let Err(mut error) = result else {
        let actual = result.unwrap();
        assert_eq!(&actual, expected, "{name}");
        return actual;
    };
    let want = &expected["error"];
    assert_eq!(error.phase, want["phase"], "{name}: {error:?}");
    assert_eq!(error.code, want["code"], "{name}: {error:?}");
    if !error.source.path.starts_with("std/") {
        error.source.start[0] -= lines;
        error.source.end[0] -= lines;
    }
    if let Some(path) = want["source"]["path"].as_str() {
        assert_eq!(error.source.path, path, "{name}");
    }
    if let Some(line) = want["source"]["line"].as_u64() {
        assert_eq!(error.source.start[0], line as usize, "{name}");
    }
    if let Some(data) = want.get("data") {
        assert_eq!(json!(error.data.as_ref().unwrap().span), *data, "{name}");
    }
    // A diagnostic may mention a generated identifier containing a byte
    // position. Compare its category and complete source and input locations.
    json!([error.phase, error.code, error.source, error.data])
}

fn exercise(case: &Case, lib: &Files, header: &str) -> Vec<Value> {
    let name = format!("{} {} ({header:?})", case.id, case.title);
    let lines = header.lines().count();
    let files = case
        .files
        .iter()
        .map(|(path, text)| {
            if header.is_empty() {
                return (path.clone(), text.clone());
            }
            let (bom, body) = text.split_at(if text.starts_with('\u{feff}') { 3 } else { 0 });
            (
                format!("./unused/../{path}"),
                format!("{bom}{header}{body}"),
            )
        })
        .collect();
    let compiled = compile_bundle("main.rl", &files, case.library.as_ref().unwrap_or(lib));
    if let Some(want) = &case.invalid {
        return vec![check(Err(compiled.expect_err(&name)), want, lines, &name)];
    }
    let mut program = compiled.unwrap_or_else(|e| panic!("{name}: {e:?}"));
    if !header.is_empty() {
        let image = serde_json::to_vec(&program).unwrap();
        let mut decoder = serde_json::Deserializer::from_slice(&image);
        decoder.disable_recursion_limit();
        program = Program::deserialize(&mut decoder).unwrap();
        decoder.end().unwrap();
    }
    case.runs
        .iter()
        .map(|r| check(eval::run(&program, &r.resources), &r.expect, lines, &name))
        .collect()
}

fn main() {
    let output = Command::new("node")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .args([
            "--input-type=module",
            "-e",
            r#"
            import {projects} from './scripts/conformance/projects.mjs';
            import {generated} from './scripts/conformance/generated.mjs';
            process.stdout.write(JSON.stringify([...await projects(), ...generated()]));
        "#,
        ])
        .output()
        .expect("Node is required to load the conformance corpus");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cases: Vec<Case> = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!cases.is_empty());
    let lib = standard_library();
    let mut checks = 0;
    for case in &cases {
        let original = exercise(case, &lib, "");
        assert!(!original.is_empty());
        for header in ["// λ\n", "// 🦀\r\n\r\n// shifted\r\n"] {
            assert_eq!(exercise(case, &lib, header), original, "{}", case.id);
            checks += original.len();
        }
    }
    println!(
        "{} projects passed, {checks} transformed observations",
        cases.len()
    );
}
