//! Deterministic generators and independent oracles for historical regressions.
//! Keep the bounds small enough for normal cargo test runs. Each assertion
//! reports either a complete source program or the generating case.
use ravel_engine::{
    canonical, compile_bundle, compile_with, eval, standard_library, Diagnostic, Files, Program,
    PRELUDE_PATH,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn compile(src: &str, lib: &Files) -> Result<Program, Diagnostic> {
    compile_bundle(
        "main.rl",
        &Files::from([("main.rl".into(), src.into())]),
        lib,
    )
}

fn check(src: &str, lib: &Files) -> Program {
    compile(src, lib).unwrap_or_else(|e| panic!("{src}\n{e:?}"))
}

fn values(p: &Program, inputs: &Files) -> Vec<Value> {
    let result = eval::run(p, inputs).unwrap_or_else(|e| panic!("{}\n{e:?}", p.sources["main.rl"]));
    result["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["value"].clone())
        .collect()
}

fn int(n: impl ToString) -> Value {
    json!({"Int": n.to_string()})
}

fn core() -> Files {
    Files::from([(PRELUDE_PATH.into(), String::new())])
}

#[test]
fn canonicalization_is_a_projection_and_cannot_hide_a_drive_prefix() {
    let alphabet = ["", ".", "..", "a", "é", "a:b", "x\\y", "\0", "data.rl"];
    for mut n in 0..alphabet.len().pow(4) {
        let path = (0..4)
            .map(|_| {
                let part = alphabet[n % alphabet.len()];
                n /= alphabet.len();
                part
            })
            .collect::<Vec<_>>()
            .join("/");
        if let Ok(normal) = canonical(&path) {
            assert!(
                !normal.split('/').any(|p| matches!(p, "" | "." | "..")),
                "{path:?}"
            );
            assert_ne!(normal.as_bytes().get(1), Some(&b':'), "{path:?}");
            assert_eq!(canonical(&normal).as_ref(), Ok(&normal), "{path:?}");
        }
    }
}

#[test]
fn all_three_module_import_graphs_agree_with_transitive_closure() {
    // Include self edges, unreachable components, shared dependencies and canonical aliases.
    for edges in 0..512 {
        let mut files = core();
        let mut reach = [[false; 3]; 3];
        for (i, row) in reach.iter_mut().enumerate() {
            let mut source = String::new();
            for (j, edge) in row.iter_mut().enumerate() {
                *edge = edges & (1 << (i * 3 + j)) != 0;
                if *edge {
                    source += &format!("import {{v{j}}} from \"./sub/../{j}.rl\"\n");
                }
            }
            source += &format!("export let v{i} = {i}");
            files.insert(format!("{i}.rl"), source);
        }
        for k in 0..3 {
            for i in 0..3 {
                for j in 0..3 {
                    reach[i][j] |= reach[i][k] && reach[k][j];
                }
            }
        }
        let mut loaded = BTreeSet::new();
        let result = compile_with("0.rl", |path| {
            assert!(
                loaded.insert(path.to_owned()),
                "duplicate {path}, edges={edges}"
            );
            Ok(files[path].clone())
        });
        if (0..3).any(|i| reach[0][i] && reach[i][i]) {
            let e = result.unwrap_err();
            assert!(
                e.code == "module" && e.message.contains("cycle"),
                "{edges}: {e:?}"
            );
            continue;
        }
        let p = result.unwrap();
        let pos = |i| p.order.iter().position(|path| path == &format!("{i}.rl"));
        assert_eq!(p.order.len(), loaded.len());
        assert_eq!(p.order[0], PRELUDE_PATH);
        for i in 0..3 {
            assert_eq!(pos(i).is_some(), i == 0 || reach[0][i], "{edges}");
            for j in 0..3 {
                if pos(i).is_some() && reach[i][j] {
                    assert!(pos(j).unwrap() < pos(i).unwrap(), "{edges}");
                }
            }
        }
        assert!(values(&p, &Files::new()).is_empty());
    }
}

#[test]
fn all_bool_pair_pattern_subsets_agree_with_the_truth_table() {
    let mut lib = core();
    for file in ["std/core/fragments.rl", "std/core/match.rl"] {
        lib.insert(file.into(), standard_library().remove(file).unwrap());
    }
    lib.insert(
        PRELUDE_PATH.into(),
        r#"export import { match } from "std/core/match.rl""#.into(),
    );
    let choices = ["false", "true", "_"];
    for mask in 1..512 {
        let rows: Vec<_> = (0..9).filter(|i| mask & (1 << i) != 0).collect();
        let mut src = "fn f(x) { match x { ".to_owned();
        for &i in &rows {
            src += &format!("({}, {}) => {i}; ", choices[i / 3], choices[i % 3]);
        }
        src += "} }\n";
        let mut expected = Vec::new();
        for (a, b) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            src += &format!(
                "part {} = f(({},{}))\n",
                a * 2 + b + 1,
                choices[a],
                choices[b]
            );
            if let Some(row) = rows
                .iter()
                .find(|&&i| (i / 3 == 2 || i / 3 == a) && (i % 3 == 2 || i % 3 == b))
            {
                expected.push(int(row));
            }
        }
        match compile(&src, &lib) {
            Ok(p) => {
                assert_eq!(expected.len(), 4, "{src}");
                assert_eq!(values(&p, &Files::new()), expected, "{src}");
            }
            Err(e) => assert!(
                expected.len() < 4 && e.code == "type" && e.message.contains("non-exhaustive"),
                "{src}\n{e:?}"
            ),
        }
    }
}

#[test]
fn every_argument_permutation_preserves_source_effects_defaults_and_slot_order() {
    let lib = core();
    for perm in ["abc", "acb", "bac", "bca", "cab", "cba"] {
        for mask in [1, 3, 5, 7] {
            let names: Vec<_> = perm
                .bytes()
                .filter(|n| mask & (1 << (n - b'a')) != 0)
                .collect();
            let args = names
                .iter()
                .map(|&n| format!("{}:tick({})", n as char, n - b'a' + 1))
                .collect::<Vec<_>>()
                .join(",");
            for style in ["named", "record", "witness"] {
                let mut src = String::from("var log = 0\nfn tick(x) { log = log*10+x; x }\n");
                let body = "a*100 + b*10 + c";
                let call = match style {
                    "witness" => {
                        src += &format!("type Box = {{v:Int}}\nextension fn pack(self:Box,a:Int,b:Int=tick(8),c:Int=tick(9)) {{ {body} }}\nfn use(_ x) {{ x.pack({args}) }}\n");
                        "use(Box{v:0})".to_owned()
                    }
                    _ => {
                        src +=
                            &format!("fn pack(a:Int,b:Int=tick(8),c:Int=tick(9)) {{ {body} }}\n");
                        if style == "record" {
                            format!("pack(..{{{args},extra:tick(4)}})")
                        } else {
                            format!("pack({args})")
                        }
                    }
                };
                src += &format!("part 1 = {call}\npart 2 = {call}\npart 3 = log");
                let result = int(100
                    + if mask & 2 != 0 { 20 } else { 80 }
                    + if mask & 4 != 0 { 3 } else { 9 });
                let mut trace: String =
                    names.iter().map(|&n| char::from(n - b'a' + b'1')).collect();
                if style == "record" {
                    trace.push('4');
                }
                let expected = vec![result.clone(), result, int(format!("89{trace}{trace}"))];
                let p = check(&src, &lib);
                assert_eq!(values(&p, &Files::new()), expected, "{src}");
                let roundtrip = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
                assert_eq!(values(&roundtrip, &Files::new()), expected, "{src}");
            }
        }
    }
}

#[test]
fn tuple_projection_and_extra_only_spreads_do_not_skip_or_duplicate_calls() {
    for arity in 0..=8 {
        let names = (0..arity).map(|i| format!("x{i}")).collect::<Vec<_>>();
        let params = names.join(",");
        let args = vec!["next()"; arity].join(",");
        let result = if arity == 0 {
            "0".to_owned()
        } else {
            names.join("+")
        };
        for extras in 1..=4 {
            let fields = (0..extras)
                .map(|i| format!("unused{i}:next()"))
                .collect::<Vec<_>>()
                .join(",");
            let prefix = match arity {
                0 => String::new(),
                1 => "next(),".into(),
                _ => format!("..({args}),"),
            };
            let src = format!("var i=0\nfn next() {{ i+=1; i }}\nfn f({params}) {{ {result} }}\npart 1 = f({prefix}..{{{fields}}})\npart 2 = i");
            assert_eq!(
                values(&check(&src, &core()), &Files::new()),
                [int(arity * (arity + 1) / 2), int(arity + extras)],
                "{src}"
            );
        }
    }
}

#[test]
fn uninitialized_patterns_shadow_all_builtin_terms_even_inside_alternatives() {
    let lib = standard_library();
    for (name, input) in [
        ("int", "1"),
        ("rest", "a"),
        ("chars", "β"),
        ("ident", "a"),
        ("hspace", " "),
    ] {
        let declaration = format!(r#"let {name} = pattern {{ "{input}" => true; }}"#);
        let driver = format!(r#"let p = pattern {{ {name}; "{input}" => false; }}"#);
        let read = format!(r#"let result: Bool = "{input}".parse {{ p }}"#);
        for early in [false, true] {
            let src = if early {
                format!("{driver}\n{read}\n{declaration}\npart 1=result")
            } else {
                format!("{driver}\n{declaration}\n{read}\npart 1=result")
            };
            let p = check(&src, &lib);
            if early {
                let e = eval::run(&p, &Files::new()).unwrap_err();
                assert!(
                    e.code == "requirement"
                        && e.message.contains(&format!("{name} is uninitialized")),
                    "{src}\n{e:?}"
                );
            } else {
                assert_eq!(values(&p, &Files::new()), [json!({"Bool":true})], "{src}");
            }
        }
    }
}

#[test]
fn neither_branch_order_nor_mutable_storage_can_hide_a_returning_function() {
    let lib = standard_library();
    for (value, good, bad, expected) in [
        ("31", "Int", "Bool", int(31)),
        ("true", "Bool", "Int", json!({"Bool":true})),
        ("'β'", "Char", "Bool", json!({"Char":"β"})),
    ] {
        let returns = format!("{{ x => {value} }}");
        for joined in [
            format!("if false {{ fail }} else {{ {returns} }}"),
            format!("if true {{ {returns} }} else {{ fail }}"),
            format!("match false {{ true => fail; false => {returns}; }}"),
            format!("match true {{ true => {returns}; false => fail; }}"),
        ] {
            let src = format!("let f = {joined}\nlet result: {good} = f(\"x\")\npart 1 = result");
            assert_eq!(
                values(&check(&src, &lib), &Files::new()),
                [expected.clone()],
                "{src}"
            );
            let invalid = src.replace(&format!(": {good}"), &format!(": {bad}"));
            assert_eq!(
                compile(&invalid, &lib).unwrap_err().code,
                "type",
                "{invalid}"
            );
        }
        for (slot, target) in [("fail", "f"), ("[fail]", "f[0]"), ("{call:fail}", "f.call")] {
            let src = format!("var f = {slot}\n{target} = {returns}");
            assert_eq!(compile(&src, &lib).unwrap_err().code, "type", "{src}");
        }
    }
}

#[test]
fn hoisted_local_functions_capture_at_declaration_across_forward_aliases() {
    for depth in 0..=5 {
        for shadow in [false, true] {
            let mut src = "let x = 1\nfn outer() {\nlet h0 = f\n".to_owned();
            for d in 0..depth {
                src += &format!("let h{} = h{d}\n", d + 1);
            }
            if shadow {
                src += "let x = true\n";
            }
            src += "fn f() { x }\n";
            if !shadow {
                src += "let x = true\n";
            }
            src += &format!("h{depth}()\n}}\n");
            let bad = if shadow { "Int" } else { "Bool" };
            let expected = if shadow { json!({"Bool":true}) } else { int(1) };
            assert_eq!(
                values(
                    &check(&format!("{src}part 1=outer()"), &core()),
                    &Files::new()
                ),
                [expected],
                "{src}"
            );
            assert_eq!(
                compile(&format!("{src}let bad:{bad}=outer()"), &core())
                    .unwrap_err()
                    .code,
                "type",
                "{src}"
            );
        }
    }
}

#[test]
fn forwarding_a_concept_preserves_private_field_visibility_at_each_use() {
    for depth in 0..=3 {
        for private_bool in [false, true] {
            let (ty, value) = if private_bool {
                ("Bool", "true")
            } else {
                ("Int", "7")
            };
            let util = format!(
                "export type Box = opaque {{ read: fn(Int) -> {ty} }}
export fn box() {{ Box {{ read: {{ x => {value} }} }} }}
export extension fn read(self: Box, _ x: Int) {{ 42 }}
export concept Reader {{ read(Int) -> Int }}
export fn inspect(_ x: Reader) {{ x.read(1) }}"
            );
            let mut main = "import { Reader, inspect, Box, box } from \"util.rl\"\n".to_owned();
            let mut previous = "inspect".to_owned();
            for i in 0..=depth {
                main += &format!("fn relay{i}(_ x: Reader) {{ {previous}(x) }}\n");
                previous = format!("relay{i}");
            }
            main += &format!("part 1 = box().read(1)\npart 2 = {previous}(box())");
            let files = Files::from([("util.rl".into(), util), ("main.rl".into(), main)]);
            let result = compile_bundle("main.rl", &files, &core());
            if private_bool {
                assert_eq!(result.unwrap_err().code, "type", "{files:?}");
            } else {
                assert_eq!(
                    values(&result.unwrap(), &Files::new()),
                    [int(42), int(7)],
                    "{files:?}"
                );
            }
        }
    }
}

#[test]
fn reordered_witness_arguments_check_the_effect_of_the_invoked_callback() {
    for reverse in [false, true] {
        for used in ["clean", "dirty"] {
            for unused in ["clean", "dirty"] {
                let args = if reverse {
                    "ignored:b, run:a"
                } else {
                    "run:a, ignored:b"
                };
                let src = format!(
                    "type Runner = {{value:Int}}
extension fn visit(self:Runner,run:fn(Int)->Int,ignored:fn(Int)->Int) {{ run(self.value) }}
fn use(_ r,_ a,_ b) {{ r.visit({args}) }}
var count=0
let dirty = {{ x => count+=1; x }}
let clean = {{ x => x+1 }}
let p = pattern {{ int => use(Runner{{value:2}}, {used}, {unused}); }}
part 1 = \"1\".parse {{ p }}
part 2 = count"
                );
                let result = compile(&src, &standard_library());
                if used == "dirty" {
                    assert_eq!(result.unwrap_err().code, "effect", "{src}");
                } else {
                    assert_eq!(
                        values(&result.unwrap(), &Files::new()),
                        [int(3), int(0)],
                        "{src}"
                    );
                }
            }
        }
    }
}

#[test]
fn active_patterns_keep_their_private_cells_monomorphic_under_destructuring() {
    let lib = standard_library();
    for depth in 0..=4 {
        let mut pat = "factory(f)".to_owned();
        let mut subject = "0".to_owned();
        for _ in 0..depth {
            pat = format!("(_, {pat})");
            subject = format!("(0, {subject})");
        }
        let setup = format!(
            "fn make() {{
    var cell = None
    {{ x => let old=cell; cell=Some(x); old }}
}}
let factory=match {{ _ => make(); }}
expect ({pat},id)=({subject},{{ x => x }})
let first=f(5)
part 1=(id(true),id(1))"
        );
        for (value, ty, allowed) in [
            ("6", "Int", true),
            ("true", "Bool", false),
            ("'x'", "Char", false),
        ] {
            let src = format!("{setup}\nlet second:Option<{ty}>=f({value})");
            let result = compile(&src, &lib);
            if allowed {
                result.unwrap();
            } else {
                let e = result.unwrap_err();
                assert!(
                    e.code == "type" && e.message.contains(ty) && e.message.contains("Int"),
                    "{src}\n{e:?}"
                );
            }
        }
    }
}

#[test]
fn constructor_arity_is_checked_even_for_a_constructor_valued_subject() {
    let mut lib = standard_library();
    lib.insert(
        PRELUDE_PATH.into(),
        r#"export import {match} from "std/core/match.rl""#.into(),
    );
    for arity in 1..=5 {
        let declaration = vec!["Int"; arity].join(",");
        let payload = vec!["0"; arity].join(",");
        for n in 0..=6 {
            let pat = vec!["_"; n].join(",");
            for value in ["A".to_owned(), format!("A({payload})")] {
                let src=format!("type V=A({declaration}) | B\npart 1=match {value} {{ A({pat}) => 1; _ => 0; }}");
                let p = compile(&src, &lib);
                if n == arity && value != "A" {
                    assert_eq!(values(&p.unwrap(), &Files::new()), [int(1)]);
                } else {
                    let e = p.unwrap_err();
                    assert!(
                        e.code == "type" && (n == arity || e.message.contains("pattern arguments")),
                        "{src}\n{e:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn syntax_projection_keeps_caller_control_and_evaluates_each_capture_once() {
    let lib = standard_library();
    for count in 0..=6 {
        let quoted = "\"use\" ".repeat(count);
        let prefix = "use ".repeat(count);
        let rows = "next();".repeat(count);
        let src = format!(
            r#"
syntax choose [expr] {{ {quoted} arms=match_arms => arms; }}
fn choose(x:Int, f:fn(Int)->Int) {{ f(x) }}
fn test() {{ choose 8 {{ {prefix} n => {{ return n }}; }}; 0 }}
var counter=0
fn next() {{ counter+=1; counter }}
syntax scale {{ factor=expr ":" xs=many {{ x=expr ";" => x+factor; }} => xs; }}
syntax make {{ => {{ f => f(2) }}; }}
part 1=test()
part 2=choose(2) {{ $0+{count} }}
part 3=make {{}} {{ $0+{count} }}
let scaled:List<Int> = scale {{ next(): {rows} }}
part 4=scaled
part 5=counter
part 6=collect {{
    for x in [1,2,3,4] {{
        choose x {{ {prefix} 2 => {{ continue }}; 4 => {{ break }}; n => {{ yield n }}; }}
    }}
}}"#
        );
        let numbers = (0..count).map(|i| int(i + 3)).collect::<Vec<_>>();
        assert_eq!(
            values(&check(&src, &lib), &Files::new()),
            [
                int(8),
                int(2 + count),
                int(2 + count),
                json!({"List":numbers}),
                int(count + 1),
                json!({"List":[int(1),int(3)]})
            ],
            "{src}"
        );
    }
}

#[test]
fn nested_calls_and_compact_types_do_not_steal_outer_delimiters() {
    let lib = standard_library();
    for depth in 0..=5 {
        let group = |s: &str| format!("{}{}{}", "(".repeat(depth), s, ")".repeat(depth));
        let term = group("sum(xs)");
        let ty = format!("{}Int{}", "List<".repeat(depth + 1), ">".repeat(depth + 1));
        let items = format!("{}3{}", "[".repeat(depth + 1), "]".repeat(depth + 1));
        let index = "[0]".repeat(depth + 1);
        let src = format!(
            r#"syntax bounds {{ lo=expr ".." hi=expr => (lo,hi); }}
part 1=sum {term} for xs in [[1,2],[3,4]]
part 2=bounds {{ if true {{
    var xs:{ty}={items}
    xs{index}
}} else {{ 0 }} .. 5 }}
part 3=5>=3"#
        );
        assert_eq!(
            values(&check(&src, &lib), &Files::new()),
            [
                int(10),
                json!({"Tuple":[int(3),int(5)]}),
                json!({"Bool":true})
            ],
            "{src}"
        );
        for (x, op, y, code) in [
            ("true", "+", "false", "type"),
            ("11", "div", "0", "arithmetic"),
        ] {
            let expr = format!("{} {op} {}", group(x), group(y));
            let src = format!("// 🦀\r\npart 1 = {expr}");
            let err = compile(&src, &core())
                .and_then(|p| eval::run(&p, &Files::new()))
                .unwrap_err();
            assert_eq!(
                (err.code, err.source.start, err.source.end),
                (code, [2, 10], [2, 10 + expr.len()]),
                "{src}"
            );
        }
    }
}

#[test]
fn cached_unicode_access_matches_scalar_vectors_in_both_directions() {
    let lib = standard_library();
    let p = check(
        r#"let t = #resource("s")
let xs = t.parse { chars }
let n = xs.len()
part 1 = collect {
    for i in 0..n {
        let j = n-i-1
        yield (t[i], t[j], t.slice(j..(j+1)), t.slice(i..i), xs[j])
    }
}
part 2 = t.slice(n..n)
part 3 = t.len()
part 4 = collect { for ch in xs { yield ch } }
var copy = xs
copy.push('!')
part 5 = xs
part 6 = copy"#,
        &lib,
    );
    for n in [
        0, 1, 2, 62, 63, 64, 65, 66, 127, 128, 129, 191, 192, 193, 513,
    ] {
        let chars: Vec<_> = "aβ🦀字\u{301}\r\n".chars().cycle().take(n).collect();
        let input = Files::from([("s".into(), chars.iter().collect())]);
        let expected: Vec<_> = chars.iter().zip(chars.iter().rev()).map(|(i,j)|
            json!({"Tuple":[{"Char":i},{"Char":j},{"Text":j.to_string()},{"Text":""},{"Char":j}]})
        ).collect();
        let mut scalars: Vec<_> = chars.iter().map(|ch| json!({"Char":ch})).collect();
        let original = json!({"List":scalars});
        scalars.push(json!({"Char":"!"}));
        assert_eq!(
            values(&p, &input),
            [
                json!({"List":expected}),
                json!({"Text":""}),
                int(n),
                original.clone(),
                original,
                json!({"List":scalars})
            ],
            "length {n}"
        );
    }
}

#[test]
fn derived_unicode_slices_retain_original_source_coordinates() {
    let lib = standard_library();
    for n in [0, 1, 63, 64, 65, 129] {
        let src = format!(
            r#"let t = #resource("s")
let s = t.slice(2..{}).slice({n}..{})
part 1=s.parse {{ "β" int }}"#,
            n + 4,
            n + 2
        );
        let resource = format!("a\n{}β💥", "🦀".repeat(n));
        let e = eval::run(&check(&src, &lib), &Files::from([("s".into(), resource)])).unwrap_err();
        let span = e.data.unwrap().span;
        assert_eq!(
            (e.code, span.path.as_str(), span.start, span.end),
            ("parse", "s", [2, n + 2], [2, n + 3])
        );
    }
}

#[test]
fn list_prefixes_share_only_logical_snapshots_and_skip_only_wildcards() {
    for n in 0..=9 {
        let mut src = format!(
            "var xs:Array<Int>=[{}]\nexpect [..copy]=xs\n",
            (0..n).map(|i| i.to_string()).collect::<Vec<_>>().join(",")
        );
        let mut expected = Vec::new();
        for size in 0..=n + 1 {
            let wild = "_,".repeat(size);
            src += &format!(
                "part {}=if case [{wild}.._]=xs {{ true }} else {{ false }}\n",
                expected.len() + 1
            );
            expected.push(json!({"Bool":size<=n}));
            if size <= n {
                src += &format!("expect [{wild}..tail{size}]=xs\n");
            }
        }
        if n != 0 {
            src += "xs[0]=999\n";
        }
        for (i, name) in
            std::iter::once((0, "copy".to_owned())).chain((0..=n).map(|i| (i, format!("tail{i}"))))
        {
            src += &format!("part {}={name}\n", expected.len() + 1);
            expected.push(json!({"List":(i..n).map(int).collect::<Vec<_>>() }));
        }
        assert_eq!(
            values(&check(&src, &core()), &Files::new()),
            expected,
            "{src}"
        );
    }
}

#[test]
fn observed_repeated_statements_preserve_exact_positions_and_event_counts() {
    for n in [0, 1, 2, 20, 127] {
        let src = format!("// 🦀\r\nvar n=0\nwhile n<{n} {{ n+=1 }}\npart 1=n");
        let p = check(&src, &core());
        let events = std::cell::RefCell::new(Vec::new());
        eval::run_observed(
            &p,
            &|_| None,
            Some(&|s, _| events.borrow_mut().push((s.path.clone(), s.start, s.end))),
        )
        .unwrap();
        let events = events.into_inner();
        assert_eq!(events.len(), n + 3);
        let column = 12 + n.to_string().len();
        for (path, start, end) in &events[2..2 + n] {
            assert_eq!(
                (path.as_str(), *start, *end),
                ("main.rl", [3, column], [3, column + 4])
            );
        }
    }
}

#[test]
fn signed_floor_division_reconstructs_dividend_and_matches_divisor_sign() {
    let mut src = String::new();
    let mut pairs = Vec::new();
    for x in -9..=9 {
        for y in (-5..=5).filter(|y| *y != 0) {
            src += &format!("part {}=({x} div {y},{x} % {y})\n", pairs.len() + 1);
            pairs.push((x, y));
        }
    }
    for ((x, y), v) in pairs
        .into_iter()
        .zip(values(&check(&src, &core()), &Files::new()))
    {
        let read = |i: usize| {
            v["Tuple"][i]["Int"]
                .as_str()
                .unwrap()
                .parse::<i32>()
                .unwrap()
        };
        let (q, r) = (read(0), read(1));
        assert_eq!(x, y * q + r, "{x} div {y}");
        assert!(
            r.abs() < y.abs() && (r == 0 || r.signum() == y.signum()),
            "{x} % {y}"
        );
    }
}

#[test]
fn ravel_can_express_chars_and_detach_its_storage_without_losing_the_snapshot() {
    let lib = standard_library();
    let src = r#"import { scalars, from_scalars } from "std/core/text.rl"
let t = #resource("s")
let snapshot = t.parse { chars }
var copy = snapshot
part 1 = snapshot == scalars(t)
part 2 = t.len()
part 3 = t[64]
copy.push('z')
copy[0]='🦀'
let edited = from_scalars(copy)
part 4 = (edited[64], edited.len(), edited.slice(63..65))
part 5 = (t[64], t.len(), t == from_scalars(snapshot), t == edited)"#;
    let p = check(src, &lib);
    for n in [65, 66, 127, 128, 129, 193] {
        let chars: Vec<_> = "abcβλ".chars().cycle().take(n).collect();
        let input = Files::from([("s".into(), chars.iter().collect())]);
        let ch = json!({"Char":chars[64]});
        let slice: String = chars[63..65].iter().collect();
        assert_eq!(
            values(&p, &input),
            [
                json!({"Bool":true}),
                int(n),
                ch.clone(),
                json!({"Tuple":[ch,int(n+1),{"Text":slice}]}),
                json!({"Tuple":[ch,int(n),{"Bool":true},{"Bool":false}]})
            ]
        );
    }
}

#[test]
fn ordered_mutations_match_an_independent_sequence_and_keep_snapshots() {
    let mut src = "var s:Set<Int>=set([])\nvar m:Map<Int,Int>=map()\n".to_owned();
    let mut expected = Vec::new();
    let mut order = Vec::new();
    let mut seed = 0x31u32;
    for i in 0..48 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let key = (seed >> 24) % 7;
        let previous = order.clone();
        src += &format!("let old{i}=s\nlet prev{i}=m\n");
        if seed & 2 == 0 {
            src += &format!("s.add({key})\nm[{key}]={key}\n");
            if !order.contains(&key) {
                order.push(key);
            }
        } else {
            let present = order.contains(&key);
            src += &format!(
                "part {}=(s.remove({key}),m.remove({key}))\n",
                expected.len() + 1
            );
            expected.push(json!({"Tuple":[{"Bool":present},{"Bool":present}]}));
            order.retain(|k| *k != key);
        }
        src += &format!("part {}=(old{i},prev{i},s,m)\n", expected.len() + 1);
        let set = |xs: &[u32]| json!({"List":xs.iter().map(int).collect::<Vec<_>>()});
        let map = |xs: &[u32]| json!({"Map":xs.iter().map(|k|[int(k),int(k)]).collect::<Vec<_>>()});
        expected.push(json!({"Tuple":[set(&previous),map(&previous),set(&order),map(&order)]}));
    }
    assert_eq!(
        values(&check(&src, &standard_library()), &Files::new()),
        expected
    );
}

#[test]
fn only_known_runtime_aliases_can_introduce_a_primitive() {
    for prefix in ["__", "___", "__len_", "__match_", "__cursor_", "__push_"] {
        let mut lib = core();
        lib.insert(
            "std/core/intrinsics.rl".into(),
            format!("export let raw={prefix}unknown"),
        );
        lib.insert(
            "std/core/ops.rl".into(),
            r#"import {raw} from "std/core/intrinsics.rl"
export let verified = 1"#.into(),
        );
        let err = compile(r#"import {verified} from "std/core/ops.rl""#, &lib).unwrap_err();
        assert_eq!(
            (err.code, err.source.path.as_str()),
            ("type", "std/core/intrinsics.rl")
        );
    }
}

#[test]
fn mutable_receiver_reads_require_initialization_even_if_the_call_is_delayed() {
    let lib = standard_library();
    for (action, later, items) in [
        ("a.push", "f(4)", vec![1, 2, 3, 4]),
        ("a.pop_last", "f()", vec![1, 2]),
        ("a.push(4)", "", vec![1, 2, 3, 4]),
        ("a[0] += 3; 0", "", vec![4, 2, 3]),
        ("a[0] = 3; 0", "", vec![3, 2, 3]),
    ] {
        for early in [true, false] {
            let (mut init, mut read) = ("var a = [1,2,3]", "let f = early()");
            if early {
                std::mem::swap(&mut init, &mut read);
            }
            let src = format!("fn early() {{ {action} }}\n{init}\n{read}\n{later}\npart 1 = a");
            let p = check(&src, &lib);
            if early {
                let e = eval::run(&p, &Files::new()).unwrap_err();
                assert!(
                    e.code == "requirement" && e.message.contains("binding a is uninitialized"),
                    "{src}\n{e:?}"
                );
            } else {
                assert_eq!(
                    values(&p, &Files::new()),
                    [json!({"List":items.iter().map(int).collect::<Vec<_>>()})],
                    "{src}"
                );
            }
        }
    }
}

#[test]
fn failed_alternatives_keep_all_and_only_the_furthest_expectations() {
    let lib = standard_library();
    // All branches fail. A repeated branch tests idempotence, and a
    // shorter match must never replace a more informative failure.
    let literals = ["λx", "λ🦀a", "λ🦀b", "λ🦀a"];
    for order in ["012", "021", "102", "120", "201", "210", "3012", "2103"] {
        let rules = order
            .bytes()
            .map(|i| format!("{:?};", literals[(i - b'0') as usize]))
            .collect::<String>();
        let src = format!("let p = pattern {{ {rules} }}\npart 1 = #resource(\"s\").parse {{ p }}");
        let program = check(&src, &lib);
        for input in ["", "λ", "λ🦀", "λ🦀💥"] {
            let err = eval::run(&program, &Files::from([("s".into(), input.into())])).unwrap_err();
            assert_eq!(err.code, "parse", "{src}");
            let data = err.data.unwrap();
            let prefix = input.chars().count().min(2);
            let expected: Vec<_> = literals[..3]
                .iter()
                .filter(|s| s.chars().take(prefix).eq(input.chars().take(prefix)))
                .map(|s| format!("{s:?}"))
                .collect();
            assert_eq!(data.expected, expected, "{src} {input:?}");
            assert_eq!(data.span.start, [1, prefix + 1]);
            assert_eq!(data.span.end, [1, 1 + input.chars().count()]);
        }
    }
}

#[test]
fn extension_slots_follow_the_defining_module_across_reexports_and_fresh_runs() {
    // The two modules export the same method spellings. Each default captures
    // privately initialized state, even when the methods have different slots.
    let mut files = Files::new();
    for (ty, base) in [("A", 10), ("B", 20)] {
        let src = format!(
            r#"export type {ty} = {{ n:Int }}
var count = {base}
fn seed() {{ count += 1; count }}
export extension fn adjust(self:{ty}, x:Int, scale:Int=seed()) {{ self.n+x*scale }}
export extension fn push(self:{ty}, _ x:Int) {{ self.n+x+count }}
export fn count{ty}() {{ count }}"#
        );
        files.insert(format!("{ty}.rl"), src);
        files.insert(
            format!("relay{ty}.rl"),
            format!(r#"export import {{ {ty}, count{ty} }} from "{ty}.rl""#),
        );
    }
    for (left, right) in [("A", "B"), ("B", "A")] {
        for relay in ["", "relay"] {
            let main = format!(
                r#"import {{ {left}, count{left} }} from "{relay}{left}.rl"
import {{ {right}, count{right} }} from "{relay}{right}.rl"
fn apply(_ v) {{ v.adjust(x:2) }}
let a = A {{ n:1 }}
let b = B {{ n:2 }}
let saved = b.adjust
part 1 = a.adjust(x:2)
part 2 = apply(b)
part 3 = apply(a)
part 4 = saved(2,3)
part 5 = a.push(3)
part 6 = b.push(3)
part 7 = countA() + countB()"#
            );
            files.insert("main.rl".into(), main);
            let p = compile_bundle("main.rl", &files, &core()).unwrap();
            let image = serde_json::to_vec(&p).unwrap();
            let loaded = serde_json::from_slice(&image).unwrap();
            for p in [&p, &loaded, &loaded] {
                assert_eq!(
                    values(p, &Files::new()),
                    [23, 44, 23, 8, 15, 26, 32].map(int),
                    "{files:?}"
                );
            }
        }
    }
}

#[test]
fn renamed_storage_wrappers_keep_the_original_place_and_snapshot() {
    for alias in ["append", "renamed"] {
        let lib = Files::from([
            (
                "std/core/intrinsics.rl".into(),
                format!("export let {alias} = __push"),
            ),
            (
                PRELUDE_PATH.into(),
                r#"export import { push } from "./core/ops.rl""#.into(),
            ),
            (
                "std/core/ops.rl".into(),
                format!(
                    r#"import {{ {alias} }} from "std/core/intrinsics.rl"
export extension fn push(var self:Array<Int>, _ v:Int) {{ {alias}(self,v) }}"#
                ),
            ),
        ]);
        for call in ["xs[index()].push(7)", "let push=xs[index()].push\npush(7)"] {
            let src = format!("var i=0\nfn index() {{ i+=1; i-1 }}\nvar xs=[[1]]\nlet snap=xs\n{call}\npart 1=i\npart 2=xs[0]\npart 3=snap[0]");
            assert_eq!(
                values(&check(&src, &lib), &Files::new()),
                [
                    int(1),
                    json!({"List":[int(1),int(7)]}),
                    json!({"List":[int(1)]})
                ],
                "{src}"
            );
        }
    }
}

#[test]
fn record_constructors_keep_module_identity_through_aliases_and_closures() {
    for depth in 0..=4 {
        let mut files = Files::new();
        for (name, ty) in [
            ("left", "Box"),
            ("right", "Box"),
            ("plain", "{ value:Int }"),
        ] {
            let mut src = format!("export type Box = {{ value:Int }}\ntype Alias0 = alias {ty}\n");
            for i in 0..depth {
                src += &format!("type Alias{} = alias Alias{i}\n", i + 1);
            }
            src += &format!("export fn {name}() {{ {{ x => Alias{depth} {{ value:x }} }} }}");
            files.insert(format!("{name}.rl"), src);
        }
        files.insert(
            "main.rl".into(),
            r#"import { left } from "left.rl"
import { right } from "right.rl"
import { plain } from "plain.rl"
part 1 = left()(1)
part 2 = right()(2)
part 3 = plain()(3)"#
                .into(),
        );
        let program = compile_bundle("main.rl", &files, &core()).unwrap();
        let image = serde_json::to_vec(&program).unwrap();
        let loaded = serde_json::from_slice(&image).unwrap();
        for p in [&program, &loaded] {
            let out = values(p, &Files::new());
            for (index, name) in [Some("left.rl::Box"), Some("right.rl::Box"), None]
                .into_iter()
                .enumerate()
            {
                assert_eq!(
                    out[index],
                    json!({"Record":{"type":name, "fields":{"value":int(index+1)}}}),
                    "depth {depth}"
                );
            }
        }
    }
}

#[test]
fn closure_factories_share_code_but_keep_distinct_defaults_and_cells() {
    for (a, b) in [(1, 2), (2, 1), (-5, 7), (0, 3), (8, 8)] {
        let src = format!(
            r#"
fn make(_ seed:Int) {{
    var value = seed
    fn advance(step:Int=seed) {{ value += step; value }}
    fn read() {{ value }}
    ({{ () => advance() }}, {{ () => read() }})
}}
let (stepA, readA) = make({a})
let (stepB, readB) = make({b})
part 1 = (readA(), stepA(), readB(), stepB(), stepA(), readB(), readA())
"#
        );
        let p = check(&src, &core());
        let expected = [a, 2 * a, b, 2 * b, 3 * a, 2 * b, 3 * a].map(int);
        for _ in 0..2 {
            assert_eq!(
                values(&p, &Files::new()),
                vec![json!({"Tuple": expected})],
                "{src}"
            );
        }
    }
}

#[test]
fn repeated_nominal_bodies_still_check_each_represented_argument() {
    for depth in 0..=6 {
        let mut graph = String::from("type Node0<T> = { item:T }\n");
        for i in 1..=depth {
            let prev = i - 1;
            graph += &format!("type Node{i}<T> = {{ left:Node{prev}<T>, right:Node{prev}<T> }}\n");
        }
        for (operation, bad) in [("key", "Array<Int>"), ("eq", "fn(Int) -> Int")] {
            for second in ["Int", bad] {
                for (a, b) in [("Int", second), (second, "Int")] {
                    let pair = format!("(Node{depth}<{a}>, Node{depth}<{b}>)");
                    let use_site = if operation == "key" {
                        format!("type Table = alias OrderedMap<{pair}, Int>")
                    } else {
                        format!("fn equal(_ x:{pair}) {{ x == x }}")
                    };
                    let src = format!("{graph}{use_site}");
                    let result = compile(&src, &core());
                    if second == bad {
                        let err = result.expect_err("invalid represented argument");
                        assert_eq!(err.code, "type", "{src}\n{err:?}");
                        assert!(
                            err.message.contains(if operation == "key" {
                                "hashable"
                            } else {
                                "functions"
                            }),
                            "{src}\n{err:?}"
                        );
                    } else {
                        result.unwrap_or_else(|err| panic!("{src}\n{err:?}"));
                    }
                }
            }
        }
    }
}

#[test]
fn generated_closures_can_share_spans_without_sharing_code() {
    use ravel_engine::ast::S;
    for b in [-3, 0, 4, 8] {
        let mut p = check(&format!("let f = {{ x => x + 1 }}\nlet g = {{ x => x + ({b}) }}\npart 1 = (f(7), g(7), f(7))"), &core());
        for stmt in &mut p.modules.get_mut("main.rl").unwrap().body {
            if let S::Let(_, _, e) = &mut stmt.kind {
                e.generated = true;
                e.span = [0, 1];
            }
        }
        assert_eq!(
            values(&p, &Files::new()),
            vec![json!({"Tuple": [int(8),int(7+b),int(8)]})]
        );
    }
}

#[test]
fn match_and_pattern_factories_keep_each_iterations_capture() {
    let lib = standard_library();
    for n in [1, 2, 7, 32] {
        let src = format!(
            r#"
fn make(_ base:Int) {{
    let select = match {{ 0 => base; _ => base + 1; }}
    let parse = pattern {{ x=int => base + x; }}
    {{ () => select(0) + "3".parse {{ parse }} + select(1) }}
}}
let fs = collect {{ for i in 0..{n} {{ yield make(i) }} }}
part 1 = sum f() for f in fs
"#
        );
        let p = check(&src, &lib);
        let expected = int((0..n).map(|i| 3 * i + 4).sum::<i32>());
        assert_eq!(values(&p, &Files::new()), vec![expected], "{src}");
    }
}

#[test]
fn writable_extensions_execute_the_declared_body_and_its_effects() {
    for (body, expected) in [
        ("append(self, v + 1)", 5),
        ("let w = v + 2; append(self, w)", 6),
        ("append(self, 12 div v)", 3),
    ] {
        for name in ["push", "store"] {
            let mut lib = core();
            lib.insert(
                "std/core/intrinsics.rl".into(),
                "export let append = __push".into(),
            );
            lib.insert(
                PRELUDE_PATH.into(),
                format!(r#"export import {{ {name} }} from "./core/ops.rl""#),
            );
            lib.insert(
                "std/core/ops.rl".into(),
                format!(
                    r#"import {{ append }} from "std/core/intrinsics.rl"
export extension fn {name}(var self: Array<Int>, _ v:Int) {{ {body} }}"#
                ),
            );
            for call in [
                format!("xs.{name}(4)"),
                format!("let put=xs.{name}\nput(4)"),
            ] {
                let src = format!("var xs=[1]\n{call}\npart 1=xs");
                assert_eq!(
                    values(&check(&src, &lib), &Files::new()),
                    [json!({"List":[int(1),int(expected)]})]
                );
            }
            if body.contains("div") {
                let p = check(&format!("var xs=[1]\nxs.{name}(0)"), &lib);
                assert!(eval::run(&p, &Files::new())
                    .unwrap_err()
                    .message
                    .contains("zero"));
            }
        }
    }
}

#[test]
fn mutable_receivers_are_live_across_paths_and_preserve_snapshots() {
    for (init, slot, calls) in [
        ("Box{n:1}", "root", 0),
        ("[Box{n:1}]", "root[key()]", 1),
        ("{field:[Box{n:1}]}", "root.field[key()]", 1),
        ("[[Box{n:1}]]", "root[key()][key()]", 2),
    ] {
        for delta in [-3, 0, 2, 5] {
            let src = format!(
                r#"
type Box = {{ n:Int }}
extension fn plus(var this:Box, by:Int, scale:Int=2) {{
    this.n += by * scale
    if this.n < 0 {{ return this.n }}
    this.n
}}
var calls=0
fn key() {{ calls += 1; 0 }}
var root={init}
let original=root
let saved={slot}.plus
let first={slot}.plus(by:{delta})
let next=saved(2,3)
part 1=(calls,first,next)
part 2=original=={init}
part 3={slot}.n"#
            );
            let p = check(&src, &core());
            let p = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
            assert_eq!(
                values(&p, &Files::new()),
                [
                    json!({"Tuple":[int(calls*2),int(1+2*delta),int(7+2*delta)]}),
                    json!({"Bool":true}),
                    int(7 + 2 * delta)
                ],
                "{src}"
            );
        }
    }
}

#[test]
fn readonly_or_temporary_places_cannot_supply_writable_receivers() {
    let decl = "type Box={n:Int}\nextension fn bump(var self:Box) { self.n += 1; self.n }\n";
    for bad in [
        "let x=Box{n:1}\nx.bump()",
        "let x=Box{n:1}\nlet f=x.bump",
        "Box{n:1}.bump()",
        "let xs=[Box{n:1}]\nxs[0].bump()",
    ] {
        assert_eq!(
            compile(&format!("{decl}{bad}"), &core()).unwrap_err().code,
            "type",
            "{bad}"
        );
    }
    for bad in [
        "fn f(var x:Int) { x }",
        "type X={n:Int}\nextension fn f(self:X,var x:Int){x}",
        "type X={n:Int}\nextension fn f(var (x,y):X){x}",
    ] {
        assert_eq!(compile(bad, &core()).unwrap_err().code, "syntax", "{bad}");
    }
    let src = format!("{decl}var x=Box{{n:1}}\nlet p=pattern {{ int => x.bump(); }}");
    assert_eq!(
        compile(&src, &standard_library()).unwrap_err().code,
        "effect"
    );
}

#[test]
fn range_keys_follow_the_same_rules_as_records_of_integers() {
    for (lo, hi) in [(1, 4), (3, 3), (9, 2), (-1, 2)] {
        let src=format!("var m:Map<Range, Int>={{}}\nm[({lo})..({hi})]=42\npart 1=m[Range{{start:{lo},end:{hi}}}]");
        assert_eq!(
            values(&check(&src, &standard_library()), &Files::new()),
            [int(42)]
        );
    }
}

#[test]
fn scalar_round_trips_retain_provenance_only_while_unedited() {
    let lib = standard_library();
    for (edit, expected) in [
        ("", Some([1, 2])),
        ("xs[0]='z'", None),
        ("xs.push('y')", None),
    ] {
        let src = format!(
            r#"import {{ from_scalars }} from "std/core/text.rl"
var xs = #resource("s").slice(1..4).parse {{ chars }}
{edit}
part 1 = from_scalars(xs).parse {{ int }}"#
        );
        let e = eval::run(
            &check(&src, &lib),
            &Files::from([("s".into(), "🦀zzz".into())]),
        )
        .unwrap_err();
        assert_eq!(e.code, "parse");
        assert_eq!(e.data.map(|d| d.span.start), expected, "{edit}");
    }
}

#[test]
fn collection_fields_can_be_renamed_without_changing_behavior_or_host_encoding() {
    for name in ["backing", "data", "storage"] {
        let mut lib = standard_library();
        for (path, old) in [
            ("std/collections/set.rl", "entries"),
            ("std/grid/grid.rl", "rows"),
        ] {
            let source = lib.get_mut(path).unwrap();
            *source = source.replace(old, name);
        }
        let src = r#"var s = set([1,2,2])
let snap = s
s.add(3)
s.remove(1)
part 1=s
part 2=snap
var g=[[1,2]].grid()
g[(0,0)]=9
part 3=g"#;
        assert_eq!(
            values(&check(src, &lib), &Files::new()),
            [
                json!({"List":[int(2),int(3)]}),
                json!({"List":[int(1),int(2)]}),
                json!({"List":[{"List":[int(9),int(2)]}]})
            ]
        );
    }
}

#[test]
fn option_consumers_check_the_shape_before_running_user_code() {
    for shape in [
        "Absent | Present(T)",
        "None | Some(Int)",
        "None | Some(T) | Other",
    ] {
        let mut lib = core();
        lib.insert(
            PRELUDE_PATH.into(),
            format!("export type Option<T> = {shape}"),
        );
        for (method, call) in [
            (
                "extension fn lookup(self:Box, _ key:Int) { self.v }",
                "b[0, default:0]",
            ),
            (
                "extension fn iter(self:Box) { { () => self.v } }",
                "collect { for x in b { yield x } }",
            ),
        ] {
            let src =
                format!("type Box={{v:Option<Int>}}\n{method}\nfn test(_ b:Box) {{ {call} }}");
            let e = compile(&src, &lib).expect_err("malformed optional result");
            assert!(e.message.contains("Option<T>"), "{src} {e:?}");
        }
    }
}

#[test]
fn readonly_parameters_follow_aliases_and_reject_mutating_receivers() {
    let lib = core();
    let head = r#"type Acc={n:Int}
extension fn add(var self:Acc, _ v:Int) { self.n += v; self.n }
fn guard(_ f:readonly fn(Int) -> Int) { f(2) }
fn pass(_ f) { guard(f) }
let alias=guard
var a=Acc{n:1}
let saved=a.add"#;
    for call in ["guard", "alias", "pass"] {
        for cb in ["a.add", "saved", "{ x => a.add(x) }"] {
            let src = format!("{head}\npart 1={call}({cb})");
            assert_eq!(
                compile(&src, &lib).expect_err("captured mutation").code,
                "effect",
                "{src}"
            );
        }
        let src = format!("{head}\npart 1={call}({{ x => var b=Acc{{n:0}}; b.add(x) }})");
        assert_eq!(values(&check(&src, &lib), &Files::new()), [int(2)]);
    }
}

#[test]
fn opaque_wrappers_follow_checked_field_names_including_after_serialization() {
    for name in ["payload", "bytes_or_driver"] {
        let mut lib = standard_library();
        let text = lib.get_mut("std/core/text.rl").unwrap();
        *text = text
            .replace("{ scalars:", &format!("{{ {name}:"))
            .replace("value.scalars", &format!("value.{name}"));
        let pattern = lib.get_mut("std/core/pattern.rl").unwrap();
        *pattern = pattern
            .replace("{ run:", &format!("{{ {name}:"))
            .replace(".run", &format!(".{name}"));
        let src = r#"let t=#resource("s")
part 1=t.slice(1..3)
part 2=t.parse { chars }
part 3="4 5".parse { words { int } }
part 4="name".parse { ident }"#;
        let p = check(src, &lib);
        let p = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        let expected = [
            json!({"Text":"βz"}),
            json!({"List":[{"Char":"🦀"},{"Char":"β"},{"Char":"z"}]}),
            json!({"List":[int(4),int(5)]}),
            json!({"Text":"name"}),
        ];
        assert_eq!(
            values(&p, &Files::from([("s".into(), "🦀βz".into())])),
            expected
        );
    }
}

#[test]
fn readonly_callbacks_are_checked_across_closures_and_forwarding() {
    let lib = standard_library();
    for qualifier in ["", "readonly "] {
        for callback in [
            "{ x => x+1 }",
            "{ x => total += x; total }",
            "{ x => #resource(\"s\").len() }",
        ] {
            let src = format!(
                r#"var total=0
fn transform(_ f:{qualifier}fn(Int) -> Int) {{ pattern {{ x=int => f(x); }} }}
fn forward(_ f) {{ transform(f) }}
let p=forward({callback})
part 1="5".parse {{ p }}"#
            );
            if qualifier.is_empty() || !callback.contains("x+1") {
                assert_eq!(
                    compile(&src, &lib)
                        .expect_err("missing proof or dirty callback")
                        .code,
                    "effect",
                    "{src}"
                );
            } else {
                assert_eq!(values(&check(&src, &lib), &Files::new()), [int(6)]);
            }
        }
    }
}

#[test]
fn only_public_bindings_travel_along_explicit_reexport_chains() {
    for depth in 0..=3 {
        let mut modules = Files::from([(
            "0.rl".into(),
            "local let (secret, _)=(9, 0)\nlet (a, b)=(1, 2)\nvar n=0\nfn tick(){ n += a + b }".into(),
        )]);
        for i in 0..depth {
            modules.insert(
                format!("{}.rl", i + 1),
                format!("export import {{a, b, n, tick}} from \"{i}.rl\""),
            );
        }
        let import = format!("import {{a, b, n, tick}} from \"{depth}.rl\"\n");
        modules.insert("main.rl".into(), format!("{import}tick()\npart 1=n"));
        let p = compile_bundle("main.rl", &modules, &core()).unwrap();
        assert_eq!(values(&p, &Files::new()), [int(3)]);
        for (source, code) in [
            (format!("{import}n += 1"), "type"),
            (format!("import {{secret}} from \"{depth}.rl\""), "module"),
        ] {
            modules.insert("main.rl".into(), source);
            let error = compile_bundle("main.rl", &modules, &core()).err().unwrap();
            assert_eq!(error.code, code, "depth {depth}");
        }
    }
}
