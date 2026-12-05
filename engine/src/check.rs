//! Rank-one inference, module interfaces, operation constraints, and effects.
use crate::ast::*;
use crate::{Diagnostic, MethodSite, Program};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use std::{fmt, rc::Rc};
mod aliases;
mod concepts;
mod coverage;
use concepts::{Concept, Operation};
mod effects;
use effects::{CallbackContract, Effect, Invocation};
mod expressions;
mod inference;
mod output;
mod patterns;
mod returns;
use returns::ReturnSites;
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
// Common signature for a bounded recognizer and the Pattern.run field.
fn pattern_driver(item: Y) -> Y {
    fun(
        vec![atom(crate::PATTERN_INPUT), atom("Int"), atom("Int")],
        pair(atom("Int"), item),
    )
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
    Output(Output),
    Add,
    Fallback(Id),
    Iter(Id),
    StorageIter,
    Contains(Id),
    Index(bool, Id, Option<usize>),
    Field(String),
    WritableField(String),
    Member(String, Box<Binding>),
    Size,
    Condition,
    WritableIndex(Id),
}
#[derive(Clone, Debug)]
struct Req {
    // A use may instantiate a concept in another module. Keep the original
    // field access scope while reporting diagnostics at the instantiation.
    access: String,
    evidence: Vec<((String, String), Y)>,
    kind: Check,
    args: Vec<Y>,
    path: String,
    span: Range,
}
// Declaration metadata is shared by checker copies. A bound receiver is
// never a caller-supplied slot, and function values have no declaration.
#[derive(Clone, Debug, Default)]
struct Parameter {
    label: Option<String>,
    default: Option<(Range, Option<Id>)>,
}
type Parameters = Rc<[Parameter]>;

#[derive(Clone, Debug)]
struct Binding {
    ty: Y,
    vars: Set<Id>,
    constraints: Vec<Req>,
    mutable: bool,
    owner: Option<Id>,
    effect: Option<Id>,
    params: Option<Parameters>,
    matcher: bool,
    mutator: bool,
    method_target: Option<(String, String)>,
    intrinsic: Option<crate::Intrinsic>,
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
            params: None,
            matcher: false,
            mutator: false,
            method_target: None,
            intrinsic: None,
        }
    }
}
#[derive(Clone, Default)]
struct Scope {
    concepts: Map<String, Concept>,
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

struct TypeDeclaration<'a> {
    id: String,
    span: Range,
    params: &'a [String],
    definition: &'a TypeDef,
}

struct DeferredFunction {
    statement: Stmt,
    depth: usize,
    enclosing_effect: Option<Id>,
    awaiting_declaration: bool,
    enclosing_return: Option<ReturnSites>,
    enclosing_loops: usize,
}

struct Cx<'a> {
    witnesses: crate::Witnesses,
    output: crate::OutputMethods,
    witness_effects: Map<String, Id>,
    rigid: Map<Id, Vec<Req>>,
    implementations: Map<(String, String), Binding>,
    deferred: Map<Id, DeferredFunction>,
    p: &'a Program,
    path: String,
    scopes: Vec<Scope>,
    exports: Map<String, Scope>,
    layouts: Map<String, crate::ModuleLayout>,
    decls: Map<String, Decl>,
    vars: Vec<Option<Y>>,
    pending: Vec<Req>,
    empty: Vec<(Y, String, Range)>,
    coverage: Vec<coverage::Coverage>,
    entries: Vec<Invocation>,
    record_fields: Set<String>,
    index_types: Map<(String, Range), Vec<Y>>,
    origins: Map<(String, Range), Id>,
    effects: Vec<Effect>,
    current: Option<Id>,
    callsafe: Vec<(Id, String, Range)>,
    ret: Option<ReturnSites>,
    loops: usize,
    parts: Set<String>,
}
pub(crate) fn check(program: &mut Program) -> Result<()> {
    let mut cx = Cx {
        witnesses: Map::new(),
        output: Map::new(),
        witness_effects: Map::new(),
        rigid: Map::new(),
        implementations: Map::new(),
        deferred: Map::new(),
        p: program,
        path: String::new(),
        scopes: vec![],
        exports: Map::new(),
        layouts: Map::new(),
        decls: Map::new(),
        vars: vec![],
        pending: vec![],
        empty: vec![],
        coverage: vec![],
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
    cx.verify_coverage()?;
    let private_records = cx
        .decls
        .iter()
        .filter_map(|(id, decl)| {
            decl.field_owner.as_ref().map(|owner| {
                (
                    id.clone(),
                    crate::PrivateRecord {
                        owner: owner.clone(),
                        single_field: decl
                            .fields
                            .as_ref()
                            .filter(|fs| fs.len() == 1)
                            .and_then(|fs| fs.keys().next().cloned()),
                    },
                )
            })
        })
        .collect();
    let prelude = cx.exports[crate::PRELUDE_PATH]
        .values
        .keys()
        .cloned()
        .collect();
    let Cx {
        layouts,
        witnesses,
        output,
        ..
    } = cx;
    program.prelude = prelude;
    program.layouts = layouts;
    program.witnesses = witnesses;
    program.output = output;
    program.private_records = private_records;
    Ok(())
}
impl Cx<'_> {
    /// Compiler-produced values need a matching declaration somewhere in the
    /// reachable bundle, independent of the order in which modules are checked.
    fn exported_definition(&self, id: &str) -> Option<(&[String], &TypeDef)> {
        let (path, name) = id.rsplit_once("::")?;
        self.p.modules.get(path)?.body.iter().find_map(|statement| {
            let S::Export(inner) = &statement.kind else {
                return None;
            };
            let S::Type(declared, params, definition) = &inner.kind else {
                return None;
            };
            (declared == name).then_some((params.as_slice(), definition))
        })
    }
    fn require_opaque(&self, id: &str, arity: usize, site: Range) -> Result<()> {
        if matches!(self.exported_definition(id), Some((params, TypeDef::Opaque)) if params.len() == arity)
        {
            return Ok(());
        }
        Err(self.error(
            site,
            "type",
            format!(
                "expected an exported opaque declaration for {id} with {arity} type parameters"
            ),
        ))
    }
    fn require_pattern(&self, site: Range) -> Result<()> {
        if let Some(decl) = self.decls.get(crate::PATTERN_TYPE) {
            if let ([item], Some(fields)) = (decl.vars.as_slice(), &decl.fields) {
                if decl.host_visible
                    && decl.field_owner.is_some()
                    && fields.len() == 1
                    && fields.values().next() == Some(&pattern_driver(Y::Var(*item)))
                {
                    return Ok(());
                }
            }
        } else if matches!(
            self.exported_definition(crate::PATTERN_TYPE),
            Some(([_], TypeDef::OpaqueRecord(_)))
        ) {
            // The defining module checks the field signature once its imports resolve.
            return Ok(());
        }
        Err(self.error(site, "type", "expected exported Pattern<T> with a single private fn(PatternInput, Int, Int) -> (Int, T) field"))
    }
    fn text_type(&self, site: Range) -> Result<Y> {
        if let Some(decl) = self.decls.get(TEXT_TYPE) {
            if decl.host_visible && decl.field_owner.is_some() && decl.vars.is_empty() {
                if let Some(fields) = &decl.fields {
                    if fields.len() == 1 && fields.values().next() == Some(&list(atom("Char"))) {
                        return Ok(atom(TEXT_TYPE));
                    }
                }
            }
        } else if self.exported_definition(TEXT_TYPE).is_some() {
            // A sibling can contain a text literal before Text's own module is
            // checked. That module will validate the actual storage declaration.
            return Ok(atom(TEXT_TYPE));
        }
        Err(self.error(
            site,
            "type",
            "expected std/core/text.rl to export opaque Text with a single Array<Char> field",
        ))
    }
    fn error(&self, span: Range, code: &'static str, msg: impl Into<String>) -> Diagnostic {
        self.p.error(&self.path, span, "compile", code, msg)
    }
    fn layout(&mut self) -> &mut crate::ModuleLayout {
        self.layouts.get_mut(&self.path).unwrap()
    }
    fn extension(&self, (path, name): &(String, String)) -> usize {
        self.layouts[path].extensions[name]
    }
    fn scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().unwrap()
    }
    fn find(&self, n: &str) -> Option<&Binding> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.values.get(n))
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
}
