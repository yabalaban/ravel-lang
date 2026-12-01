//! Rank-one inference, module interfaces, operation constraints, and effects.
use crate::ast::*;
use crate::{Diagnostic, Program};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use std::fmt;
mod aliases;
mod constraints;
use constraints::{Constraint, Operation};
mod effects;
use effects::{CallbackContract, Effect, Invocation};
mod expressions;
mod inference;
mod patterns;
mod statements;

type Result<T> = std::result::Result<T, Diagnostic>;
type Id = usize;
use crate::TEXT_TYPE;

#[derive(Clone, Debug, Eq, PartialEq)]
enum Type {
    Never,
    Var(Id),
    Named(String, Vec<Type>),
    Tuple(Vec<Type>),
    Record(Map<String, Type>),
    Fn(Vec<Type>, Box<Type>, CallbackContract),
}
use Type as Y;
fn app(name: &str, args: Vec<Y>) -> Y {
    Y::Named(name.into(), args)
}
fn atom(name: &str) -> Y {
    app(name, vec![])
}
fn list(t: Y) -> Y {
    app("Array", vec![t])
}
fn pair(a: Y, b: Y) -> Y {
    Y::Tuple(vec![a, b])
}
fn fun(args: Vec<Y>, out: Y) -> Y {
    Y::Fn(args, Box::new(out), CallbackContract::default())
}
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Never => write!(f, "a nonreturning expression"),
            Self::Var(i) => write!(f, "?{i}"),
            Self::Named(n, a) if a.is_empty() => write!(f, "{n}"),
            Self::Named(n, a) => write!(f, "{n}<{}>", display(a)),
            Self::Tuple(a) => write!(f, "({})", display(a)),
            Self::Record(fields) => write!(
                f,
                "{{{}}}",
                fields
                    .iter()
                    .map(|(n, t)| format!("{n}: {t}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Fn(args, out, _) => write!(f, "fn({}) -> {out}", display(args)),
        }
    }
}
fn display(xs: &[Y]) -> String {
    xs.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
#[derive(Clone, Debug)]
enum Check {
    Bound,
    Required(Operation),
    Eq,
    Ord(Option<Id>),
    Key,
    Print,
    Add,
    Iter(Id),
    StorageIter,
    Contains(Id),
    Index(bool, Id),
    Field(String),
    Member(String, Box<Binding>),
    KeyedStorage,
    Size,
    Indices,
    WritableIndex(Id),
}
#[derive(Clone, Debug)]
struct Req {
    // A use may instantiate a constraint in another module. Keep the original
    // field access scope while reporting diagnostics at the instantiation.
    access: String,
    evidence: Vec<((String, String), Y)>,
    kind: Check,
    args: Vec<Y>,
    path: String,
    span: Range,
}
#[derive(Clone, Debug)]
struct Binding {
    ty: Y,
    vars: Set<Id>,
    constraints: Vec<Req>,
    mutable: bool,
    owner: Option<Id>,
    effect: Option<Id>,
    labels: Option<Vec<Option<String>>>,
    matcher: bool,
    method_target: Option<(String, String)>,
    intrinsic: Option<String>,
}
impl Binding {
    fn new(ty: Y) -> Self {
        Self {
            ty,
            vars: Set::new(),
            constraints: vec![],
            mutable: false,
            owner: None,
            effect: None,
            labels: None,
            matcher: false,
            method_target: None,
            intrinsic: None,
        }
    }
}
#[derive(Clone, Default)]
struct Scope {
    constraints: Map<String, Constraint>,
    values: Map<String, Binding>,
    types: Map<String, String>,
    methods: Map<String, Binding>,
}
#[derive(Clone)]
struct Decl {
    field_owner: Option<String>,
    alias: Option<Y>,
    represented: Set<usize>,
    host_visible: bool,
    key_params: Set<Id>,
    vars: Vec<Id>,
    fields: Option<Map<String, Y>>,
    variants: Map<String, Vec<Y>>,
}

struct Cx<'a> {
    witnesses: crate::Witnesses,
    witness_effects: Map<String, Id>,
    rigid: Map<Id, Vec<Req>>,
    implementations: Map<(String, String), Binding>,
    method_sites: crate::MethodSites,
    deferred: Map<Id, (Stmt, usize)>,
    p: &'a Program,
    path: String,
    scopes: Vec<Scope>,
    exports: Map<String, Scope>,
    decls: Map<String, Decl>,
    vars: Vec<Option<Y>>,
    pending: Vec<Req>,
    empty: Vec<(Y, String, Range)>,
    entries: Vec<Invocation>,
    record_fields: Set<String>,
    index_types: Map<(String, Range), Vec<Y>>,
    origins: Map<(String, Range), Id>,
    effects: Vec<Effect>,
    current: Option<Id>,
    callsafe: Vec<(Id, String, Range)>,
    ret: Option<Y>,
    loops: usize,
    parts: Set<String>,
}
pub(crate) fn check(
    program: &Program,
) -> Result<(crate::MethodSites, crate::Witnesses, crate::TypeAliases)> {
    let mut cx = Cx {
        witnesses: Map::new(),
        witness_effects: Map::new(),
        rigid: Map::new(),
        implementations: Map::new(),
        method_sites: Map::new(),
        deferred: Map::new(),
        p: program,
        path: String::new(),
        scopes: vec![],
        exports: Map::new(),
        decls: Map::new(),
        vars: vec![],
        pending: vec![],
        empty: vec![],
        entries: vec![],
        record_fields: Set::new(),
        index_types: Map::new(),
        origins: Map::new(),
        effects: vec![Effect::default()],
        current: None,
        callsafe: vec![],
        ret: None,
        loops: 0,
        parts: Set::new(),
    };
    for path in &program.order {
        cx.path = path.clone();
        cx.module(&program.modules[path])?;
    }
    cx.solve()?;
    if let Some(r) = cx.pending.first() {
        return Err(cx.p.error(
            &r.path,
            r.span,
            "compile",
            "type",
            format!("ambiguous {:?} operation on {}", r.kind, display(&r.args)),
        ));
    }
    for (ty, path, span) in &cx.empty {
        if !cx.free(ty).is_empty() {
            return Err(cx.p.error(
                path,
                *span,
                "compile",
                "type",
                "cannot infer the element type of an empty collection",
            ));
        }
    }
    cx.verify_effects()?;
    let aliases = cx
        .decls
        .into_iter()
        .filter_map(|(id, decl)| {
            decl.alias.map(|target| {
                (
                    id,
                    match target {
                        Y::Named(name, _) => Some(name),
                        _ => None,
                    },
                )
            })
        })
        .collect();
    Ok((cx.method_sites, cx.witnesses, aliases))
}
impl Cx<'_> {
    /// Compiler-produced values need a matching declaration somewhere in the
    /// reachable bundle, independent of the order in which modules are checked.
    fn require_opaque(&self, id: &str, arity: usize, site: Range) -> Result<()> {
        let (path, name) = id.rsplit_once("::").expect("qualified compiler type");
        if let Some(module) = self.p.modules.get(path) {
            for statement in &module.body {
                if let S::Export(inner) = &statement.kind {
                    if let S::Type(declared, parameters, TypeDef::Opaque) = &inner.kind {
                        if declared == name && parameters.len() == arity {
                            return Ok(());
                        }
                    }
                }
            }
        }
        Err(self.error(
            site,
            "type",
            format!(
                "expected an exported opaque declaration for {id} with {arity} type parameters"
            ),
        ))
    }
    fn text_type(&self, site: Range) -> Result<Y> {
        self.require_opaque(TEXT_TYPE, 0, site)?;
        Ok(atom(TEXT_TYPE))
    }
    fn error(&self, span: Range, code: &'static str, msg: impl Into<String>) -> Diagnostic {
        self.p.error(&self.path, span, "compile", code, msg)
    }
    fn scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().unwrap()
    }
    fn find(&self, n: &str) -> Option<Binding> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.values.get(n))
            .cloned()
    }
    fn method(&self, n: &str) -> Option<Binding> {
        // An explicit import shadows the entire prelude extension family.
        let base = if n.contains('#') {
            n
        } else {
            n.split_once('/').map_or(n, |(base, _)| base)
        };
        self.scopes
            .iter()
            .rev()
            .find(|scope| scope.methods.contains_key(base))?
            .methods
            .get(n)
            .cloned()
    }
    fn typename(&self, n: &str) -> Option<String> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.types.get(n))
            .cloned()
    }
    fn labels(ps: &[Param]) -> Vec<Option<String>> {
        ps.iter().map(|p| p.label.clone()).collect()
    }
}
