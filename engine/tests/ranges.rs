//! A range is the library's nominal endpoint record. Its lazy cursor and
//! arithmetic are compiled from the supplied module on both targets.
use ravel_engine::{compile_bundle, eval, Files, PRELUDE_PATH};
use serde_json::{json, Value};

fn run(source: &str, library: &Files) -> Value {
    let project = Files::from([("main.rl".into(), source.into())]);
    let program = compile_bundle("main.rl", &project, library).unwrap();
    eval::run(&program, &Files::new()).unwrap()["parts"].clone()
}

#[test]
fn range_sugar_uses_the_library_type_and_methods() {
    // A local homonym must not change the nominal type constructed by '..'.
    // The altered length body demonstrates that a caller-supplied source
    // method actually executes and that its owning type crosses reexports.
    let library = Files::from([
        ("std/core/range.rl".into(), "export type Range = { start:Int, end:Int }\nexport extension fn len(self:Range) { 99 }".into()),
        (PRELUDE_PATH.into(), "export import { Range } from \"./core/range.rl\"".into()),
    ]);
    assert_eq!(run("type Range = { unrelated: Bool }\npart 1 = (2..4, (2..4).len(), Range {unrelated:true})",&library),
        json!([{"label":"1","value":{"Tuple":[{"Record":{"type":"std/core/range.rl::Range","fields":{"start":{"Int":"2"},"end":{"Int":"4"}}}},{"Int":"99"},{"Record":{"type":"main.rl::Range","fields":{"unrelated":{"Bool":true}}}}]}}]));
}

#[test]
fn range_operations_are_lazy_for_arbitrarily_large_endpoints() {
    let source = r#"
fn sum_first_two(_ xs: Iterable<Int>) { sum(xs.take(2)) }
let high = 1000000000000000000000000000000
let interval: Range = (high - 3)..high
part 1 = (interval.start, interval.end, interval.len(), high - 1 in interval, high in interval)
part 2 = (5..1, (5..1).len(), (5..5).take(2))
part 3 = (interval.take(2), sum_first_two(interval))
part 4 = "A🙂𐍈Z".slice(1..3)
"#;
    let parts = run(source, &ravel_engine::standard_library());
    assert_eq!(
        parts[0]["value"],
        json!({"Tuple":[{"Int":"999999999999999999999999999997"},{"Int":"1000000000000000000000000000000"},{"Int":"3"},{"Bool":true},{"Bool":false}]})
    );
    assert_eq!(
        parts[1]["value"],
        json!({"Tuple":[{"Record":{"type":null,"fields":{"start":{"Int":"5"},"end":{"Int":"1"}}}},{"Int":"0"},{"List":[]}]})
    );
    assert_eq!(
        parts[2]["value"],
        json!({"Tuple":[{"List":[{"Int":"999999999999999999999999999997"},{"Int":"999999999999999999999999999998"}]},{"Int":"1999999999999999999999999999995"}]})
    );
    assert_eq!(parts[3]["value"], json!({"Text":"🙂𐍈"}));
}
