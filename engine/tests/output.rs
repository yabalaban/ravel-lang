use ravel_engine::{compile_bundle, eval, standard_library, Diagnostic, Files, Program};
use serde_json::{json, Value};

fn compile(main: &str) -> Result<Program, Diagnostic> {
    compile_bundle(
        "main.rl",
        &Files::from([("main.rl".into(), main.into())]),
        &standard_library(),
    )
}
fn run(main: &str) -> Vec<Value> {
    let program = compile(main).unwrap();
    let out = eval::run(&program, &Files::new()).unwrap();
    out["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["value"].clone())
        .collect()
}
fn invalid(main: &str, code: &str) {
    match compile(main) {
        Err(e) => assert_eq!((e.phase, e.code), ("compile", code), "{main}: {e:?}"),
        Ok(_) => panic!("accepted invalid source: {main}"),
    }
}

#[test]
fn output_is_defined_by_the_owner_even_after_relocation() {
    let library = standard_library();
    let files: Files = library
        .iter()
        .filter(|(k, _)| !k.starts_with("std/core/"))
        .map(|(k, v)| (k.replacen("std/", "project/", 1), v.clone()))
        .collect();
    let mut core: Files = library
        .iter()
        .filter(|(k, _)| k.starts_with("std/core/"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    core.insert("std/prelude.rl".into(), String::new());
    let body = r#"part 1 = (set([2, 1, 2]), [[1, 2]].grid(), 2..5)
part 2 = "\(set([2, 1, 2]))/\([[1, 2], [3, 4]].grid())/\(2..5)""#;
    let mut relocated = files;
    relocated.insert(
        "main.rl".into(),
        format!("import {{ set, grid, Range }} from \"project/prelude.rl\"\n{body}"),
    );
    let project = compile_bundle("main.rl", &relocated, &core).unwrap();
    let a = eval::run(&project, &Files::new()).unwrap();
    let b = eval::run(&compile(body).unwrap(), &Files::new()).unwrap();
    assert_eq!(a, b);
    assert_eq!(
        a["parts"][1]["value"],
        json!({"Text":"Set[2, 1]/1 2\n3 4/2..5"})
    );
}

#[test]
fn nested_encoders_can_hide_non_data_and_recur_over_smaller_types() {
    let values = run(r#"
type Box<T> = opaque { payload:T, callback:fn() -> Int }
extension fn encode(self: Box<_>) { self.payload }
fn wrap(item) { Box { payload:item, callback:{ () => 9 } } }
type Choice = Here(Box<Box<Int>>) | Absent
part 1 = [Here(wrap(wrap(42))),Absent]
part 2 = { inner: wrap("ok") }
"#);
    assert_eq!(
        values[0],
        json!({"List":[{"Variant":{"type":"main.rl::Choice","tag":"Here","args":[{"Int":"42"}]}},{"Variant":{"type":"main.rl::Choice","tag":"Absent","args":[]}}]})
    );
    assert_eq!(
        values[1],
        json!({"Record":{"type":null,"fields":{"inner":{"Text":"ok"}}}})
    );
}

#[test]
fn output_effects_and_representation_cycles_are_rejected() {
    for expr in ["self", "[self]", "{ nested: self }", "{ () => 1 }"] {
        invalid(
            &format!(
                "type A = {{ x:Int }}\nextension fn encode(self:A) {{ {expr} }}\npart 1=A{{x:0}}"
            ),
            "type",
        );
    }
    invalid("type A = A1\ntype B = B1\nextension fn encode(self:A){B1}\nextension fn encode(self:B){A1}\npart 1=A1","type");
    invalid("type Token = opaque {n:Int}\npart 1=[Token{n:1}]", "type");
    invalid("type Token = opaque {n:Int}\nlocal extension fn encode(self:Token){self.n}\npart 1=Token{n:1}", "type");
    invalid("type Token = opaque {n:Int}\nextension fn encode(var self:Token){self.n}\npart 1=Token{n:1}", "type");
    invalid(
        "var n=0\ntype A=One\nextension fn encode(self:A){n+=1;n}\npart 1=[One]",
        "effect",
    );
    invalid(
        "type A=One\nextension fn encode(self:A){#resource(\"secret\")}\npart 1=One",
        "effect",
    );
    invalid(
        "type A=One\nextension fn display(self:A){42}\npart 1=\"\\(One)\"",
        "type",
    );
    invalid(
        "type A=One\nextension fn debug(self:A){#resource(\"secret\")}\npart 1=\"\\(debug: One)\"",
        "effect",
    );
    invalid(r#"part 1 = "\({ x => x })""#, "type");
}

#[test]
fn explicit_output_concepts_and_generic_display_dispatch() {
    let values = run(r#"
type Token = opaque { n:Int }
extension fn encode(self:Token){self.n}
extension fn display(self:Token){ "item \(self.n)" }
extension fn debug(self:Token){ "Token(\(self.n))" }
fn as_text(x:Display){ "\(x)" }
fn details(x:Debug){ x.debug() }
fn representation(x:Encode){ x.encode() }
let item = Token { n: 42 }
part 1 = (as_text(item),details(item),representation(item))
part 2 = (as_text(8),details("ok"),representation(true))
part 3 = (encode(item), display(item), debug(item))
"#);
    assert_eq!(
        values[0],
        json!({"Tuple":[{"Text":"item 42"},{"Text":"Token(42)"},{"Int":"42"}]})
    );
    assert_eq!(
        values[2],
        json!({"Tuple":[{"Int":"42"},{"Text":"item 42"},{"Text":"Token(42)"}]})
    );
    assert_eq!(
        values[1],
        json!({"Tuple":[{"Text":"8"},{"Text":"\"ok\""},{"Bool":true}]})
    );
}

#[test]
fn debugger_never_executes_a_projection_or_reveals_opaque_fields() {
    let p = compile(
        r#"type Vault = opaque { secret:Int }
extension fn encode(self:Vault) { 1 div 0 }
extension fn display(self:Vault) { fail("display ran") }
extension fn debug(self:Vault) { fail("debug ran") }
let vault=Vault {secret:123456}
let nested=[vault]
part 1=7"#,
    )
    .unwrap();
    let out = eval::debug::run(
        &p,
        &Files::new(),
        serde_json::from_value(json!({"after":2})).unwrap(),
    )
    .unwrap();
    let locals = out["paused"]["locals"].to_string();
    assert!(
        locals.contains("<Vault>") && !locals.contains("123456"),
        "{locals}"
    );
    eval::run_observed(
        &p,
        &|_| None,
        Some(&|_, env| {
            assert!(!json!(env.inspect()).to_string().contains("123456"));
        }),
    )
    .unwrap();
}

#[test]
fn interpolation_evaluates_once_in_order_with_balanced_nested_syntax() {
    let values = run(r#"
var n=0
fn tick(){ n+=1; n }
part 1="🦀 \(tick()) \(tick()) \("inner \(n)") \\(literal)"
part 2=([4, 5].map { "v=\($0)" },n)
part 3="\([1,2].map { x => x + 1 }) \(debug: "x")"
"#);
    assert_eq!(values[0], json!({"Text":"🦀 1 2 inner 2 \\(literal)"}));
    assert_eq!(
        values[1],
        json!({"Tuple":[{"List":[{"Text":"v=4"},{"Text":"v=5"}]},{"Int":"2"}]})
    );
    assert_eq!(values[2], json!({"Text":"[2, 3] \"x\""}));
    for source in [
        r#"part 1="\()""#,
        r#"part 1="\(1""#,
        r#"part 1="\(1)"#,
        r#"part 1=#resource("\(1)")"#,
    ] {
        invalid(source, "syntax");
    }
}

#[test]
fn output_bounds_validate_values_even_when_the_parameter_is_unused() {
    invalid(
        "fn ignore(x:Encode){0}\npart 1=ignore({ () => 42 })",
        "type",
    );
    invalid(
        "type Token=opaque {n:Int}\nfn ignore(x:Display){0}\npart 1=ignore(Token{n:2})",
        "type",
    );
    invalid(
        "var n=0\ntype T=One\nextension fn encode(self:T){n+=1;n}\npart 1=One.encode()",
        "effect",
    );
}

#[test]
fn reentering_a_formatter_fails_at_the_interpolation() {
    let p = compile(
        r#"type A = One
extension fn display(self:A) { "\(self)" }
part 1 = "\(One)""#,
    )
    .unwrap();
    let e = eval::run(&p, &Files::new()).unwrap_err();
    assert_eq!((e.phase, e.code), ("run", "requirement"));
}

#[test]
fn debugger_samples_large_text_and_collections_without_expanding_bindings() {
    let mut source =
        String::from("let text_value = #resource(\"data.txt\")\nlet items = [1, 2, 3, 4, 5, 6]\n");
    for n in 0..70 {
        source += &format!("let item{n} = {n}\n");
    }
    source += "part 1 = 0";
    let p = compile(&source).unwrap();
    let resources = Files::from([("data.txt".into(), "🐈".repeat(8192))]);
    let stop = |after| {
        eval::debug::run(
            &p,
            &resources,
            serde_json::from_value(json!({"after":after})).unwrap(),
        )
        .unwrap()
    };
    let early = stop(2);
    let locals = early["paused"]["locals"].as_array().unwrap();
    assert_eq!(locals.len(), 2);
    assert!(locals
        .iter()
        .any(|item| item["value"] == format!("\"{}…\"", "🐈".repeat(80))));
    assert!(locals
        .iter()
        .any(|item| item["value"] == "[1, 2, 3, 4, … +2]"));
    let late = stop(72);
    assert_eq!(late["paused"]["locals"].as_array().unwrap().len(), 64);
}

#[test]
fn print_uses_display_and_preserves_output_before_failure() {
    let program = compile(
        r#"type Marker = Mark
extension fn display(self:Marker) { "📍" }
print(Mark)
part 1 = print("next")"#,
    )
    .unwrap();
    let report = eval::run(&program, &Files::new()).unwrap();
    assert_eq!(report["printed"], json!(["📍", "next"]));
    assert_eq!(report["parts"][0]["value"], json!({"Unit":null}));

    let program = compile("print(42)\nfail(\"stop\")").unwrap();
    let fault = eval::run(&program, &Files::new()).unwrap_err();
    assert_eq!(fault.printed, ["42"]);
    let lines = std::cell::RefCell::new(Vec::new());
    let fault = eval::run_with_output(&program, &|_| None, &|line| {
        lines.borrow_mut().push(line.to_owned())
    })
    .unwrap_err();
    assert_eq!(lines.into_inner(), ["42"]);
    assert!(fault.printed.is_empty());

    invalid("fn emit(x) { print(x) }\ntype A=One\nextension fn display(self:A){emit(1); \"one\"}\nprint(One)", "effect");
}
