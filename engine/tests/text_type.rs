use ravel_engine::{compile_bundle, eval, Files, PRELUDE_PATH};
use serde_json::json;

fn project(source: &str) -> Files {
    Files::from([("main.rl".into(), source.into())])
}

fn types_library(definition: &str) -> Files {
    Files::from([
        (
            PRELUDE_PATH.into(),
            "export import { Text } from \"./types.rl\"".into(),
        ),
        ("std/types.rl".into(), definition.into()),
    ])
}

#[test]
fn text_storage_and_type_name_have_distinct_owners() {
    let library = types_library("export type Text = opaque");
    let src = r#"type Text = Label(Int)
let subject = #resource("input.txt")
let table = {word: subject}
part 1 = (subject == "é🧩", subject[1], table.word, Label(3))
"#;
    let program = compile_bundle("main.rl", &project(src), &library).unwrap();
    let resources = Files::from([("input.txt".into(), "é🧩".into())]);
    let out = eval::run(&program, &resources).unwrap();
    assert_eq!(
        out["parts"][0]["value"],
        json!({"Tuple":[{"Bool":true},{"Char":"🧩"},{"Text":"é🧩"},{"Variant":{"type":"main.rl::Text","tag":"Label","args":[{"Int":"3"}]}}]})
    );

    let bad = r#"type Text = Label(Int)
let s:Text = "é""#;
    let err = compile_bundle("main.rl", &project(bad), &library).unwrap_err();
    assert_eq!((err.phase, err.code), ("compile", "type"));
}

#[test]
fn a_text_literal_requires_its_reachable_opaque_declaration() {
    for (src, library, owner) in [
        (
            "part 1 = \"a\"",
            Files::from([(PRELUDE_PATH.into(), String::new())]),
            "main.rl",
        ),
        (
            "part 1 = #resource(\"a\")",
            Files::from([(PRELUDE_PATH.into(), String::new())]),
            "main.rl",
        ),
        (
            "part 1 = \"a\"",
            types_library("export type Text = Fake"),
            "std/types.rl",
        ),
        (
            "part 1 = \"a\"",
            types_library("export type Text<T> = opaque"),
            "std/types.rl",
        ),
        (
            "let s = Text { data: 4 }",
            types_library("export type Text = opaque"),
            "main.rl",
        ),
        (
            "type Handle = opaque",
            types_library("export type Text = opaque"),
            "main.rl",
        ),
    ] {
        let err = compile_bundle("main.rl", &project(src), &library).unwrap_err();
        assert_eq!(
            (err.phase, err.code, err.source.path.as_str()),
            ("compile", "type", owner),
            "{src}: {err:?}"
        );
    }
}

#[test]
fn a_standard_library_constraint_can_be_used_with_a_text_literal() {
    let source = r#"fn tag(_ value: Tagged) { value.tag() }
part 1 = tag("💥é")"#;
    let mut lib = types_library("export type Text = opaque");
    lib.get_mut(PRELUDE_PATH).unwrap().push_str(
        "\nexport constraint Tagged { tag() -> Int }\nexport extension fn tag(self:Text) { 5 }",
    );
    let p = compile_bundle("main.rl", &project(source), &lib).unwrap();
    let out = eval::run(&p, &Files::new()).unwrap();
    assert_eq!(out["parts"][0]["value"], json!({"Int":"5"}));
}
