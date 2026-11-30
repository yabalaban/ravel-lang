use ravel_engine::{compile_bundle, eval, Diagnostic, Files, PRELUDE_PATH};
use serde_json::{json, Value};

fn run(code: &str) -> Result<Value, Diagnostic> {
    let sources = Files::from([("main.rl".into(), code.into())]);
    let lib = Files::from([(
        PRELUDE_PATH.into(),
        include_str!("../../std/prelude.rl").into(),
    )]);
    let program = compile_bundle("main.rl", &sources, &lib)?;
    Ok(eval::run(&program, &Files::new())?["parts"][0]["value"].clone())
}

#[test]
fn readonly_calls_follow_known_higher_order_arguments() {
    let base = r#"
fn apply(f, x) { f(x) }
let g = grammar { n=int => apply(transform,n); }
part 1 = "2".parse { g }
"#;
    assert_eq!(
        run(&format!("let transform = x => x * 3\n{base}")).unwrap(),
        json!({"Int":"6"})
    );
    assert_eq!(
        run(&format!(
            "var external = 1\nfn transform(x) {{ external += x\nexternal }}\n{base}"
        ))
        .unwrap_err()
        .code,
        "effect"
    );
    assert_eq!(
        run(&format!(
            "fn transform(x) {{ #resource(\"extra.txt\").len() }}\n{base}"
        ))
        .unwrap_err()
        .code,
        "effect"
    );
}

#[test]
fn locals_inside_readonly_calls_can_be_mutated() {
    let source = r#"
fn total(n) {
    var xs = [n]
    let append = xs.push
    append(n)
    fn extra() { xs.push(1) }
    extra()
    sum(xs)
}
let g = grammar { n=int => total(n); }
part 1 = "2".parse { g }
"#;
    assert_eq!(run(source).unwrap(), json!({"Int":"5"}));
    let bad = r#"
var xs=[1]
let append = xs.push
let g = grammar { n=int => append(n); }
part 1 = "2".parse { g }
"#;
    assert_eq!(run(bad).unwrap_err().code, "effect");
}

#[test]
fn search_callback_contract_survives_aliases_and_higher_order_calls() {
    let source = r#"
var touched = 0
let moves = n => { touched += 1
    [edge(n+1,cost:1)]
}
let goal = n => n == 1
let search = dijkstra
fn invoke(search,m,g) { search(0,m,g) }
part 1 = invoke(search,moves,goal).cost
"#;
    assert_eq!(run(source).unwrap_err().code, "effect");
    assert_eq!(
        run("fn bfs(a,b) { a+b }\npart 1=bfs(2,3)").unwrap(),
        json!({"Int":"5"})
    );
}

#[test]
fn immutable_receiver_is_rejected_when_binding_mutator() {
    assert_eq!(
        run("let xs = [1]\nlet append = xs.push\npart 1 = 1")
            .unwrap_err()
            .code,
        "type"
    );
}

#[test]
fn a_callable_record_field_can_shadow_an_extension_in_a_generic_helper() {
    let code = r#"
fn read(r) { r.len() }
var calls = 0
let descriptor = { len: () => { calls += 1
    calls } }
let number = grammar { int => read(descriptor); }
part 1 = "1".parse { number }
"#;
    assert_eq!(run(code).unwrap_err().code, "effect");
}
