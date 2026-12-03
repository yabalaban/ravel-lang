use ravel_engine::{compile_bundle, eval, standard_library, Files, PRELUDE_PATH};
use serde_json::json;

fn files(path: &str, text: &str) -> Files {
    Files::from([(path.into(), text.into())])
}

#[test]
fn aliases_are_std_source_and_reduce_to_native_storage() {
    let empty = files(PRELUDE_PATH, "");
    for annotation in ["List<Int>", "Map<Int,Int>", "Set<Int>"] {
        let source = format!("fn f(_ x: {annotation}) {{ x }}");
        let error = compile_bundle("main.rl", &files("main.rl", &source), &empty).unwrap_err();
        assert_eq!(error.code, "type");
        assert!(error.message.contains("unknown type"));
    }
    let source = r#"let xs: Array<Int> = [10,20]
let a: List<Int> = xs
var counts: OrderedMap<Int, Array<Int>> = {}
let b: Map<Int, List<Int>> = counts
counts[1] = a
part 1 = counts[1]
part 2 = b"#;
    let library = standard_library();
    let project = compile_bundle("main.rl", &files("main.rl", source), &library).unwrap();
    assert_eq!(
        eval::run(&project, &Files::new()).unwrap()["parts"],
        json!([
            {"label":"1","value":{"List":[{"Int":"10"},{"Int":"20"}]}},
            {"label":"2","value":{"Map":[]}}
        ])
    );
}

#[test]
fn forward_and_imported_aliases_preserve_the_original_record_identity() {
    let mut sources = files(
        "lib.rl",
        r#"export type Rows<T> = alias Boxes<Array<T>>
type Boxes<T> = alias Box<T>
export type Box<T> = { rows:T }"#,
    );
    sources.insert(
        "main.rl".into(),
        r#"import {Rows, Box} from "lib.rl"
let a: Rows<Int> = Box { rows: [2] }
let b = Rows { rows: [2] }
part 1 = a == b
part 2 = b"#
            .into(),
    );
    let p = compile_bundle("main.rl", &sources, &files(PRELUDE_PATH, "")).unwrap();
    let out = eval::run(&p, &Files::new()).unwrap();
    assert_eq!(out["parts"][0]["value"], json!({"Bool":true}));
    assert_eq!(
        out["parts"][1]["value"],
        json!({"Record":{
            "type":"lib.rl::Box","fields":{"rows":{"List":[{"Int":"2"}]}}
        }})
    );
}

#[test]
fn malformed_aliases_are_rejected_before_execution() {
    for source in [
        "type A<T> = alias A<T>",
        "type A<T> = alias Array<B<T>>\ntype B<T> = alias A<T>",
        "type A<T> = alias Array<T,T>",
        "type A<T> = alias Unknown<T>",
        "type Bad<T> = alias OrderedMap<Array<T>, Int>",
        "type D<K> = alias OrderedMap<K,Int>\nfn f(_ x: D<Array<Int>>) { x }",
    ] {
        let error = compile_bundle(
            "main.rl",
            &files("main.rl", source),
            &files(PRELUDE_PATH, ""),
        )
        .unwrap_err();
        assert_eq!((error.phase, error.code), ("compile", "type"), "{source}");
    }
}

#[test]
fn set_has_nominal_identity_and_preserves_the_ordered_membership_abi() {
    let source = r#"let original = set([3,1,3])
var copy = original
copy.add(2)
part 1 = copy.remove(3)
copy.add(3)
part 2 = original
part 3 = copy
part 4 = 2 in copy
part 5 = copy == set([3,2,1])
part 6 = collect { for x in copy { yield x } }
var nested = [copy]
let erase = nested[0].remove
let insert = nested[0].add
insert(8)
part 7 = (erase(8), erase(8), nested[0])"#;
    let library = standard_library();
    let p = compile_bundle("main.rl", &files("main.rl", source), &library).unwrap();
    assert_eq!(
        eval::run(&p, &Files::new()).unwrap()["parts"],
        json!([
            {"label":"1","value":{"Bool":true}},
            {"label":"2","value":{"List":[{"Int":"3"},{"Int":"1"}]}},
            {"label":"3","value":{"List":[{"Int":"1"},{"Int":"2"},{"Int":"3"}]}},
            {"label":"4","value":{"Bool":true}}, {"label":"5","value":{"Bool":true}},
            {"label":"6","value":{"List":[{"Int":"1"},{"Int":"2"},{"Int":"3"}]}},
            {"label":"7","value":{"Tuple":[{"Bool":true},{"Bool":false},{"List":[{"Int":"1"},{"Int":"2"},{"Int":"3"}]}]}}
        ])
    );
    for source in [
        "let d: OrderedMap<Set<Int>,Int> = {}",
        "part 1 = set([1]) == { entries: map() }",
        "part 1 = set([1]).entries",
        "part 1 = Set { entries: {} }",
    ] {
        let e = compile_bundle("main.rl", &files("main.rl", source), &library).unwrap_err();
        assert_eq!(e.code, "type", "{source}");
    }
}

#[test]
fn explicit_aliases_cover_scalars_functions_tuples_and_structural_records() {
    let source = r#"type Single = Only
type Amount = alias Int
type Point = alias { x: Amount }
type Coords = alias Point
type Identity<T> = alias T
type Transform = alias fn(Amount) -> Amount
type Pair<T> = alias (T, T)
let pair: Pair<Amount> = (2,3)
let increment: Transform = { x => x + 1 }
let p: Identity<Point> = Coords { x: 4 }
part 1 = match Only { Only => increment(p.x); }
part 2 = p == { x: 4 }
part 3 = p
part 4 = pair"#;
    let project =
        compile_bundle("main.rl", &files("main.rl", source), &standard_library()).unwrap();
    let out = eval::run(&project, &Files::new()).unwrap();
    assert_eq!(out["parts"][0]["value"], json!({"Int":"5"}));
    assert_eq!(out["parts"][1]["value"], json!({"Bool":true}));
    assert_eq!(
        out["parts"][2]["value"],
        json!({"Record":{"type":null,"fields":{"x":{"Int":"4"}}}})
    );
    assert_eq!(
        out["parts"][3]["value"],
        json!({"Tuple":[{"Int":"2"},{"Int":"3"}]})
    );
    assert_eq!(
        compile_bundle(
            "main.rl",
            &files("main.rl", "type X = Array<Int>"),
            &files(PRELUDE_PATH, "")
        )
        .unwrap_err()
        .code,
        "syntax"
    );
}

#[test]
fn transparent_storage_alias_does_not_capture_an_extensions_identity() {
    let library = Files::from([
        (PRELUDE_PATH.into(), "export import { Bag, first } from \"std/bag.rl\"".into()),
        ("std/bag.rl".into(), "export type Bag<T> = alias Array<T>\nexport extension fn first(self: Bag<_>) { self[0] }".into()),
    ]);
    let source = "let values: Bag<Int> = [7]\npart 1 = (values.first(), [9].first())";
    let program = compile_bundle("main.rl", &files("main.rl", source), &library).unwrap();
    let result = eval::run(&program, &Files::new()).unwrap();
    assert_eq!(
        result["parts"][0]["value"],
        json!({"Tuple":[{"Int":"7"},{"Int":"9"}]})
    );

    // The alias and its lexical extension can be imported independently.
    let project = |names: &str| Files::from([
        ("local.rl".into(), "export type Local<T> = alias Array<T>\nexport extension fn last(self: Local<_>) { self[1] }".into()),
        ("main.rl".into(), format!("import {{ {names} }} from \"./local.rl\"\nlet xs: Local<Int> = [4, 5]\npart 1 = xs.last()")),
    ]);
    assert!(compile_bundle("main.rl", &project("Local"), &library).is_err());
    let program = compile_bundle("main.rl", &project("Local, last"), &library).unwrap();
    let result = eval::run(&program, &Files::new()).unwrap();
    assert_eq!(result["parts"][0]["value"], json!({"Int":"5"}));
}
