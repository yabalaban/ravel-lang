use ravel_engine::{compile_bundle, eval, Files, PRELUDE_PATH};
use serde_json::json;

fn project(source: &str) -> Files {
    Files::from([("main.rl".into(), source.into())])
}

fn types_library(definition: &str) -> Files {
    Files::from([
        (
            PRELUDE_PATH.into(),
            "export import { Text } from \"./text/text.rl\"".into(),
        ),
        ("std/text/text.rl".into(), definition.into()),
    ])
}

#[test]
fn text_storage_and_type_name_have_distinct_owners() {
    let library = types_library("export type Text = opaque { scalars:Array<Char> }");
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
            "std/text/text.rl",
        ),
        (
            "part 1 = \"a\"",
            types_library("export type Text<T> = opaque"),
            "std/text/text.rl",
        ),
        (
            "let s = Text { data: 4 }",
            types_library("export type Text = opaque { scalars:Array<Char> }"),
            "main.rl",
        ),
        (
            "type Handle = opaque",
            types_library("export type Text = opaque { scalars:Array<Char> }"),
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
fn a_standard_library_concept_can_be_used_with_a_text_literal() {
    let source = r#"fn tag(_ value: Tagged) { value.tag() }
part 1 = tag("💥é")"#;
    let mut lib = types_library("export type Text = opaque { scalars:Array<Char> }");
    lib.get_mut(PRELUDE_PATH).unwrap().push_str(
        "\nexport concept Tagged { tag() -> Int }\nexport extension fn tag(self:Text) { 5 }",
    );
    let p = compile_bundle("main.rl", &project(source), &lib).unwrap();
    let out = eval::run(&p, &Files::new()).unwrap();
    assert_eq!(out["parts"][0]["value"], json!({"Int":"5"}));
}

#[test]
fn text_really_contains_a_regular_value_semantic_scalar_array() {
    let mut library = types_library(
        r#"
export type Text = opaque { scalars:Array<Char> }
export fn pack(_ input:Array<Char>) { Text {scalars:input} }
export fn unpack(_ value:Text) { value.scalars }
"#,
    );
    library.insert(
        PRELUDE_PATH.into(),
        "export import { Text, pack, unpack } from \"std/text/text.rl\"".into(),
    );
    let source = r#"
let input = #resource("name.txt")
var letters = unpack(input)
let same = pack(['é','🧩'])
var table: OrderedMap<Text,Int> = {}
table[input] = 3
letters[0] = 'λ'
part 1 = (input == same, input == pack(letters), table[same])
part 2 = (pack(letters), input, unpack(same))
part 3 = ('é' in input, pack(letters) > same)
"#;
    let prog = compile_bundle("main.rl", &project(source), &library).unwrap();
    let out = eval::run(&prog, &Files::from([("name.txt".into(), "é🧩".into())])).unwrap();
    assert_eq!(
        out["parts"][0]["value"],
        json!({"Tuple":[{"Bool":true},{"Bool":false},{"Int":"3"}]})
    );
    assert_eq!(
        out["parts"][1]["value"],
        json!({"Tuple":[{"Text":"λ🧩"},{"Text":"é🧩"},{"List":[{"Char":"é"},{"Char":"🧩"}]}]})
    );
    assert_eq!(
        out["parts"][2]["value"],
        json!({"Tuple":[{"Bool":true},{"Bool":true}]})
    );
}

#[test]
fn text_literals_do_not_depend_on_the_order_of_sibling_imports() {
    let mut library = types_library("export type Text = opaque { scalars:Array<Char> }");
    library.insert("std/early.rl".into(), r#"export let label = "é🧩""#.into());
    for prelude in [
        r#"export import { label } from "./early.rl"
export import { Text } from "./text/text.rl""#,
        r#"export import { Text } from "./text/text.rl"
export import { label } from "./early.rl""#,
    ] {
        library.insert(PRELUDE_PATH.into(), prelude.into());
        let source = project("part 1 = label");
        let program = compile_bundle("main.rl", &source, &library).unwrap();
        let out = eval::run(&program, &Files::new()).unwrap();
        assert_eq!(out["parts"][0]["value"], json!({"Text":"é🧩"}));

        let mut invalid = library.clone();
        invalid.insert("std/text/text.rl".into(), "export type Text = Fake".into());
        let error = compile_bundle("main.rl", &source, &invalid).unwrap_err();
        assert_eq!(
            (error.code, error.source.path.as_str()),
            ("type", "std/text/text.rl")
        );
    }
}
