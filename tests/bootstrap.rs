use ravel_lang::{compile, PRELUDE};
use serde_json::json;
#[test]
fn fixture() {
    let p = compile(
        "main.rl",
        include_str!("../examples/integers/main.rl"),
        PRELUDE,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(p).unwrap(),
        json!({"parts":[
        {"label":"1","value":{"Int":"9223372036854775808"}},
        {"label":"2","value":{"Int":"-18446744073709551616"}}]})
    );
}
#[test]
fn precedence_and_prelude() {
    let p = compile(
        "main.rl",
        "part 1 = (u + 2)*3 - 2*4 - 1",
        "local let x = 3\nlet u = x + 1",
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(p).unwrap()["parts"][0]["value"]["Int"],
        "9"
    );
    assert!(compile("main.rl", "part 1 = x", "local let x = 2").is_err());
}
#[test]
fn diagnostics() {
    let err = compile("input.rl", "// 🐈\r\npart 1 = absent", PRELUDE).unwrap_err();
    assert_eq!(
        (err.code, err.source.start, err.source.end),
        ("type", [2, 10], [2, 16])
    );
    for invalid in [
        "let x = 1; let x = 2",
        "part 01 = 1; part 1 = 2",
        "part 0 = 1",
        "part 1 = 2_",
        "part 1 = (1+2",
    ] {
        assert!(compile("main.rl", invalid, PRELUDE).is_err(), "{invalid}");
    }
}
