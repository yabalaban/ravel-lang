//! Ordered dispatch is a kernel operation. The surface spelling and
//! availability of both match forms come from the supplied source library.
use ravel_engine::{compile_bundle, eval, Diagnostic, Files, PRELUDE_PATH};
use serde_json::{json, Value};

fn dialect() -> Files {
    Files::from([
        (PRELUDE_PATH.into(), "export import { choose } from \"./dispatch.rl\"".into()),
        ("std/syntax/fragments.rl".into(), "export syntax fragment argument = __expr\nexport syntax fragment arm = __arm\nexport syntax fragment branches = clauses(arm)".into()),
        ("std/dispatch.rl".into(), "import { argument, branches } from \"./syntax/fragments.rl\"\nexport syntax choose [argument] { table=branches => table; }".into()),
    ])
}
fn run(source: &str, std: &Files) -> Result<Vec<Value>, Diagnostic> {
    let project = Files::from([("main.rl".into(), source.into())]);
    let p = compile_bundle("main.rl", &project, std)?;
    let result = eval::run(&p, &Files::new())?;
    Ok(result["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["value"].clone())
        .collect())
}

#[test]
fn dispatch_can_be_renamed_and_match_can_be_an_ordinary_binding() {
    let lib = dialect();
    let out = run(
        r#"
let match = 4
var calls = 0
fn probe() { calls += 1; 5 }
let read = choose { n where n > 2 => n + match; _ => 0; }
part 1 = choose probe() { read(9) => 14; _ => 100 div 0; }
part 2 = calls
part 3 = choose { x:2 } { {x} => x; }
part 4 = choose { true => 1; false => 2; }(false)
"#,
        &lib,
    )
    .unwrap();
    assert_eq!(
        out,
        vec![
            json!({"Int":"14"}),
            json!({"Int":"1"}),
            json!({"Int":"2"}),
            json!({"Int":"2"})
        ]
    );
    assert!(run("part 1 = match 3 { x => x; }", &lib).is_err());
    let fatal = run("part 1 = choose 4 { 9 => 1; }", &lib).unwrap_err();
    assert_eq!(
        (fatal.phase, fatal.code, fatal.source.start),
        ("compile", "type", [1, 10])
    );
}

#[test]
fn statement_arms_keep_the_enclosing_loop_collect_and_return_targets() {
    let source = r#"
fn selected(_ input) {
    choose input { n where n > 0 => { return n }; _ => (); }
    -1
}
part 1 = selected(9)
part 2 = collect {
    for x in [3, 0, 7, 5, 9] {
        choose x {
            0 => { continue };
            5 => { break };
            v => { yield v };
        }
        yield x + 1
    }
}
"#;
    let out = run(source, &dialect()).unwrap();
    assert_eq!(
        out,
        vec![
            json!({"Int":"9"}),
            json!({"List":[{"Int":"3"},{"Int":"4"},{"Int":"7"},{"Int":"8"}]})
        ]
    );
}

#[test]
fn pattern_helpers_keep_their_effect_checks_after_source_lowering() {
    let err=run("var counter=0\nlet write=choose { n => { counter+=1; n }; }\npart 1 = choose 2 { write(x) => x; }",&dialect()).unwrap_err();
    assert_eq!((err.phase, err.code), ("compile", "effect"));
    for source in ["part 1 = choose 0 { }", "part 1 = choose 0 { 0 => 1 }"] {
        assert_eq!(
            run(source, &dialect()).unwrap_err().code,
            "syntax",
            "{source}"
        );
    }
}

#[test]
fn optional_prefix_applies_other_callable_projections_in_source_order() {
    let mut lib = dialect();
    lib.insert(
        PRELUDE_PATH.into(),
        "export import { argument } from \"./syntax/fragments.rl\"".into(),
    );
    let program = r#"
syntax combine [argument] { "with" b=argument => { a => (a,b) }; }
var i = 0
fn next() { i += 1; i }
part 1 = combine next() { with next() }
let pair = combine { with 4 }
part 2 = pair(3)
"#;
    assert_eq!(
        run(program, &lib).unwrap(),
        vec![
            json!({"Tuple":[{"Int":"1"},{"Int":"2"}]}),
            json!({"Tuple":[{"Int":"3"},{"Int":"4"}]}),
        ]
    );
}

#[test]
fn a_prefix_form_spelling_can_also_name_an_ordinary_function() {
    let mut calls = "7".to_owned();
    for _ in 0..30 {
        calls = format!("choose({calls})");
    }
    let source = format!("let choose = {{ n => n }}\npart 1 = {calls}");
    assert_eq!(run(&source, &dialect()).unwrap(), vec![json!({"Int":"7"})]);
}

#[test]
fn prefix_subjects_follow_ordinary_expression_layout() {
    let source = r#"
part 1 = choose 2 +

    3 { x => x; }
part 2 = choose not
    false { b => b; }
part 3 = choose ({ n =>
    n + 1 }) { f => f(3); }
"#;
    assert_eq!(
        run(source, &dialect()).unwrap(),
        vec![json!({"Int":"5"}), json!({"Bool":true}), json!({"Int":"4"})]
    );
}

#[test]
fn literal_prefixes_preserve_direct_rule_projection_and_live_captures() {
    let source = r#"
syntax choose [expr] {
    "use" "cases" arms=match_arms => arms;
    "after" extra=expr "then" arms=match_arms => arms;
}
fn selected(x) {
    choose x { use cases n => { return n }; }
    -1
}
part 1 = selected(9)
part 2 = collect {
    for x in [1, 2, 3, 4] {
        choose x { use cases
            2 => { continue };
            4 => { break };
            n => { yield n };
        }
    }
}
var calls = 0
fn next() { calls += 1; calls }
part 3 = choose next() { after next() then n => n; }
part 4 = calls
syntax recognize { "using" rules=pattern_rules => rules; }
let grammar = recognize { using int => None; }
let a: Option<Int> = "1".parse { grammar }
let b: Option<Bool> = "2".parse { grammar }
part 5 = (a == None, b == None)
"#;
    let out = run(source, &ravel_engine::standard_library()).unwrap();
    assert_eq!(
        out,
        vec![
            json!({"Int":"9"}),
            json!({"List":[{"Int":"1"},{"Int":"3"}]}),
            json!({"Int":"1"}),
            json!({"Int":"2"}),
            json!({"Tuple":[{"Bool":true},{"Bool":true}]}),
        ]
    );
}
