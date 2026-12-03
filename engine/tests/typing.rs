use ravel_engine::{compile_bundle, Diagnostic, Files, PRELUDE_PATH};
fn project(source: &str, library: &str, more: &[(&str, &str)]) -> Result<(), Diagnostic> {
    let mut modules = Files::from([("main.rl".to_string(), source.to_string())]);
    for (k, v) in more {
        modules.insert(k.to_string(), v.to_string());
    }
    let mut std = ravel_engine::standard_library();
    // Keep this fixture's public scope narrow. The tested surface forms and
    // their transitive dependencies still come from the actual library.
    let imports = r#"export import { Text } from "std/text/text.rl"
export import { List } from "std/collections/array.rl"
export import { Map } from "std/collections/map.rl"
export import { Set } from "std/collections/set.rl"
export import { match } from "std/syntax/match.rl"
export import { pattern } from "std/syntax/pattern.rl""#;
    std.insert(PRELUDE_PATH.into(), format!("{imports}\n{library}"));
    compile_bundle("main.rl", &modules, &std).map(drop)
}
fn check(source: &str) -> Result<(), Diagnostic> {
    project(source, "", &[])
}
#[test]
fn polymorphic_values_and_nominals() {
    for good in [
        "fn id(_ x) { x }\npart 1 = (id(1),id(true))",
        "let id = { x => x }\npart 1 = (id('α'),id(4))",
        "type Box<T> = Wrap(T)\nlet a = Wrap(1)\nlet b = Wrap(true)\npart 1 = (a,b)",
        "type Box<T> = { item:T }\nfn unbox(_ b) { b.item }\npart 1 = (unbox(Box{item:1}),unbox({item:true}))",
        "fn first(_ xs) { xs[0] }\npart 1 = (first([true]), first([42]))",
        "type Box<T> = { value:T }\nfn box(_ x:Box<Box<Box<Int>>>) { x.value.value.value }",
        "part 1 = {x:1,y:true} == {y:true,x:1}",
    ]{check(good).unwrap_or_else(|e|panic!("{good}: {e:?}"));}
}
#[test]
fn static_rejections() {
    for source in [
        "fn f(_ x) { x(x) }",
        "type Point = { x:Int }\npart 1 = Point{x:2} == {x:2}",
        "type Id<T> = Wrap(T)\nfn test(_ v:Id<Int,Bool>) { true }",
        "type V = VTag(Int)\npart 1 = VTag(true)",
        "var f = { x => x }\npart 1 = (f(2),f(true))",
        "let xs = [1]\nxs[0] = 0",
        "let xs = []",
        "let xs:Map<List<Int>,Bool> = {}\npart 1 = xs",
        "part 1 = { x => x }",
        "part 1 = true < false",
        "part 1 = (1,2) + (true,false)",
        "let g = pattern { x=int int; }",
        "let g = pattern { x=\"x\"; }",
        "part 1 = match (1,2) { (x,x) => x; }",
        "part 1 = 1(2)",
        "fn f(_ x:Int){x}\npart 1 = f(z:1)",
        "part 1 = if true { 2 } else { false }",
    ] {
        let e = check(source).expect_err(source);
        assert_eq!(e.phase, "compile", "{source}: {e:?}");
    }
}
#[test]
fn imports_keep_origins_and_exports() {
    let lib = "export type Item<T> = New(T)\nlet secret = 2\nexport fn id(_ x){x}";
    project(
        "import { Item, id } from \"a.rl\"\npart 1 = (id(New(1)),id(New(true)))",
        "",
        &[("a.rl", lib)],
    )
    .unwrap();
    let err = project("import { secret } from \"a.rl\"", "", &[("a.rl", lib)]).unwrap_err();
    assert_eq!(err.code, "module");
    let err = project("import { Item, New } from \"a.rl\"", "", &[("a.rl", lib)]).unwrap_err();
    assert_eq!(err.code, "module");
}
#[test]
fn fields_take_precedence_over_receiver_extensions() {
    let std = "export extension fn len(self:Text) { 7 }";
    for good in [
        "part 1 = { len:4 }.len",
        "fn get_len(_ x) { x.len }\npart 1 = (get_len({len:4}), get_len(\"hello\")())",
        "part 1 = { len: { n => n + 1 } }.len(3)",
    ] {
        project(good, std, &[]).unwrap_or_else(|e| panic!("{good}: {e:?}"));
    }
}
#[test]
fn forward_function_references_instantiate_independently() {
    check("part 1 = (id(1), id(true))\nfn id(_ x){x}").unwrap();
    check("fn outer(){ (f(true), f(7)) }\nfn f(_ x){x}\npart 1 = outer()").unwrap();
}
#[test]
fn diverging_expressions_are_valid_in_any_result_context() {
    let std = r#"import { raise_requirement } from "./runtime/intrinsics.rl"
export fn fail(_ x: Text) { raise_requirement(x) }"#;
    for good in [
        "part 1 = fail(\"x\")",
        "part 1 = if false { fail(\"x\") } else { 2 }",
        "part 1 = match 2 { 1 => fail(\"x\"); _ => true; }",
    ] {
        project(good, std, &[]).unwrap();
    }
    project(
        "part 1 = match 2 { 1 => fail(\"x\"); 2 => true; _ => 9; }",
        std,
        &[],
    )
    .unwrap_err();
}
#[test]
fn import_type_with_same_spelling_as_constructor() {
    project(
        "import { Wrap } from \"a.rl\"\nlet x:Wrap<Int> = Wrap(1)",
        "",
        &[("a.rl", "export type Wrap<T> = Wrap(T)")],
    )
    .unwrap();
}
#[test]
fn unused_annotations_and_nominal_types_require_hashable_keys() {
    for source in [
        "fn f(_ x: Map<List<Int>,Bool>) { 0 }",
        "type Rows<T> = { data:List<T> }\nfn f(_ x: fn(Set<Rows<Int>>) -> Bool) { 0 }",
        "type Wrapped = { fields: List<Map<{bad:List<Int>},Int>> }",
        "type V = Empty | Has(Set<List<Text>>)",
        "type Inner<K> = { values: Map<K,Int> }\ntype Outer<T> = Value(T) | Indirect(Inner<T>)\nfn f(_ x:Outer<List<Int>>) { 0 }",
        "type Outer<T> = Next(Inner<T>) | Value(T)\ntype Inner<K> = { values:Set<K> }\nlet v = Value([1])",
        "type Outer<T> = Next(Inner<T>) | Value(T)\ntype Inner<K> = { values:Set<K> }\nlet make = { x => Value(x) }\npart 1 = make([1])",
    ] {
        let err=check(source).unwrap_err();assert_eq!((err.phase,err.code),("compile","type"),"{source}: {err:?}");
    }
    check("type Inner<K> = { values:Map<K,Bool> }\ntype Tree<T> = Branch(Tree<T>,Tree<T>) | Leaf(Inner<T>) | Value(T)\nlet make = { x => Value(x) }\npart 1 = (make(7),make(\"txt\"))").unwrap();
    check("type Key = { id:Int, flags:(Bool,Text) }\nfn f(_ x:Map<Key,Int>) { 0 }").unwrap();
}

#[test]
fn annotation_holes_are_independent_and_preserve_nominal_types() {
    check(
        "type Box<T> = { value:T }
fn unbox(_ b:Box<_>) { b.value }
part 1 = (unbox(Box{value:1}),unbox(Box{value:true}))",
    )
    .unwrap();
    check(
        "let pair: (_, _) = (1, true)
let f: fn(_, _) -> _ = { (a, b) => (a,b) }
part 1 = f(pair, false)",
    )
    .unwrap();
    for source in [
        "type Bad = { field:List<_> }",
        "type Bad<T> = Payload(_)",
        "type Box<T> = { value:T }
fn unbox(_ b:Box<_>) { b.value }
part 1 = unbox({value:42})",
    ] {
        let error = check(source).expect_err(source);
        assert_eq!((error.phase, error.code), ("compile", "type"), "{source}");
    }
}

#[test]
fn active_pattern_results_obey_the_value_restriction_per_binding() {
    let setup = r#"
type Slot<T> = Vacant | Full(T)
fn make() {
    var cell = Vacant
    { x =>
        let old = cell
        cell = Full(x)
        old
    }
}
let factory = match { _ => make(); }
let wrapped = match { _ => Full(make()); }
let grammar = pattern { int => make(); }
"#;
    for binding in [
        "let factory(f) = 0",
        "expect factory(f) = 0",
        "let (wrapped(Full(f)), _) = (0, 1)",
        r#"let grammar(f) = "1""#,
        r#"expect grammar(f) = "1""#,
    ] {
        let source =
            format!("{setup}\n{binding}\nlet first = f(5)\nlet second: Slot<Bool> = f(true)");
        let err = check(&source).expect_err(binding);
        assert_eq!(
            (err.phase, err.code),
            ("compile", "type"),
            "{binding}: {err:?}"
        );
        assert!(
            err.message.contains("Int") && err.message.contains("Bool"),
            "{binding}: {err:?}"
        );
    }
    check(&format!(
        "{setup}\nexpect (factory(f), id) = (0, {{ x => x }})\npart 1 = (f(1), f(2), id(1), id(true))"
    ))
    .unwrap();
}

#[test]
fn constructor_pattern_arity_is_independent_of_the_subject_type() {
    for (subject, pattern) in [("A", "A"), ("A", "A()"), ("A(1)", "A(x,y)"), ("B", "B(x)")] {
        let source =
            format!("type V = A(Int) | B\npart 1 = match {subject} {{ {pattern} => 1; _ => 0; }}");
        let err = check(&source).expect_err(pattern);
        assert_eq!((err.phase, err.code), ("compile", "type"));
        assert!(err.message.contains("pattern arguments"), "{err:?}");
    }
    check("type V = A(Int) | B\npart 1 = match A(1) { A(x) => x; B => 0; }").unwrap();
}
