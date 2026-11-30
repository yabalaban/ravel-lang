use ravel_engine::{compile_bundle, eval, Files, PRELUDE_PATH};
use serde_json::json;
use std::cell::RefCell;
fn files(entries: &[(&str, &str)]) -> Files {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
#[test]
fn bundle_origin_and_path_identity() {
    let std = files(&[(PRELUDE_PATH, "")]);
    for invalid in [
        vec![("main.rl", ""), ("sub/../main.rl", "")],
        vec![("main.rl", ""), ("user/../std/prelude.rl", "")],
        vec![("main.rl", "import { x } from \"../other.rl\"")],
        vec![("main.rl", "import { x } from \"/etc/main.rl\"")],
        vec![
            ("main.rl", "import { x } from \"a.rl\""),
            ("a.rl", "import { y } from \"main.rl\""),
        ],
    ] {
        let err = compile_bundle("main.rl", &files(&invalid), &std).unwrap_err();
        assert_eq!((err.phase, err.code), ("compile", "module"));
    }
    assert!(compile_bundle(
        "main.rl",
        &files(&[("main.rl", "")]),
        &files(&[(PRELUDE_PATH, ""), ("outside.rl", "")])
    )
    .is_err());
}
#[test]
fn debug_stop_inspects_captures_and_parameters() {
    let p = compile_bundle(
        "main.rl",
        &files(&[(
            "main.rl",
            "var total = 2\nfn bump(n: Int) {\n    total + n\n}\npart 1 = bump(3)",
        )]),
        &files(&[(PRELUDE_PATH, "")]),
    )
    .unwrap();
    let stops = RefCell::new(Vec::new());
    let out = eval::run_observed(
        &p,
        &|_| None,
        Some(&|span, env| {
            if span.path == "main.rl" && span.start == [3, 5] {
                stops.borrow_mut().push(env.inspect());
            }
        }),
    )
    .unwrap();
    assert_eq!(out["parts"][0]["value"], json!({"Int":"5"}));
    let stops = stops.borrow();
    assert_eq!(stops.len(), 1);
    assert_eq!(
        stops[0]["total"],
        json!({"mutable":true,"value":{"Int":"2"}})
    );
    assert_eq!(stops[0]["n"], json!({"mutable":false,"value":{"Int":"3"}}));
}
