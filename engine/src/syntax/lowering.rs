//! Lower contextual queries to scoped bindings, conditionals and traversal.
//! Source loop control can cross an introduced loop to reach its own target.
use super::*;

pub(super) fn statement(span: Range, kind: S) -> Stmt {
    Stmt {
        generated: true,
        ..Stmt::new(span[0], span[1], kind)
    }
}

pub(super) fn infix(site: Range, op: String, left: Expr, right: Expr) -> E {
    if op == "|>" {
        let operator = Node::new(site[0], site[1], E::Name(op));
        return E::Call(
            Box::new(operator),
            vec![
                (ArgumentKind::Positional, left),
                (ArgumentKind::Positional, right),
            ],
        );
    }
    if op == ".." {
        return E::Record(
            Some(crate::RANGE_TYPE.into()),
            vec![("start".into(), left), ("end".into(), right)],
        );
    }
    if op != "and" && op != "or" {
        let op = if op == "mod" { "%".into() } else { op };
        return E::Binary(op, Box::new(left), Box::new(right));
    }
    let short = op == "or";
    let literal = Node::new(left.span[0], left.span[1], E::Lit(Lit::Bool(short)));
    let evaluated = vec![statement(right.span, S::Expr(right))];
    let skipped = vec![statement(left.span, S::Expr(literal))];
    let (yes, no) = if short {
        (skipped, evaluated)
    } else {
        (evaluated, skipped)
    };
    E::If(Box::new(left), yes, Some(no))
}

pub(super) fn collect(start: usize, end: usize, mut body: Block) -> E {
    let span = [start, end];
    let empty = Node {
        generated: true,
        span,
        kind: E::List(vec![]),
    };
    body.insert(0, statement(span, S::Var(COLLECTOR.into(), None, empty)));
    let value = Node::new(start, end, E::Name(COLLECTOR.into()));
    body.push(statement(span, S::Expr(value)));
    E::Block(body)
}

pub(super) enum Query {
    Any,
    All,
    Count,
    Sum(Expr),
}

pub(super) fn lower_query(
    start: usize,
    end: usize,
    op: Query,
    pat: Pat,
    domain: Expr,
    filter: Option<Expr>,
) -> E {
    let name = format!("@result/{start}");
    let result = || Node::new(start, end, E::Name(name.clone()));
    let literal = |value| Node::new(start, end, E::Lit(value));
    let span = [start, end];
    let initial = match op {
        Query::Any => Lit::Bool(false),
        Query::All => Lit::Bool(true),
        _ => Lit::Int("0".into()),
    };
    let negate = matches!(op, Query::All);
    let mut body = match op {
        Query::Any | Query::All => vec![
            statement(
                span,
                S::Assign(result(), "=".into(), literal(Lit::Bool(!negate))),
            ),
            statement(span, S::Leave(start)),
        ],
        Query::Count => vec![statement(
            span,
            S::Assign(result(), "+=".into(), literal(Lit::Int("1".into()))),
        )],
        Query::Sum(term) => vec![statement(term.span, S::Assign(result(), "+=".into(), term))],
    };
    if let Some(test) = filter {
        let site = test.span;
        let test = if negate {
            Node::new(site[0], site[1], E::Unary("not".into(), Box::new(test)))
        } else {
            test
        };
        let branch = Node::new(site[0], site[1], E::If(Box::new(test), body, None));
        body = vec![statement(site, S::Expr(branch))];
    }
    E::Block(vec![
        statement(span, S::Var(name.clone(), None, literal(initial))),
        statement(
            span,
            S::For {
                target: Some(start),
                skip: false,
                pat,
                domain,
                body,
            },
        ),
        statement(span, S::Expr(result())),
    ])
}
