//! Run with cargo run --release -p ravel-engine --example measure
//! Times whole runs of checked programs, including setup and result encoding.
//! Each sample uses a fresh runtime. The compiler is timed separately.
use ravel_engine::{compile_bundle, eval, standard_library, Files};
use serde_json::json;
use std::{hint::black_box, time::Instant};

fn measure<T>(name: &str, mut f: impl FnMut() -> T) {
    let mut samples = [0.; 5];
    drop(black_box(f()));
    for sample in &mut samples {
        let start = Instant::now();
        drop(black_box(f()));
        *sample = start.elapsed().as_secs_f64() * 1000.;
    }
    samples.sort_by(f64::total_cmp);
    println!("{name:20} {:10.3} ms", samples[2]);
}

fn main() {
    let lib = standard_library();
    let compile = |src: &str| {
        let files = Files::from([("main.rl".into(), src.into())]);
        compile_bundle("main.rl", &files, &lib).unwrap()
    };
    let sum = "part 1 = sum i for i in 0..10000";
    measure("compile", || compile(sum));
    let declarations = (0..2000)
        .map(|i| format!("let x{i} = {i}\n"))
        .collect::<String>();
    measure("compile 2k bindings", || compile(&declarations));
    let types = (0..500)
        .map(|i| format!("type Row{i}<T> = {{ item:T }}\ntype Alias{i}<T> = alias Row{i}<T>\n"))
        .collect::<String>();
    measure("compile 1k types", || compile(&types));
    // A linearly sized type graph with two references to each earlier level.
    let mut graph = String::from("type Row0 = { n:Int }\n");
    for i in 1..=20 {
        let prev = i - 1;
        graph.push_str(&format!("type Row{i} = {{ a:Row{prev}, b:Row{prev} }}\n"));
        if i == 16 || i == 20 {
            let source = format!("{graph}fn equal(_ x:Row{i}) {{ x == x }}");
            measure(&format!("compile shared {i}"), || compile(&source));
        }
    }
    let run = |name: &str, source: &str, input: String, expected: i64| {
        let program = compile(source);
        let resources = Files::from([("input".into(), input)]);
        let expected = json!({"Int":expected.to_string()});
        measure(name, || {
            let out = eval::run(&program, &resources).unwrap();
            assert_eq!(out["parts"][0]["value"], expected);
            out
        });
    };
    run("startup", "part 1 = 1", String::new(), 1);
    let method = r#"type Acc = { n:Int }
extension fn add(self:Acc, x:Int, scale:Int=2) { self.n + x*scale }
fn via(_ a,_ x) { a.add(scale:2, x:x) }
let a = Acc { n:1 }
let saved = a.add"#;
    for (name, call) in [
        ("direct method", "a.add(i,2)"),
        ("named method", "a.add(scale:2,x:i)"),
        ("default method", "a.add(i)"),
        ("bound method", "saved(i,2)"),
        ("witness method", "via(a,i)"),
    ] {
        run(
            name,
            &format!("{method}\npart 1 = sum {call} for i in 0..3000"),
            String::new(),
            9_000_000,
        );
    }
    run(
        "escaping closures",
        "let fs = collect { for i in 0..1500 { yield { x => i + x } } }\npart 1 = sum f(1) for f in fs",
        String::new(),
        1_125_750,
    );
    let locals = (0..128)
        .map(|i| format!("let v{i} = {i}\n"))
        .collect::<String>();
    let shared = format!(
        r#"fn many() {{
{locals}
collect {{ for i in 0..1000 {{ yield {{ x => i + x + v0 + v127 }} }} }}
}}
part 1 = sum f(1) for f in many()"#
    );
    run("wide outer scope", &shared, String::new(), 627_500);
    let cases = (0..64)
        .map(|i| format!("if x == {i} {{ return base + {i} }}\n"))
        .collect::<String>();
    let factory = format!(
        r#"fn make(_ base:Int) {{ {{ x => {cases} base + x }} }}
part 1 = sum make(i)(1) for i in 0..1500"#
    );
    run("closure factory", &factory, String::new(), 1_125_750);
    run("range sum", sum, String::new(), 49995000);
    run(
        "set insert",
        "var s:Set<Int> = set([])\nfor i in 0..2000 { s.add(i) }\npart 1=s.len()",
        String::new(),
        2000,
    );
    run(
        "array push",
        "var a:Array<Int> = []\nfor i in 0..2000 { a.push(i) }\npart 1=a.len()",
        String::new(),
        2000,
    );
    run(
        "parse lines",
        r#"part 1 = sum(#resource("input").parse { lines { int } })"#,
        "123\n".repeat(2000),
        246000,
    );
    let text = "aβ🦀z".repeat(250_000);
    for (name, condition) in [
        ("scalar index", "s[i] == '🦀'"),
        ("scalar slice", r#"s.slice(i..(i+1)) == "🦀""#),
        ("scalar length", "s.len() == 1000000"),
    ] {
        let src = format!(
            r#"let s = #resource("input")
var i = 2
var n = 0
while i < 1000000 {{
    if {condition} {{ n += 1 }}
    i += 500
}}
part 1 = n"#
        );
        run(name, &src, text.clone(), 2000);
    }
    run(
        "parse chars + len",
        r#"part 1 = #resource("input").parse { chars }.len()"#,
        text,
        1000000,
    );
    run(
        "list prefix",
        r#"let xs = #resource("input").parse { chars }
var n = 0
while n < 2000 {
    expect [head, .._] = xs
    if head != 'a' { fail("wrong element") }
    n += 1
}
part 1 = n"#,
        "a".repeat(30000),
        2000,
    );
    let observed = compile(&format!(
        "{}var n = 0\nwhile n < 5000 {{ n += 1 }}\npart 1 = n",
        "// λ\n".repeat(10000)
    ));
    measure("observe statements", || {
        let out = eval::run_observed(
            &observed,
            &|_| None,
            Some(&|span, _| {
                black_box(span);
            }),
        )
        .unwrap();
        assert_eq!(out["parts"][0]["value"], json!({"Int":"5000"}));
        out
    });
}
