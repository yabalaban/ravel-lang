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
            "var total = 2\nfn bump(_ n: Int) {\n    total + n\n}\npart 1 = bump(3)",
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

#[test]
fn replay_stops_in_imports_and_repeated_lines_with_live_values() {
    let project = files(&[
        ("main.rl", "import { add } from \"./math.rl\"\nvar total = 0\nfor n in [1, 2] {\n    total += add(n)\n}\npart 1 = total"),
        ("math.rl", "let base = 4\nexport fn add(_ n: Int) {\n    base + n\n}"),
    ]);
    let program = compile_bundle(
        "main.rl",
        &project,
        &files(&[(PRELUDE_PATH, "export let library_value = 90")]),
    )
    .unwrap();
    let resources = Files::new();
    let issue = |command| {
        eval::debug::run(
            &program,
            &resources,
            serde_json::from_value(command).unwrap(),
        )
        .unwrap()
    };
    let first = issue(json!({}));
    assert_eq!(first["paused"]["index"], 1);
    assert_eq!(first["paused"]["source"]["path"], "math.rl");
    assert_eq!(
        first["paused"]["locals"],
        json!([{"name":"add","value":"<function>","mutable":false}])
    );
    let run_to = |index, line, path| {
        issue(json!({"after":index, "mode":"continue","breakpoints":[{"path":path,"line":line}]}))
    };
    let mut index = 0;
    for expected in ["1", "2"] {
        let stopped = run_to(index, 3, "math.rl");
        let pause = &stopped["paused"];
        assert_eq!(pause["reason"], "breakpoint");
        assert_eq!(pause["source"]["start"], json!([3, 5]));
        let scope = pause["locals"].as_array().unwrap();
        assert!(scope
            .iter()
            .any(|v| v["name"] == "n" && v["value"] == expected));
        assert!(scope
            .iter()
            .any(|v| v["name"] == "base" && v["value"] == "4"));
        assert!(scope.iter().all(|v| v["name"] != "library_value"));
        index = pause["index"].as_u64().unwrap();
    }
    let final_stop = run_to(index, 6, "main.rl");
    assert!(final_stop["paused"]["locals"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["name"] == "total" && v["mutable"] == true && v["value"] == "11"));
    let result = issue(json!({"mode":"step","after":final_stop["paused"]["index"]}));
    assert_eq!(result, eval::run(&program, &resources).unwrap());
}

#[test]
fn stepping_stops_before_failure_and_limits_long_runs_and_previews() {
    let module = |source: &str| {
        compile_bundle(
            "main.rl",
            &files(&[("main.rl", source)]),
            &files(&[
                (PRELUDE_PATH, "export import {Text} from \"std/text/text.rl\""),
                ("std/text/text.rl", include_str!("../../std/text/text.rl")),
            ]),
        )
        .unwrap()
    };
    let program = module("let input = #resource(\"input.txt\")\npart 1 = 7 div 0");
    let resources = files(&[("input.txt", &"🌲".repeat(20_000))]);
    let issue = |command| {
        eval::debug::run(
            &program,
            &resources,
            serde_json::from_value(command).unwrap(),
        )
    };
    let stopped = issue(json!({"after":1})).unwrap();
    let text = stopped["paused"]["locals"][0]["value"].as_str().unwrap();
    assert!(text.contains("…") && text.chars().count() < 100);
    assert_eq!(issue(json!({"after":2})).unwrap_err().code, "arithmetic");
    let endless = module("while true {}");
    let pause = eval::debug::run(
        &endless,
        &resources,
        serde_json::from_value(json!({"mode":"continue"})).unwrap(),
    )
    .unwrap();
    assert_eq!(pause["paused"]["reason"], "limit");
    assert_eq!(pause["paused"]["source"]["start"], json!([1, 1]));
}

#[test]
fn compiled_image_preserves_structural_calls_and_traversal() {
    let project = files(&[(
        "main.rl",
        r#"
type Batch = { values: List<Int> }
extension fn iter(self: Batch) { self.values.iter() }
extension fn len(self: Batch) { self.values.len() }
extension fn at(self: Batch, _ key: Int) { self.values[key] }
extension fn updated(self: Batch, _ key: Int, _ item: Int) {
    var copy = self.values
    copy[key] = item
    Batch{values:copy}
}
concept Sortable { Iterable<Comparable> }
fn ordered(_ xs:Sortable) { xs.sort() }
let size = { (x: Countable) => x.len() }
var xs = Batch{values:[2,4]}
part 1 = size(xs) + sum(xs)
syntax row { field=text_pattern => pattern { sep(",") { field }; }; }
xs[0] += sum("2,4".parse { row { int } })
let links = graph { 8 -- 4; }
part 2 = (xs[0], ordered(xs), links.neighbors(8), any n in xs where n == 8)
let next = xs.select { n where n > 4 => n }.iter()
part 3 = collect { while case Some(n) = next() { yield n } }
"#,
    )]);
    let program = compile_bundle("main.rl", &project, &ravel_engine::standard_library()).unwrap();
    let image = serde_json::to_vec(&program).unwrap();
    let loaded = serde_json::from_slice(&image).unwrap();
    let result = eval::run(&loaded, &Files::new()).unwrap();
    assert_eq!(result["parts"][0]["value"], json!({"Int":"8"}));
    assert_eq!(result["parts"][2]["value"], json!({"List":[{"Int":"8"}]}));
    assert_eq!(
        result["parts"][1]["value"],
        json!({"Tuple":[{"Int":"8"},{"List":[{"Int":"4"},{"Int":"8"}]},{"List":[{"Int":"4"}]},{"Bool":true}]})
    );
}

#[test]
fn raw_storage_intrinsics_require_the_exact_runtime_module() {
    let library = files(&[
        (PRELUDE_PATH, ""),
        ("std/runtime/intrinsics.rl", "export let size = __len"),
        ("std/runtime/neighbor.rl", "export let forged = __len"),
        (
            "std/reexport.rl",
            "export import { size } from \"runtime/intrinsics.rl\"",
        ),
    ]);
    for (path, source, code) in [
        (
            "main.rl",
            "import { size } from \"std/runtime/intrinsics.rl\"",
            "module",
        ),
        (
            "std/runtime/neighbor.rl",
            "import { forged } from \"std/runtime/neighbor.rl\"",
            "type",
        ),
        (
            "main.rl",
            "import { size } from \"std/reexport.rl\"\npart 1 = size([1])",
            "type",
        ),
    ] {
        let program = files(&[("main.rl", source)]);
        let error = compile_bundle("main.rl", &program, &library).unwrap_err();
        assert_eq!(
            (error.phase, error.code, error.source.path.as_str()),
            ("compile", code, path)
        );
    }
}

#[test]
fn bundle_path_normalization_is_idempotent_at_drive_syntax() {
    for rejected in ["./a:b.rl", "a:b.rl", "fold/../a:b.rl"] {
        assert!(ravel_engine::canonical(rejected).is_err(), "{rejected}");
    }
    let path = ravel_engine::canonical("./folder//file.rl").unwrap();
    assert_eq!(ravel_engine::canonical(&path).unwrap(), path);
}

#[test]
fn grouped_infix_errors_cover_the_entire_expression() {
    let library = ravel_engine::standard_library();
    let sources = files(&[("main.rl", "part 1 = (true) + (false)")]);
    let error = ravel_engine::compile_bundle("main.rl", &sources, &library).unwrap_err();
    assert_eq!((error.source.start, error.source.end), ([1, 10], [1, 26]));
    let sources = files(&[("main.rl", "part 1 = (10) div (0)")]);
    let program = ravel_engine::compile_bundle("main.rl", &sources, &library).unwrap();
    let error = ravel_engine::eval::run(&program, &Files::new()).unwrap_err();
    assert_eq!((error.source.start, error.source.end), ([1, 10], [1, 22]));
}

#[test]
fn observed_functions_cannot_alias_a_later_runs_code_slot() {
    let lib = files(&[(PRELUDE_PATH, "")]);
    let program = |body: &str| {
        let src = format!("let f = {{ x => {body} }}\npart 1 = f(7)");
        compile_bundle("main.rl", &files(&[("main.rl", &src)]), &lib).unwrap()
    };
    let saved = RefCell::new(None);
    eval::run_observed(
        &program("x + 1"),
        &|_| None,
        Some(&|span, env| {
            if span.path == "main.rl" && span.start[0] == 2 {
                *saved.borrow_mut() = env.get("f");
            }
        }),
    )
    .unwrap();
    let err = eval::run_observed(
        &program("x + 2"),
        &|_| None,
        Some(&|span, env| {
            if span.path == "main.rl" && span.start[0] == 2 {
                env.bind("f", saved.borrow_mut().take().unwrap(), false);
            }
        }),
    )
    .unwrap_err();
    assert_eq!((err.phase, err.code), ("run", "requirement"));
    assert!(err.message.contains("another run"));
}
