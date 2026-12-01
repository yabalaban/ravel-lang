use crate::{ast::*, Diagnostic, Program};
use indexmap::{IndexMap, IndexSet};
use num_bigint::BigInt;
use serde_json::{json, Value as Json};
use std::{
    cell::RefCell,
    cmp::Ordering,
    collections::BTreeMap,
    fmt,
    hash::{Hash, Hasher},
    rc::Rc,
};

pub mod debug;
mod lifetime;
mod places;
mod value;
use value::literal;

#[derive(Clone, Default)]
pub struct Env(Rc<Frame>);
#[derive(Default)]
struct Frame {
    lifetime: lifetime::Lifetime,
    fixed: std::cell::Cell<bool>,
    prelude_exports: std::cell::Cell<bool>,
    pending: RefCell<BTreeMap<String, Binding>>,
    parent: Option<Env>,
    names: RefCell<BTreeMap<String, Binding>>,
    methods: RefCell<BTreeMap<String, Value>>,
    types: RefCell<BTreeMap<String, (String, Vec<String>)>>,
}
#[derive(Clone)]
struct Binding {
    cell: Rc<RefCell<Value>>,
    mutable: bool,
}
impl Binding {
    fn vacant(mutable: bool) -> Self {
        Self {
            cell: Rc::new(RefCell::new(Value::Uninitialized)),
            mutable,
        }
    }
}
impl Env {
    pub fn child(&self) -> Self {
        self.nested()
    }
    fn lookup(&self, name: &str) -> Option<Binding> {
        self.0
            .names
            .borrow()
            .get(name)
            .cloned()
            .or_else(|| self.0.parent.as_ref()?.lookup(name))
    }
    pub fn get(&self, name: &str) -> Option<Value> {
        self.lookup(name).and_then(|b| match &*b.cell.borrow() {
            Value::Uninitialized => None,
            v => Some(v.clone()),
        })
    }
    pub fn bind(&self, name: &str, value: Value, mutable: bool) {
        let binding = self
            .0
            .pending
            .borrow_mut()
            .remove(name)
            .unwrap_or_else(|| Binding::vacant(mutable));
        *binding.cell.borrow_mut() = value;
        self.0.names.borrow_mut().insert(name.to_owned(), binding);
    }
    fn reserve(&self, name: &str, mutable: bool, visible: bool) -> Binding {
        let b = Binding::vacant(mutable);
        self.0
            .pending
            .borrow_mut()
            .insert(name.to_owned(), b.clone());
        if visible {
            self.0.names.borrow_mut().insert(name.to_owned(), b.clone());
        }
        b
    }
    fn ty(&self, name: &str) -> Option<(String, Vec<String>)> {
        self.0
            .types
            .borrow()
            .get(name)
            .cloned()
            .or_else(|| self.0.parent.as_ref()?.ty(name))
    }
    fn method(&self, name: &str) -> Option<Value> {
        let methods = self.0.methods.borrow();
        if let Some(found) = methods.get(name) {
            return Some(found.clone());
        }
        if name
            .split_once('/')
            .is_some_and(|(base, _)| methods.contains_key(base))
        {
            return None;
        }
        self.0.parent.as_ref()?.method(name)
    }
    fn import(&self, name: &str, source: &Self) {
        for (method, value) in source
            .0
            .methods
            .borrow()
            .iter()
            .filter(|(method, _)| crate::overloads::member_of(method, name))
        {
            self.0
                .methods
                .borrow_mut()
                .insert(method.clone(), value.clone());
        }
        self.import_type(name, source);
        self.import_value(name, source);
    }
    fn import_type(&self, name: &str, source: &Self) {
        if let Some((id, ctors)) = source.ty(name) {
            self.0
                .types
                .borrow_mut()
                .insert(name.to_owned(), (id, ctors.clone()));
            for ctor in ctors {
                self.import_value(&ctor, source);
            }
        }
    }
    fn import_value(&self, name: &str, source: &Self) {
        if let Some(binding) = source.lookup(name) {
            self.0.names.borrow_mut().insert(name.to_owned(), binding);
        }
    }
}

#[derive(Clone)]
pub struct FrozenGrammar {
    pub rules: Vec<Rule>,
    pub env: Env,
    pub module: String,
}
#[derive(Clone)]
pub struct Function {
    body: FunctionBody,
    env: Env,
    path: String,
}
#[derive(Clone)]
enum FunctionBody {
    Lambda(Vec<Param>, Block),
    Match(Vec<Arm>, Range),
}

#[derive(Clone)]
pub struct TextOrigin {
    pub path: Rc<str>,
    pub source: Rc<str>,
    pub offset: usize,
}
impl TextOrigin {
    pub fn shift(&self, bytes: usize) -> Self {
        Self {
            path: self.path.clone(),
            source: self.source.clone(),
            offset: self.offset + bytes,
        }
    }
}

#[derive(Clone)]
pub enum Value {
    Uninitialized,
    Unit,
    Bool(bool),
    Int(BigInt),
    Char(char),
    Text(String, Option<TextOrigin>),
    Tuple(Vec<Value>),
    List(Rc<Vec<Value>>),
    Set(Rc<IndexSet<Value>>),
    Map(Rc<IndexMap<Value, Value>>),
    Grid(Rc<Vec<Vec<Value>>>),
    Record(Option<String>, BTreeMap<String, Value>),
    Variant(String, String, Vec<Value>),
    Range(BigInt, BigInt),
    Graph(Rc<IndexMap<Value, IndexSet<Value>>>),
    Fn(Rc<Function>),
    Grammar(Rc<FrozenGrammar>),
    Ctor(String, String, usize),
    Primitive(String),
    Method(Rc<Value>, Rc<Value>),
    Mutator(Rc<places::BoundMutation>),
}
pub enum Signal {
    Fault(Diagnostic),
    DebugStop(Json),
    Return(Value),
    Break,
    Continue,
}
impl From<Diagnostic> for Signal {
    fn from(e: Diagnostic) -> Self {
        Self::Fault(e)
    }
}
pub type EvalResult<T> = Result<T, Signal>;

enum Observer<'a> {
    Native(&'a dyn Fn(&crate::Span, &Env)),
    Debug(debug::Cursor<'a>),
}

pub struct Context<'a> {
    pub program: &'a Program,
    pub path: String,
    resource: &'a dyn Fn(&str) -> Option<String>,
    observer: Option<Observer<'a>>,
    yields: Vec<Vec<Value>>,
    parts: Vec<Json>,
}
pub fn run(program: &Program, resources: &BTreeMap<String, String>) -> Result<Json, Diagnostic> {
    run_with(program, &|p| resources.get(p).cloned())
}
pub fn run_with(
    program: &Program,
    resource: &dyn Fn(&str) -> Option<String>,
) -> Result<Json, Diagnostic> {
    run_observed(program, resource, None)
}
pub fn run_observed<'a>(
    program: &'a Program,
    resource: &'a dyn Fn(&str) -> Option<String>,
    observer: Option<&'a dyn Fn(&crate::Span, &Env)>,
) -> Result<Json, Diagnostic> {
    run_inner(program, resource, observer.map(Observer::Native))
}

fn run_inner<'a>(
    program: &'a Program,
    resource: &'a dyn Fn(&str) -> Option<String>,
    observer: Option<Observer<'a>>,
) -> Result<Json, Diagnostic> {
    let heap = Rc::new(lifetime::ScopeHeap::default());
    let mut ctx = Context {
        observer,
        program,
        path: program.entry.clone(),
        resource,
        yields: Vec::new(),
        parts: Vec::new(),
    };
    let mut exports = BTreeMap::new();
    for path in &program.order {
        ctx.path = path.clone();
        let module = &program.modules[path];
        let parent = if path.starts_with("std/") {
            Env::root(&heap)
        } else {
            exports
                .get("std/prelude.rl")
                .cloned()
                .unwrap_or_else(|| Env::root(&heap))
        };
        let env = parent.child();
        env.0.fixed.set(true);
        for import in &module.imports {
            let target = crate::resolve(path, &import.kind.path)
                .map_err(|msg| ctx.error(import.span, "module", msg))?;
            let source = exports.get(&target).ok_or_else(|| {
                ctx.error(
                    import.span,
                    "module",
                    format!("uninitialized module {target}"),
                )
            })?;
            for name in &import.kind.names {
                env.import(name, source);
            }
        }
        if let Err(signal) = ctx.block(&module.body, &env) {
            return match signal {
                Signal::Fault(d) => Err(d),
                Signal::DebugStop(stop) => Ok(json!({"paused": stop})),
                _ => Err(ctx.error([0, 0], "requirement", "control escaped its enclosing block")),
            };
        }
        let published = Env::root(&heap);
        published.0.prelude_exports.set(path == crate::PRELUDE_PATH);
        for stmt in &module.body {
            if let S::Export(inner) = &stmt.kind {
                match &inner.kind {
                    S::Type(name, ..) => published.import_type(name, &env),
                    S::Fn {
                        name,
                        extension: true,
                        ..
                    } => {
                        if let Some(f) = env.method(name) {
                            published.0.methods.borrow_mut().insert(name.clone(), f);
                        }
                    }
                    S::Fn { name, .. } => published.import_value(name, &env),
                    S::Let(pat, ..) => {
                        for name in pattern_names(pat) {
                            published.import_value(&name, &env)
                        }
                    }
                    _ => {}
                }
            }
        }
        exports.insert(path.clone(), published);
    }
    Ok(json!({"parts":ctx.parts}))
}

fn pattern_names(pat: &Pat) -> Vec<String> {
    match &pat.kind {
        P::Name(s) => vec![s.clone()],
        P::Record(names) => names.clone(),
        P::Apply(_, ps) | P::Tuple(ps) => ps.iter().flat_map(pattern_names).collect(),
        P::List(ps, rest) => ps
            .iter()
            .flat_map(pattern_names)
            .chain(rest.iter().flat_map(|p| pattern_names(p)))
            .collect(),
        _ => vec![],
    }
}

impl<'a> Context<'a> {
    pub fn error(&self, span: Range, code: &'static str, msg: impl Into<String>) -> Diagnostic {
        self.program.error(&self.path, span, "run", code, msg)
    }
    fn require_bool(&self, v: Value, span: Range) -> EvalResult<bool> {
        if let Value::Bool(b) = v {
            Ok(b)
        } else {
            Err(self.error(span, "type", "condition requires Bool").into())
        }
    }
    fn function(&self, body: FunctionBody, env: &Env) -> Value {
        Value::Fn(Rc::new(Function {
            body,
            env: env.capture(),
            path: self.path.clone(),
        }))
    }
    fn scoped(&mut self, stmts: &Block, env: &Env) -> EvalResult<Value> {
        let result = self.block(stmts, env);
        env.release_local_cycle();
        result
    }
    fn block(&mut self, stmts: &Block, env: &Env) -> EvalResult<Value> {
        self.declarations(stmts, env);
        let mut last = Value::Unit;
        for stmt in stmts {
            last = self.stmt(stmt, env)?;
        }
        Ok(last)
    }
    fn declarations(&self, stmts: &Block, env: &Env) {
        // A module's bindings have stable identities, even before their
        // initializers execute. In a local block only function names are hoisted.
        let module = env.0.fixed.get();
        fn unexport(stmt: &Stmt) -> &S {
            if let S::Export(inner) = &stmt.kind {
                &inner.kind
            } else {
                &stmt.kind
            }
        }
        let function_block = stmts.iter().any(|s| matches!(unexport(s), S::Fn { .. }));
        if !function_block && !module {
            return;
        }
        for stmt in stmts {
            match unexport(stmt) {
                S::Fn {
                    name,
                    extension: false,
                    ..
                } => {
                    env.reserve(name, false, true);
                }
                S::Type(name, _, def) => {
                    let id = format!("{}::{name}", self.path);
                    let mut tags = Vec::new();
                    if let TypeDef::Variant(ctors) = def {
                        for (tag, args) in ctors {
                            let v = if args.is_empty() {
                                Value::Variant(id.clone(), tag.clone(), vec![])
                            } else {
                                Value::Ctor(id.clone(), tag.clone(), args.len())
                            };
                            env.bind(tag, v, false);
                            tags.push(tag.clone());
                        }
                    }
                    env.0.types.borrow_mut().insert(name.clone(), (id, tags));
                }
                _ => {}
            }
        }
        let visible = if module {
            env.clone()
        } else {
            env.snapshot().child()
        };
        for stmt in stmts {
            match unexport(stmt) {
                S::Let(p, ..) | S::Expect(p, _) => {
                    for n in pattern_names(p) {
                        let b = env.reserve(&n, false, module);
                        if !module {
                            visible.0.names.borrow_mut().insert(n, b);
                        }
                    }
                }
                S::Var(n, _, _) => {
                    let b = env.reserve(n, true, module);
                    if !module {
                        visible.0.names.borrow_mut().insert(n.clone(), b);
                    }
                }
                S::Fn {
                    name,
                    params,
                    body,
                    extension,
                    ..
                } => {
                    let f =
                        self.function(FunctionBody::Lambda(params.clone(), body.clone()), &visible);
                    if *extension {
                        env.0.methods.borrow_mut().insert(name.clone(), f);
                    } else {
                        env.bind(name, f, false);
                    }
                }
                _ => {}
            }
        }
    }
    fn observe(&mut self, s: &Stmt, env: &Env) -> EvalResult<()> {
        match self.observer.as_mut() {
            Some(Observer::Native(callback)) => callback(
                &crate::Span::new(&self.path, &self.program.sources[&self.path], s.span),
                env,
            ),
            Some(Observer::Debug(cursor)) => {
                if let Some(stop) = cursor.before_statement(&self.path, s, env) {
                    return Err(Signal::DebugStop(stop));
                }
            }
            None => {}
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt, env: &Env) -> EvalResult<Value> {
        self.observe(s, env)?;
        match &s.kind {
            S::Export(s) => return self.stmt(s, env),
            S::Type(..) | S::Fn { .. } => {}
            S::Let(p, .., expr) | S::Expect(p, expr) => {
                let v = self.eval(expr, env)?;
                self.must_bind(p, &v, env)?;
            }
            S::Var(n, _, expr) => {
                let v = self.eval(expr, env)?;
                env.bind(n, v, true);
            }
            S::Part(label, expr) => {
                let v = self.eval(expr, env)?;
                let val = v.encode().ok_or_else(|| {
                    self.error(expr.span, "type", "part result must be printable")
                })?;
                self.parts.push(json!({"label":label,"value":val}));
            }
            S::Assign(lhs, op, rhs) => self.assign(lhs, op, rhs, env)?,
            S::Expr(expr) => return self.eval(expr, env),
            S::Discard(expr) => {
                self.eval(expr, env)?;
            }
            S::While(test, body) => loop {
                let b = self.eval(test, env)?;
                if !self.require_bool(b, test.span)? {
                    break;
                }
                match self.scoped(body, &env.child()) {
                    Err(Signal::Break) => break,
                    Err(Signal::Continue) => {}
                    result => {
                        result?;
                    }
                }
                // The loop condition is executable even when its body is empty.
                if matches!(self.observer, Some(Observer::Debug(_))) {
                    self.observe(s, env)?;
                }
            },
            S::For {
                skip,
                pat,
                domain,
                body,
            } => {
                let vals = self.eval(domain, env)?;
                let mut first = true;
                for v in self.iter(&vals, domain.span)? {
                    if matches!(self.observer, Some(Observer::Debug(_))) {
                        if !first {
                            self.observe(s, env)?;
                        }
                        first = false;
                    }
                    let scope = env.child();
                    if !self.bind_pattern(pat, &v, &scope)? {
                        if *skip {
                            continue;
                        } else {
                            return Err(self.no_match(pat.span, &v));
                        }
                    }
                    match self.scoped(body, &scope) {
                        Err(Signal::Break) => break,
                        Err(Signal::Continue) => continue,
                        result => {
                            result?;
                        }
                    }
                }
            }
            S::Return(e) => return Err(Signal::Return(self.eval(e, env)?)),
            S::Break => return Err(Signal::Break),
            S::Continue => return Err(Signal::Continue),
            S::Yield(e) => {
                let v = self.eval(e, env)?;
                if let Some(ys) = self.yields.last_mut() {
                    ys.push(v);
                } else {
                    return Err(self
                        .error(s.span, "requirement", "yield outside collect")
                        .into());
                }
            }
        }
        Ok(Value::Unit)
    }
    fn no_match(&self, span: Range, v: &Value) -> Signal {
        let mut diagnostic = self.error(span, "match", format!("no pattern matched {v:?}"));
        if let Value::Text(text, Some(origin)) = v {
            diagnostic.data = Some(crate::DataSpan::new(
                &origin.path,
                &origin.source,
                [origin.offset, origin.offset + text.len()],
                vec!["matching pattern".to_owned()],
            ));
        }
        diagnostic.into()
    }
    fn must_bind(&mut self, p: &Pat, v: &Value, env: &Env) -> EvalResult<()> {
        if self.bind_pattern(p, v, env)? {
            Ok(())
        } else {
            Err(self.no_match(p.span, v))
        }
    }
    fn bind_pattern(&mut self, p: &Pat, v: &Value, env: &Env) -> EvalResult<bool> {
        Ok(match &p.kind {
            P::Wildcard => true,
            P::Name(n) => {
                env.bind(n, v.clone(), false);
                true
            }
            P::Lit(l) => &literal(l) == v,
            P::Tuple(ps) => {
                if let Value::Tuple(xs) = v {
                    self.bind_all(ps, xs, env)?
                } else {
                    false
                }
            }
            P::Record(names) => {
                if let Value::Record(_, fields) = v {
                    for n in names {
                        if let Some(x) = fields.get(n) {
                            env.bind(n, x.clone(), false)
                        } else {
                            return Ok(false);
                        }
                    }
                    true
                } else {
                    false
                }
            }
            P::List(ps, rest) => {
                if let Value::List(xs) = v {
                    if xs.len() < ps.len() || (xs.len() != ps.len() && rest.is_none()) {
                        false
                    } else if !self.bind_all(ps, &xs[..ps.len()], env)? {
                        false
                    } else if let Some(r) = rest {
                        self.bind_pattern(r, &Value::List(Rc::new(xs[ps.len()..].to_vec())), env)?
                    } else {
                        true
                    }
                } else {
                    false
                }
            }
            P::Apply(n, ps) => {
                let f = self.name(n, env, p.span)?;
                match f {
                    Value::Variant(id, tag, _) | Value::Ctor(id, tag, _) => {
                        if let Value::Variant(vid, vtag, args) = v {
                            id == *vid && tag == *vtag && self.bind_all(ps, args, env)?
                        } else {
                            false
                        }
                    }
                    Value::Grammar(g) => {
                        if let Value::Text(text, path) = v {
                            if let Some(cap) =
                                crate::grammar::recognize(self, &g, text, path.as_ref(), p.span)?
                            {
                                if ps.is_empty() {
                                    cap == Value::Unit
                                } else {
                                    ps.len() == 1 && self.bind_pattern(&ps[0], &cap, env)?
                                }
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    }
                    f => {
                        let val = self.call(f, vec![v.clone()], p.span)?;
                        ps.len() == 1 && self.bind_pattern(&ps[0], &val, env)?
                    }
                }
            }
        })
    }
    fn bind_all(&mut self, ps: &[Pat], vs: &[Value], env: &Env) -> EvalResult<bool> {
        if ps.len() != vs.len() {
            return Ok(false);
        }
        for (p, v) in ps.iter().zip(vs) {
            if !self.bind_pattern(p, v, env)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn arms(&mut self, arms: &[Arm], v: &Value, env: &Env, span: Range) -> EvalResult<Value> {
        for (pat, body) in arms {
            let scope = env.child();
            if self.bind_pattern(pat, v, &scope)? {
                return self.scoped(body, &scope);
            }
        }
        Err(self.no_match(span, v))
    }
    fn name(&self, n: &str, env: &Env, span: Range) -> EvalResult<Value> {
        env.get(n)
            .or_else(|| {
                (self.path.starts_with("std/") && crate::builtins::primitive(n))
                    .then(|| Value::Primitive(n.to_owned()))
            })
            .ok_or_else(|| {
                self.error(span, "requirement", format!("binding {n} is uninitialized"))
                    .into()
            })
    }
    pub fn call(&mut self, fun: Value, args: Vec<Value>, site: Range) -> EvalResult<Value> {
        match fun {
            Value::Ctor(id, tag, n) if n == args.len() => Ok(Value::Variant(id, tag, args)),
            Value::Primitive(name) => crate::builtins::invoke(self, &name, args, site),
            Value::Mutator(bound) => self.mutate_bound(&bound, args, site),
            Value::Method(receiver, function) => {
                let mut bound = vec![(*receiver).clone()];
                bound.extend(args);
                self.call((*function).clone(), bound, site)
            }
            Value::Fn(f) => {
                let caller = std::mem::replace(&mut self.path, f.path.clone());
                let caller_yields = std::mem::take(&mut self.yields);
                let scope = f.env.child();
                let result = (|| match &f.body {
                    FunctionBody::Lambda(params, body) if params.len() == args.len() => {
                        for ((pat, _), arg) in params.iter().zip(args) {
                            self.must_bind(pat, &arg, &scope)?;
                        }
                        self.scoped(body, &scope)
                    }
                    FunctionBody::Match(arms, span) if args.len() == 1 => {
                        self.arms(arms, &args[0], &scope, *span)
                    }
                    _ => Err(self.error([0, 0], "type", "function arity mismatch").into()),
                })();
                self.yields = caller_yields;
                self.path = caller;
                match result {
                    Err(Signal::Return(v)) => Ok(v),
                    other => other,
                }
            }
            _ => Err(self
                .error(site, "type", "expected callable with matching arity")
                .into()),
        }
    }
    pub fn eval(&mut self, e: &Expr, env: &Env) -> EvalResult<Value> {
        let site = e.span;
        Ok(match &e.kind {
            E::Lit(l) => literal(l),
            E::Name(n) => self.name(n, env, site)?,
            E::Tuple(xs) => Value::Tuple(self.eval_many(xs, env)?),
            E::List(xs) => Value::List(Rc::new(self.eval_many(xs, env)?)),
            E::Record(None, fs) if fs.is_empty() => Value::Map(Rc::default()),
            E::Record(n, fs) => {
                let mut fields = BTreeMap::new();
                for (name, expr) in fs {
                    fields.insert(name.clone(), self.eval(expr, env)?);
                }
                let id = n.as_ref().map(|n| {
                    env.ty(n)
                        .map(|(id, _)| id)
                        .unwrap_or_else(|| format!("{}::{n}", self.path))
                });
                Value::Record(id, fields)
            }
            E::Resource(raw) => {
                let path =
                    crate::resolve(&self.path, raw).map_err(|m| self.error(site, "resource", m))?;
                let text = (self.resource)(&path).ok_or_else(|| {
                    self.error(site, "resource", format!("missing resource {path}"))
                })?;
                let origin = TextOrigin {
                    path: Rc::from(path),
                    source: Rc::from(text.as_str()),
                    offset: 0,
                };
                Value::Text(text, Some(origin))
            }
            E::Unary(op, x) => {
                let v = self.eval(x, env)?;
                match (op.as_str(), v) {
                    ("-", Value::Int(n)) => Value::Int(-n),
                    ("not", Value::Bool(b)) => Value::Bool(!b),
                    _ => {
                        return Err(self
                            .error(site, "type", format!("invalid operand for {op}"))
                            .into())
                    }
                }
            }
            E::Binary(op, a, b) => {
                let a = self.eval(a, env)?;
                match (op.as_str(), &a) {
                    ("and", Value::Bool(false)) => Value::Bool(false),
                    ("or", Value::Bool(true)) => Value::Bool(true),
                    _ => {
                        let b = self.eval(b, env)?;
                        self.binary(op, a, b, site)?
                    }
                }
            }
            E::Call(f, args) => {
                let f = match &f.kind {
                    E::Field(receiver, name) => {
                        self.field(receiver, name, Some(args), env, f.span)?
                    }
                    _ => self.eval(f, env)?,
                };
                let args = self.eval_args(args, env)?;
                self.call(f, args, site)?
            }
            E::Field(base, n) => self.field(base, n, None, env, site)?,
            E::Index(base, key, default) => {
                let base = self.eval(base, env)?;
                let k = self.eval(key, env)?;
                match self.lookup_index(&base, &k, site)? {
                    Some(v) => v,
                    None => match default {
                        Some(f) => self.eval(f, env)?,
                        None => return Err(self.missing_key(&k, site)),
                    },
                }
            }
            E::Unwrap(x) => match self.eval(x, env)? {
                Value::Variant(_, tag, mut args) if tag == "Some" && args.len() == 1 => {
                    args.remove(0)
                }
                _ => return Err(self.error(site, "requirement", "cannot unwrap None").into()),
            },
            E::Lambda(p, body) => self.function(FunctionBody::Lambda(p.clone(), body.clone()), env),
            E::If(test, yes, no) => {
                let cond = self.eval(test, env)?;
                if self.require_bool(cond, test.span)? {
                    let v = self.scoped(yes, &env.child())?;
                    if no.is_some() {
                        v
                    } else {
                        Value::Unit
                    }
                } else if let Some(body) = no {
                    self.scoped(body, &env.child())?
                } else {
                    Value::Unit
                }
            }
            E::Collect(body) => {
                self.yields.push(vec![]);
                let result = self.scoped(body, &env.child());
                let ys = self.yields.pop().unwrap();
                result?;
                Value::List(Rc::new(ys))
            }
            E::Match(None, arms) => self.function(FunctionBody::Match(arms.clone(), site), env),
            E::Match(Some(subject), arms) => {
                let v = self.eval(subject, env)?;
                self.arms(arms, &v, env, site)?
            }
            E::Grammar(rules) => Value::Grammar(Rc::new(FrozenGrammar {
                rules: rules.clone(),
                env: env.capture(),
                module: self.path.clone(),
            })),
            E::Parse { scan, text, seq } => {
                if let Value::Text(text, path) = self.eval(text, env)? {
                    crate::grammar::parse(self, env, seq, &text, path.as_ref(), *scan, site)?
                } else {
                    return Err(self
                        .error(site, "type", "parse or scan requires Text")
                        .into());
                }
            }
            E::Query {
                op,
                pat,
                domain,
                filter,
                term,
            } => {
                let xs = self.eval(domain, env)?;
                let mut n = BigInt::from(0);
                for v in self.iter(&xs, domain.span)? {
                    let scope = env.child();
                    self.must_bind(pat, &v, &scope)?;
                    let included = if let Some(cond) = filter {
                        let b = self.eval(cond, &scope)?;
                        self.require_bool(b, cond.span)?
                    } else {
                        true
                    };
                    match op.as_str() {
                        "any" if included => return Ok(Value::Bool(true)),
                        "all" if !included => return Ok(Value::Bool(false)),
                        "count" if included => n += 1,
                        "sum" if included => {
                            if let Some(x) = term {
                                if let Value::Int(i) = self.eval(x, &scope)? {
                                    n += i
                                } else {
                                    return Err(self
                                        .error(x.span, "type", "summand must be Int")
                                        .into());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                match op.as_str() {
                    "all" => Value::Bool(true),
                    "any" => Value::Bool(false),
                    _ => Value::Int(n),
                }
            }
            E::Graph { directed, edges } => {
                let mut graph = IndexMap::<Value, IndexSet<Value>>::new();
                for (v, w) in edges {
                    let a = self.eval(v, env)?;
                    graph.entry(a.clone()).or_default();
                    if let Some(w) = w {
                        let b = self.eval(w, env)?;
                        graph.entry(b.clone()).or_default();
                        graph.get_mut(&a).unwrap().insert(b.clone());
                        if !directed {
                            graph.get_mut(&b).unwrap().insert(a);
                        }
                    }
                }
                Value::Graph(Rc::new(graph))
            }
        })
    }
    fn eval_many(&mut self, xs: &[Expr], env: &Env) -> EvalResult<Vec<Value>> {
        xs.iter().map(|x| self.eval(x, env)).collect()
    }
    fn eval_args(&mut self, xs: &[Arg], env: &Env) -> EvalResult<Vec<Value>> {
        xs.iter().map(|(_, x)| self.eval(x, env)).collect()
    }
    fn binary(&self, op: &str, a: Value, b: Value, span: Range) -> EvalResult<Value> {
        use Value::*;
        Ok(match (op, &a, &b) {
            ("==", _, _) => Bool(a == b),
            ("!=", _, _) => Bool(a != b),
            ("and", Bool(x), Bool(y)) => Bool(*x && *y),
            ("or", Bool(x), Bool(y)) => Bool(*x || *y),
            ("..", Int(a), Int(b)) => Range(a.clone(), b.clone()),
            ("+", Int(x), Int(y)) => Int(x + y),
            ("-", Int(x), Int(y)) => Int(x - y),
            ("*", Int(x), Int(y)) => Int(x * y),
            ("+", Tuple(a), Tuple(b)) if a.len() == 2 && b.len() == 2 => Tuple(vec![
                self.binary("+", a[0].clone(), b[0].clone(), span)?,
                self.binary("+", a[1].clone(), b[1].clone(), span)?,
            ]),
            ("div" | "%", Int(x), Int(y)) => {
                if *y == BigInt::from(0) {
                    return Err(self
                        .error(
                            span,
                            "arithmetic",
                            format!("{op} requires a nonzero divisor, got 0"),
                        )
                        .into());
                }
                let (mut q, mut r) = (x / y, x % y);
                if r != BigInt::from(0) && (r.sign() != y.sign()) {
                    q -= 1;
                    r += y;
                }
                if op == "div" {
                    Int(q)
                } else {
                    Int(r)
                }
            }
            ("<" | "<=" | ">" | ">=", _, _) => {
                let c = a
                    .order(&b)
                    .ok_or_else(|| self.error(span, "type", "values have no common ordering"))?;
                Bool(match op {
                    "<" => c.is_lt(),
                    "<=" => c.is_le(),
                    ">" => c.is_gt(),
                    _ => c.is_ge(),
                })
            }
            ("in", _, collection) => {
                Bool(crate::builtins::contains(collection, &a).ok_or_else(|| {
                    self.error(span, "type", "membership requires a compatible collection")
                })?)
            }
            _ => {
                return Err(self
                    .error(
                        span,
                        "type",
                        format!("operation {op} is undefined on {a:?} and {b:?}"),
                    )
                    .into())
            }
        })
    }
    pub fn iter<'v>(
        &self,
        v: &'v Value,
        site: Range,
    ) -> EvalResult<Box<dyn Iterator<Item = Value> + 'v>> {
        // The evaluated domain owns a snapshot. In particular a vast range
        // consumes constant space and can terminate after its first element.
        Ok(match v {
            Value::List(xs) => Box::new(xs.iter().cloned()),
            Value::Text(t, _) => Box::new(t.chars().map(Value::Char)),
            Value::Set(xs) => Box::new(xs.iter().cloned()),
            Value::Map(m) => Box::new(
                m.iter()
                    .map(|(k, v)| Value::Tuple(vec![k.clone(), v.clone()])),
            ),
            Value::Range(start, end) => {
                let mut next = start.clone();
                Box::new(std::iter::from_fn(move || {
                    if next >= *end {
                        return None;
                    }
                    let current = next.clone();
                    next += 1;
                    Some(Value::Int(current))
                }))
            }
            _ => return Err(self.error(site, "type", "expected iterable value").into()),
        })
    }
}
