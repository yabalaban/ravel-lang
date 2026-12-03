//! Execution invariants that also matter for puzzle programs with large inputs.
use ravel_engine::{compile_bundle, eval, Files, PRELUDE_PATH};
use serde_json::{json, Value};

fn evaluate(source: &str) -> Vec<Value> {
    let sources = Files::from([("main.rl".into(), source.into())]);
    let std = ravel_engine::standard_library();
    let p = compile_bundle("main.rl", &sources, &std).unwrap();
    eval::run(&p, &Files::new()).unwrap()["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["value"].clone())
        .collect()
}

#[test]
fn enormous_ranges_only_visit_the_demanded_prefix() {
    let out = evaluate(
        r#"
let end = 10_000_000_000_000_000_000_000_000
part 1 = any x in 0..end where x == 2
part 2 = all x in 0..end where x < 2
var first = 0
for i in 3..end { first = i; break }
part 3 = first
"#,
    );
    assert_eq!(
        out,
        vec![
            json!({"Bool":true}),
            json!({"Bool":false}),
            json!({"Int":"3"})
        ]
    );
}

#[test]
fn a_bound_nested_mutator_resolves_its_key_only_once() {
    let out = evaluate(
        r#"
var xs = [[0], [1]]
var i = 0
fn choose() { i += 1; i - 1 }
let append = xs[choose()].push
append(3)
append(4)
part 1 = i
part 2 = xs[0]
part 3 = xs[1]
"#,
    );
    assert_eq!(
        out,
        vec![
            json!({"Int":"1"}),
            json!({"List":[{"Int":"0"},{"Int":"3"},{"Int":"4"}]}),
            json!({"List":[{"Int":"1"}]})
        ]
    );
}

#[test]
fn closure_keeps_escaped_local_frame_alive() {
    let out = evaluate(
        r#"
fn counter(_ seed: Int) {
    var n = seed
    let bump = { () => n += 1; n }
    bump
}
let first = counter(10)
let second = counter(20)
part 1 = (first(), second(), first())
"#,
    );
    assert_eq!(
        out,
        vec![json!({"Tuple":[{"Int":"11"},{"Int":"21"},{"Int":"12"}]})]
    );
}

#[test]
fn closures_keep_the_binding_visible_at_definition() {
    let out = evaluate(
        r#"
let x = 1
fn earlier() {
    let y = { () => x }
    fn get() { x }
    let x = "shadow"
    (y()+1, get(), x)
}
fn forward() {
    let a = next()
    fn next() { 10 }
    a
}
part 1 = earlier()
part 2 = forward()
"#,
    );
    assert_eq!(
        out,
        vec![
            json!({"Tuple":[{"Int":"2"},{"Int":"1"},{"Text":"shadow"}]}),
            json!({"Int":"10"})
        ]
    );
}

#[test]
fn a_module_declaration_masks_the_prelude_before_initialization() {
    let sources = Files::from([("main.rl".into(), "part 1 = current\nlet current = 8".into())]);
    let std = Files::from([(PRELUDE_PATH.into(), "export let current = 2".into())]);
    let p = compile_bundle("main.rl", &sources, &std).unwrap();
    let err = eval::run(&p, &Files::new()).unwrap_err();
    assert_eq!((err.phase, err.code), ("run", "requirement"));
    assert_eq!(err.source.start, [1, 10]);
}

#[test]
fn closure_parameters_and_shorthand_use_the_same_call_model() {
    assert_eq!(
        evaluate(
            r#"
let binary = { (a, b) => a + b }
let destructure = { ((_, b, _, _)) => b }
let project = { $0[1] }
let nested = { ($0, { $1 }) }
part 1 = binary(2, 3)
part 2 = destructure((1, 7, 2, 3))
part 3 = project(("first", 9))
let (_, inner) = nested(0)
part 4 = inner("unused", 11)
part 5 = [("first", 13)].map { $0[1] }[0]
"#,
        ),
        [5, 7, 9, 11, 13].map(|n| json!({"Int": n.to_string()}))
    );
}

#[test]
fn extra_only_record_unpacks_evaluate_once_without_adding_arguments() {
    let out = evaluate(
        r#"
var calls = 0
fn next() { calls += 1; calls }
fn zero() { 42 }
fn identity(x) { x }
part 1 = zero(..{extra:next()})
part 2 = identity(next(), ..{extra:next()})
part 3 = calls
"#,
    );
    assert_eq!(
        out,
        vec![json!({"Int":"42"}), json!({"Int":"2"}), json!({"Int":"3"})]
    );
}
