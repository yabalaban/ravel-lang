//! Construction and field visibility follow the declaring module, including
//! generic accessors that are instantiated in a different module.
use ravel_engine::{compile_bundle, eval, Files, PRELUDE_PATH};
use serde_json::json;

const OWNER: &str = r#"
export type Vault = opaque { secret: Int, view: Int }
export fn create(_ secret:Int) { Vault { secret:secret,view:100 } }
export extension fn view(self:Vault) { self.secret + 1 }
export fn read(_ record) { record.secret }
"#;
fn files(src: &str) -> Files {
    Files::from([
        ("main.rl".into(), src.into()),
        ("vault.rl".into(), OWNER.into()),
    ])
}
fn library() -> Files {
    Files::from([(PRELUDE_PATH.into(), String::new())])
}

#[test]
fn outside_code_calls_methods_even_when_a_private_field_has_the_same_name() {
    let src = r#"import { Vault, create, read } from "./vault.rl"
let v = create(4)
let bound = v.view
part 1 = (v.view(),bound(),read(v))
"#;
    let p = compile_bundle("main.rl", &files(src), &library()).unwrap();
    assert_eq!(
        eval::run(&p, &Files::new()).unwrap()["parts"][0]["value"],
        json!({"Tuple":[{"Int":"5"},{"Int":"5"},{"Int":"4"}]})
    );
}

#[test]
fn other_modules_cannot_build_read_write_or_destructure_a_private_record() {
    for access in [
        "part 1 = Vault {secret:10,view:0}",
        "part 1 = v.secret",
        "v.secret = 3",
        "let {secret} = v",
        "fn expose(_ x) {x.secret}\npart 1 = expose(v)",
    ] {
        let src =
            format!("import {{ Vault, create }} from \"./vault.rl\"\nvar v = create(4)\n{access}");
        let err = compile_bundle("main.rl", &files(&src), &library()).unwrap_err();
        assert_eq!(
            (err.phase, err.code),
            ("compile", "type"),
            "{access}: {err:?}"
        );
    }
}

#[test]
fn an_external_generic_does_not_gain_access_when_called_by_the_owner() {
    let mut files = files("import {leak} from \"./vault.rl\"\npart 1 = leak()");
    files.insert(
        "outside.rl".into(),
        "export fn expose(_ value) {value.secret}".into(),
    );
    files.insert("vault.rl".into(),format!("import {{expose}} from \"./outside.rl\"\n{OWNER}\nexport fn leak() {{ expose(create(8)) }}"));
    let err = compile_bundle("main.rl", &files, &library()).unwrap_err();
    assert_eq!((err.phase, err.code), ("compile", "type"), "{err:?}");
}

#[test]
fn importing_a_constraint_does_not_import_access_to_private_callable_fields() {
    let owner = r#"
export type Token = opaque { reveal: fn() -> Int }
export constraint Readable { reveal() -> Int }
export fn create() { Token { reveal: () => 3 } }
"#;
    let client = r#"import { Readable, create } from "./vault.rl"
fn access(_ value: Readable) { value.reveal() }
part 1 = access(create())"#;
    let mut project = files(client);
    project.insert("vault.rl".into(), owner.into());
    let error = compile_bundle("main.rl", &project, &library()).unwrap_err();
    assert_eq!(error.code, "type", "{error:?}");
    assert!(error.message.contains("reveal"), "{error:?}");
}
