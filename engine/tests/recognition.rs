//! Whole-input, prefix, mismatch and fatal error paths through the public engine.
use ravel_engine::{compile_bundle, eval::run, Diagnostic, Files};
use serde_json::{json, Value};

fn execute(source: &str, input: &str) -> Result<Value, Diagnostic> {
    let project = Files::from([("main.rl".into(), source.into())]);
    let library = ravel_engine::standard_library();
    let resources = Files::from([("input.txt".into(), input.into())]);
    run(&compile_bundle("main.rl", &project, &library)?, &resources)
        .map(|out| out["parts"][0]["value"].clone())
}

#[test]
fn numeric_capture_is_exact_and_suffix_failure_is_annotated() {
    let source = r#"let point = pattern { x=int "," y=int; }
part 1 = #resource("input.txt").parse { point }"#;
    assert_eq!(
        execute(source, "01,-123456789012345678901234567890").unwrap(),
        json!({"Record":{"type":null,"fields":{"x":{"Int":"1"},"y":{"Int":"-123456789012345678901234567890"}}}})
    );
    for (bad, start, end) in [("1.2oops", 2, 3), ("1,2oops", 4, 8), ("1,", 3, 3)] {
        let error = execute(source, bad).unwrap_err();
        assert_eq!((error.phase, error.code), ("run", "parse"));
        let data = error.data.unwrap();
        assert_eq!(data.span.path, "input.txt");
        assert_eq!(data.span.start, [1, start]);
        assert_eq!(data.span.end, [1, end]);
        assert_eq!(data.excerpt, bad);
        assert!(!data.expected.is_empty());
    }
}

#[test]
fn regions_isolate_lines_words_and_sections() {
    let source =
        r#"part 1 = #resource("input.txt").parse { sections { lines { words { int } } } }"#;
    assert_eq!(
        execute(source, "\r\n +1  -02\t\r\n3\r\n\r\n\n4\n").unwrap(),
        json!({"List":[{"List":[{"List":[{"Int":"1"},{"Int":"-2"}]},{"List":[{"Int":"3"}]}]},{"List":[{"List":[{"Int":"4"}]}]}]})
    );
    assert_eq!(execute(source, "").unwrap(), json!({"List":[]}));
}

#[test]
fn suffix_and_alternative_scope() {
    let g = r#"let g = pattern { "a" => 1; "ab" => 2; }"#;
    let whole = format!("{g}\npart 1 = #resource(\"input.txt\").parse {{ (g) }}");
    let nested = format!("{g}\npart 1 = #resource(\"input.txt\").parse {{ g \"!\" }}");
    assert_eq!(execute(&whole, "ab").unwrap(), json!({"Int":"2"}));
    let error = execute(&nested, "ab!").unwrap_err();
    assert_eq!(error.data.unwrap().span.start, [1, 2]);
}

#[test]
fn equal_furthest_expectations_and_scalar_coordinates() {
    let src = r#"let line = pattern { "🐈a"; "🐈b"; }
part 1 = #resource("input.txt").parse { lines { line } }"#;
    let error = execute(src, "🐈a\r\n🐈💥").unwrap_err();
    let data = error.data.unwrap();
    assert_eq!(data.span.start, [2, 2]);
    assert_eq!(data.span.end, [2, 3]);
    assert_eq!(data.excerpt, "🐈💥");
    assert_eq!(data.expected.len(), 2);
}

#[test]
fn scan_restarts_one_scalar_after_the_candidate_start() {
    let source = r#"part 1 = #resource("input.txt").scan { "aba" int }"#;
    assert_eq!(
        execute(source, "💥ababa+01aba-2").unwrap(),
        json!({"List":[{"Int":"1"},{"Int":"-2"}]})
    );
}

#[test]
fn separator_commits_to_a_following_item() {
    let source = r#"part 1 = #resource("input.txt").parse { sep(",") { int } }"#;
    assert_eq!(execute(source, "").unwrap(), json!({"List":[]}));
    assert_eq!(
        execute(source, "3,5").unwrap(),
        json!({"List":[{"Int":"3"},{"Int":"5"}]})
    );
    let error = execute(source, "3,x").unwrap_err();
    assert_eq!(error.data.unwrap().span.start, [1, 3]);
}

#[test]
fn zero_width_success_and_fatal_projections_abort() {
    let repeated = r#"part 1 = #resource("input.txt").parse { many { "" } }"#;
    let scanned = r#"part 1 = #resource("input.txt").scan { "" }"#;
    for src in [repeated, scanned] {
        let err = execute(src, "").unwrap_err();
        assert_eq!((err.phase, err.code), ("run", "grammar"));
    }
    let source = r#"let g = pattern { "a" => 1 div 0; "a" => 42; }
part 1 = #resource("input.txt").parse { g }"#;
    let err = execute(source, "a").unwrap_err();
    assert_eq!((err.phase, err.code), ("run", "arithmetic"));
}

#[test]
fn grammar_in_pattern_only_treats_a_mismatch_as_another_arm() {
    let source = r#"let number = pattern { int; }
part 1 = match #resource("input.txt") { number(n) => n; _ => -99; }"#;
    assert_eq!(execute(source, "01").unwrap(), json!({"Int":"1"}));
    assert_eq!(execute(source, "01?").unwrap(), json!({"Int":"-99"}));
}

#[test]
fn lexical_grammars_can_shadow_builtin_names() {
    let src = r#"let int = pattern { "x" => true; }
part 1 = "x".parse { int } and true"#;
    assert_eq!(execute(src, "").unwrap(), json!({"Bool":true}));
    let invalid = r#"let int = 5
part 1 = "4".parse { int }"#;
    let error = execute(invalid, "").unwrap_err();
    assert_eq!((error.phase, error.code), ("compile", "type"));
}

#[test]
fn derived_text_preserves_the_original_resource_location() {
    let src = r#"let lines = #resource("input.txt").parse { lines { rest } }
part 1 = lines[1].parse { "é" int }"#;
    let err = execute(src, "earlier\r\né💥").unwrap_err();
    let data = err.data.unwrap();
    assert_eq!(data.span.path, "input.txt");
    assert_eq!(data.span.start, [2, 2]);
    assert_eq!(data.span.end, [2, 3]);
    assert_eq!(data.excerpt, "é💥");
}

#[test]
fn left_recursion_is_only_an_error_when_the_rule_is_reached() {
    let grammar = r#"let g = pattern { "x" => 1; g => 2; }"#;
    let yes = format!("{grammar}\npart 1 = \"x\".parse {{ g }}");
    let no = format!("{grammar}\npart 1 = \"y\".parse {{ g }}");
    assert_eq!(execute(&yes, "").unwrap(), json!({"Int":"1"}));
    let err = execute(&no, "").unwrap_err();
    assert_eq!((err.phase, err.code), ("run", "grammar"));
}

#[test]
fn composed_terms_preserve_resource_offsets_and_whole_region_choice() {
    let source = r#"syntax row { item=text_pattern => pattern { sep(",") { item }; }; }
let item = pattern { "☃" => 1; "☀" => 2; }
part 1 = #resource("input.txt").parse { lines { row { item } } }"#;
    let err = execute(source, "☃\r\n☀,💥").unwrap_err();
    assert_eq!(err.code, "parse");
    let data = err.data.unwrap();
    assert_eq!(data.span.path, "input.txt");
    assert_eq!((data.span.start, data.span.end), ([2, 3], [2, 4]));
    assert_eq!(data.expected.len(), 2);

    let subject = r#"syntax each { item=text_pattern => pattern { lines { item }; }; }
let item = pattern { "a" => 1; "ab" => 2; }
part 1 = #resource("input.txt").parse { each { item } }"#;
    assert_eq!(
        execute(subject, "ab\r\na").unwrap(),
        json!({"List":[{"Int":"2"},{"Int":"1"}]})
    );
}

#[test]
fn recognizer_type_is_source_owned_and_syntax_captures_are_hygienic() {
    let project = Files::from([
        (
            "numbers.rl".into(),
            r#"
import { Grammar } from "std/types.rl"
export let number: Grammar<Int> = pattern { int; }
"#
            .into(),
        ),
        (
            "main.rl".into(),
            r#"
import { number } from "./numbers.rl"
type Grammar<T> = Local(T)
let local: Grammar<Int> = Local(9)
syntax row { item=text_pattern => pattern { sep(",") { item }; }; }
part 1 = ("01,2".parse { row { number } }, match "03" { number(v) => v; }, local)
"#
            .into(),
        ),
    ]);
    let checked = compile_bundle("main.rl", &project, &ravel_engine::standard_library()).unwrap();
    let image = serde_json::to_vec(&checked).unwrap();
    let loaded = serde_json::from_slice(&image).unwrap();
    let answer = run(&loaded, &Files::new()).unwrap();
    assert_eq!(
        answer["parts"][0]["value"],
        json!({"Tuple":[
            {"List":[{"Int":"1"},{"Int":"2"}]}, {"Int":"3"},
            {"Variant":{"type":"main.rl::Grammar","tag":"Local","args":[{"Int":"9"}]}}
        ]})
    );
}

#[test]
fn a_grammar_name_cannot_manufacture_or_leak_a_recognizer() {
    for source in [
        "type Grammar<T> = Local(T)\nlet g: Grammar<Int> = pattern { int; }",
        "type Grammar<T> = Local(T)\nlet g = Local(1)\npart 1 = \"2\".parse { g }",
        "let g = pattern { int; }\npart 1 = g == g",
        "let g = pattern { int; }\npart 1 = set([g])",
        "part 1 = pattern { int; }",
    ] {
        let error = execute(source, "").expect_err(source);
        assert_eq!((error.phase, error.code), ("compile", "type"), "{error:?}");
    }
    let project = Files::from([("main.rl".into(), "let g = pattern { int; }".into())]);
    let library = Files::from([("std/prelude.rl".into(), String::new())]);
    let error = compile_bundle("main.rl", &project, &library).unwrap_err();
    assert_eq!((error.phase, error.code), ("compile", "type"));
    assert!(error.message.contains("Grammar"), "{error:?}");
}

#[test]
fn grammar_annotation_requires_lexical_type_visibility() {
    let source =
        "let number: Grammar<Int> = pattern { int; }\npart 1 = match \"05\" { number(n) => n; }";
    let project = Files::from([("main.rl".into(), source.into())]);
    let mut library = Files::from([
        (
            "std/prelude.rl".into(),
            "import { Grammar } from \"./types.rl\"".into(),
        ),
        (
            "std/types.rl".into(),
            "export type Text = opaque\nexport type Grammar<T> = opaque".into(),
        ),
    ]);
    let hidden = compile_bundle("main.rl", &project, &library).unwrap_err();
    assert_eq!(hidden.code, "type");
    assert!(
        hidden.message.contains("unknown type Grammar"),
        "{hidden:?}"
    );
    library.insert(
        "std/prelude.rl".into(),
        "export import { Grammar } from \"./types.rl\"".into(),
    );
    let program = compile_bundle("main.rl", &project, &library).unwrap();
    let result = run(&program, &Files::new()).unwrap();
    assert_eq!(result["parts"][0]["value"], json!({"Int":"5"}));
}
