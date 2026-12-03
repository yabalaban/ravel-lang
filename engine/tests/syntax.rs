use ravel_engine::ast::{Lit, E, P, S};
use ravel_engine::syntax::parse;

fn expression(source: &str) -> E {
    match parse(source).unwrap().body.remove(0).kind {
        S::Expr(expr) => expr.kind,
        other => panic!("expected expression, got {other:?}"),
    }
}

#[test]
fn line_continuations_and_statement_terminators() {
    let module = parse("let xs = [1,\n2]\nxs\n .map({ x =>\n x +\n 1 });\nxs").unwrap();
    assert!(
        matches!(&module.body[..], [_, s, t] if matches!(s.kind,S::Discard(_)) && matches!(t.kind,S::Expr(_)))
    );
    for text in ["1 2", "a == b != c", "a..b..c", "fn a() { 1 2 }"] {
        assert!(parse(text).is_err(), "{text}");
    }
    assert!(parse("a == (b != c)").is_ok());
}

#[test]
fn clause_terminators_belong_to_the_arm() {
    assert!(parse("match x { 1 => 2\n}").is_err());
    assert!(parse("pattern { a=int\n}").is_err());
    let E::Match(_, arms) = expression("match x { 1 => 2; _ => { 3; }; }") else {
        panic!()
    };
    assert!(matches!(arms[0].1[0].kind, S::Expr(_)));
    assert!(matches!(arms[1].1[0].kind, S::Discard(_)));
}

#[test]
fn lambda_arity_and_trailing_tuple_pattern() {
    let E::Lambda(params, _) = expression("{ (a,b) => a }") else {
        panic!()
    };
    assert_eq!(params.len(), 2);
    let E::Call(_, args) = expression("xs.map { ((a,b)) => a }") else {
        panic!()
    };
    let E::Lambda(params, _) = &args[0].1.kind else {
        panic!()
    };
    assert_eq!(params.len(), 1);
    assert!(matches!(params[0].pattern.kind, P::Tuple(_)));
    assert!(parse("if enabled { { x => x } }").is_ok());
}

#[test]
fn unicode_escapes_comments_and_byte_ranges() {
    let src = "\u{feff}// 🦀\r\n'\\u{1f600}'";
    let item = parse(src).unwrap().body.remove(0);
    assert_eq!(&src[item.span[0]..item.span[1]], "'\\u{1f600}'");
    assert!(matches!(item.kind,S::Expr(e) if matches!(e.kind,E::Lit(Lit::Char('😀')))));
    for text in [
        r#""\q""#,
        r#"'\u{d800}'"#,
        "''",
        "'ab'",
        "1__0",
        "1_",
        "# resource(\"x\")",
    ] {
        assert!(parse(text).is_err(), "{text}");
    }
}

#[test]
fn contextual_queries_allow_first_class_sum() {
    for source in ["sum", "sum(xs)", "xs.map(sum)", "sum + 1"] {
        assert!(!matches!(expression(source), E::Block(_)));
    }
    for source in ["sum x +\n1 for x in xs", "count (a,b) in xs where a < b"] {
        assert!(matches!(expression(source), E::Block(_)));
    }
}

#[test]
fn ordinary_while_and_match_keep_their_checked_image_shapes() {
    use ravel_engine::ast::Arm;
    use serde_json::{from_value, to_value};

    let module = parse("while false {}").unwrap();
    let encoded = to_value(&module.body[0].kind).unwrap();
    assert_eq!(encoded["While"].as_array().unwrap().len(), 2);
    assert!(matches!(
        from_value::<S>(encoded).unwrap(),
        S::While(_, _, None)
    ));

    let E::Match(_, arms) = expression("match 1 { x => x; }") else {
        panic!()
    };
    let encoded = to_value(&arms[0]).unwrap();
    assert_eq!(encoded.as_array().unwrap().len(), 2);
    assert!(from_value::<Arm>(encoded).unwrap().2.is_none());
}

#[test]
fn shorthand_is_local_to_implicit_closures() {
    for text in ["$0", "{ (a) => $0 }", "{ $01 }", "a => a"] {
        assert!(parse(text).is_err(), "{text}");
    }
    let E::Lambda(params, _) = expression("{ $2 }") else {
        panic!()
    };
    assert_eq!(params.len(), 3);
}
