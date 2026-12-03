use crate::{ast::*, Diagnostic, Program};
use indexmap::IndexMap;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::Zero;
use serde_json::{json, Value as Json};
use std::{
    cell::RefCell,
    cmp::Ordering,
    collections::BTreeMap,
    fmt,
    hash::{Hash, Hasher},
    rc::Rc,
};

mod array;
pub mod debug;
pub use array::ArrayStorage;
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
    types: RefCell<BTreeMap<String, String>>,
}
#[derive(Clone)]
struct Binding {
    cell: Rc<RefCell<Value>>,
    mutable: bool,
}
impl Binding {
    fn value(&self) -> Option<Value> {
        match &*self.cell.borrow() {
            Value::Uninitialized => None,
            v => Some(v.clone()),
        }
    }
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
        self.lookup(name)?.value()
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
    fn ty(&self, name: &str) -> Option<String> {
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
        if !name.contains('#')
            && name
                .split_once('/')
                .is_some_and(|(base, _)| methods.contains_key(base))
        {
            return None;
        }
        self.0.parent.as_ref()?.method(name)
    }
    fn import_checked(&self, names: &crate::RuntimeNames, source: &Self) {
        self.0.types.borrow_mut().extend(names.types.clone());
        let mut values = self.0.names.borrow_mut();
        for name in &names.values {
            values.insert(name.clone(), source.lookup(name).expect("checked value binding"));
        }
        let mut methods = self.0.methods.borrow_mut();
        for name in &names.methods {
            methods.insert(name.clone(), source.method(name).expect("checked method binding"));
        }
    }

}

#[derive(Clone)]
pub struct Function {
    body: FunctionBody,
    defaults: RefCell<BTreeMap<usize, Value>>,
    env: Env,
    path: String,
}
#[derive(Clone)]
enum FunctionBody {
    Lambda(Vec<Param>, Block),
    Match(Vec<Arm>, Range),
    Pattern(Vec<Rule>, Range),
}

impl Value {
    pub(crate) fn pattern_driver(&self) -> Option<&Value> {
        match self {
            Value::Record(Some(id), fields) if id == crate::PATTERN_TYPE => fields.get("run"),
            _ => None,
        }
    }

    pub(crate) fn pattern_site(&self) -> Option<(&str, Range)> {
        if let Value::Fn(f) = self {
            if let FunctionBody::Pattern(_, site) = &f.body {
                return Some((&f.path, *site));
            }
        }
        None
    }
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

enum Traversal {
    Storage(Box<dyn Iterator<Item = Value>>),
    Function(Value),
}
impl Traversal {
    fn next(&mut self, ctx: &mut Context<'_>, site: Range) -> EvalResult<Option<Value>> {
        match self {
            Self::Storage(items) => Ok(items.next()),
            Self::Function(cursor) => match ctx.call(cursor.clone(), vec![], site)? {
                Value::Variant(_, tag, mut args) if tag == "Some" && args.len() == 1 => {
                    Ok(args.pop())
                }
                Value::Variant(_, tag, args) if tag == "None" && args.is_empty() => Ok(None),
                _ => Err(ctx.error(site, "type", "cursor must return Option").into()),
            },
        }
    }
}

pub struct StorageCursor {
    next: RefCell<Box<dyn Iterator<Item = Value>>>,
    some: Value,
    none: Value,
}
pub struct BoundMethod {
    receiver: Value,
    function: Value,
    plan: Option<Vec<crate::ArgumentSource>>,
}

#[derive(Clone)]
pub enum Value {
    Uninitialized,
    Unit,
    Bool(bool),
    Int(BigInt),
    Char(char),
    PatternInput(Rc<crate::grammar::Cursor>),
    Tuple(Vec<Value>),
    Array(Rc<ArrayStorage>),
    OrderedMap(Rc<IndexMap<Value, Value>>),
    Record(Option<String>, BTreeMap<String, Value>),
    Variant(String, String, Vec<Value>),
    Fn(Rc<Function>),
    Ctor(String, String, usize),
    Primitive(String),
    Cursor(Rc<StorageCursor>),
    Method(Rc<BoundMethod>),
    Mutator(Rc<places::BoundMutation>),
}
pub enum Signal {
    Mismatch(crate::grammar::Mismatch),
    Fault(Diagnostic),
    DebugStop(Json),
    Return(Value),
    Break,
    Continue,
    Leave(usize),
}
impl From<Diagnostic> for Signal {
    fn from(e: Diagnostic) -> Self {
        Self::Fault(e)
    }
}
pub type EvalResult<T> = Result<T, Signal>;

enum Observer<'a> {
    Native(
        &'a dyn Fn(&crate::Span, &Env),
        BTreeMap<&'a str, BTreeMap<Range, crate::Span>>,
    ),
    Debug(debug::Cursor<'a>),
}

pub struct Context<'a> {
    pub program: &'a Program,
    pub path: String,
    resource: &'a dyn Fn(&str) -> Option<String>,
    observer: Option<Observer<'a>>,
    modules: BTreeMap<String, Env>,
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
    run_inner(
        program,
        resource,
        observer.map(|f| Observer::Native(f, BTreeMap::new())),
    )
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
        modules: BTreeMap::new(),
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
                .get(crate::PRELUDE_PATH)
                .cloned()
                .unwrap_or_else(|| Env::root(&heap))
        };
        let env = parent.child();
        ctx.modules.insert(path.clone(), env.clone());
        env.0.fixed.set(true);
        let published = Env::root(&heap);
        let layout = &program.layouts[path];
        for (target, names) in &layout.imports {
            env.import_checked(names, &exports[target]);
        }
        if let Err(signal) = ctx.block(&module.body, &env) {
            return match signal {
                Signal::Fault(d) => Err(d),
                Signal::DebugStop(stop) => Ok(json!({"paused": stop})),
                _ => Err(ctx.error([0, 0], "requirement", "control escaped its enclosing block")),
            };
        }
        published.0.prelude_exports.set(path == crate::PRELUDE_PATH);
        published.import_checked(&layout.exports, &env);
        exports.insert(path.clone(), published);
    }
    Ok(json!({"parts":ctx.parts}))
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
            defaults: RefCell::new(BTreeMap::new()),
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
        let function_block = stmts.iter().any(|s| matches!(s.unexported().kind, S::Fn { .. }));
        if !function_block && !module {
            return;
        }
        for stmt in stmts {
            match &stmt.unexported().kind {
                S::Fn {
                    name,
                    extension: false,
                    ..
                } => {
                    env.reserve(name, false, true);
                }
                S::Type(name, _, def) => {
                    let id = format!("{}::{name}", self.path);
                    if let TypeDef::Variant(ctors) = def {
                        for (tag, args) in ctors {
                            let v = if args.is_empty() {
                                Value::Variant(id.clone(), tag.clone(), vec![])
                            } else {
                                Value::Ctor(id.clone(), tag.clone(), args.len())
                            };
                            env.bind(tag, v, false);
                        }
                    }
                    env.0.types.borrow_mut().insert(name.clone(), id);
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
            match &stmt.unexported().kind {
                S::Let(p, ..) | S::Expect(p, _) => {
                    p.visit_bindings(false, &mut |n, _| {
                        let b = env.reserve(n, false, module);
                        if !module {
                            visible.0.names.borrow_mut().insert(n.to_owned(), b);
                        }
                    });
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
        if s.generated {
            return Ok(());
        }
        match self.observer.as_mut() {
            Some(Observer::Native(callback, cache)) => {
                // A loop may visit the same immutable source range millions of times.
                let (path, source) = self.program.sources.get_key_value(&self.path).unwrap();
                let spans = cache.entry(path).or_default();
                callback(
                    spans
                        .entry(s.span)
                        .or_insert_with(|| crate::Span::new(path, source, s.span)),
                    env,
                );
            }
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
            S::Concept(..) | S::Type(..) => {}
            S::Fn {
                name,
                params,
                extension,
                ..
            } => {
                if params.iter().any(|param| param.default.is_some()) {
                    let function = if *extension {
                        env.method(name)
                    } else {
                        env.get(name)
                    };
                    let Some(Value::Fn(function)) = function else {
                        unreachable!("hoisted function")
                    };
                    let mut defaults = BTreeMap::new();
                    for (slot, param) in params.iter().enumerate() {
                        if let Some(default) = &param.default {
                            defaults.insert(slot, self.eval(default, env)?);
                        }
                    }
                    *function.defaults.borrow_mut() = defaults;
                }
            }
            S::Let(p, .., expr) | S::Expect(p, expr) => {
                let v = self.eval(expr, env)?;
                self.must_bind(p, v, env)?;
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
            S::While(subject, body, pattern) => loop {
                let value = self.eval(subject, env)?;
                let scope = env.child();
                let matched = match pattern {
                    Some(pat) => self.bind_pattern(pat, &value, &scope)?,
                    None => self.require_bool(value, subject.span)?,
                };
                if !matched {
                    break;
                }
                match self.scoped(body, &scope) {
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
                target,
                skip,
                pat,
                domain,
                body,
            } => {
                let vals = self.eval(domain, env)?;
                let mut first = true;
                let mut traversal = self.traversal(vals, domain.span)?;
                while let Some(v) = traversal.next(self, domain.span)? {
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
                        Err(Signal::Leave(id)) if *target == Some(id) => break,
                        Err(Signal::Break) if target.is_none() => break,
                        Err(Signal::Continue) if target.is_none() => continue,
                        result => {
                            result?;
                        }
                    }
                }
            }
            S::Return(e) => return Err(Signal::Return(self.eval(e, env)?)),
            S::Leave(id) => return Err(Signal::Leave(*id)),
            S::Break => return Err(Signal::Break),
            S::Continue => return Err(Signal::Continue),
        }
        Ok(Value::Unit)
    }
    fn no_match(&self, span: Range, v: &Value) -> Signal {
        let mut diagnostic = self.error(span, "match", format!("no pattern matched {v:?}"));
        if let Some((text, Some(origin))) = v.as_text() {
            diagnostic.data = Some(crate::DataSpan::new(
                &origin.path,
                &origin.source,
                [origin.offset, origin.offset + text.len()],
                vec!["matching pattern".to_owned()],
            ));
        }
        diagnostic.into()
    }
    fn must_bind(&mut self, p: &Pat, v: Value, env: &Env) -> EvalResult<()> {
        if let P::Name(name) = &p.kind {
            env.bind(name, v, false);
            Ok(())
        } else if self.bind_pattern(p, &v, env)? {
            Ok(())
        } else {
            Err(self.no_match(p.span, &v))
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
                if let Some(fields) = self.visible_fields(v) {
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
                let Value::Array(xs) = v else {
                    return Ok(false);
                };
                if xs.len() < ps.len()
                    || (rest.is_none() && xs.len() != ps.len())
                    || !self.bind_all(ps, &xs[..ps.len()], env)?
                {
                    return Ok(false);
                }
                match rest.as_deref() {
                    None
                    | Some(Pat {
                        kind: P::Wildcard, ..
                    }) => true,
                    Some(tail) if ps.is_empty() => self.bind_pattern(tail, v, env)?,
                    Some(tail) => {
                        self.bind_pattern(tail, &Value::array(xs[ps.len()..].to_vec()), env)?
                    }
                }
            }
            P::Apply(n, ps) => {
                let f = self.name(n, env, p.span)?;
                if let Some(driver) = f.pattern_driver() {
                    let Some((text, origin)) = v.as_text() else {
                        return Ok(false);
                    };
                    let Some(capture) =
                        crate::grammar::recognize(self, driver, text, origin, p.span)?
                    else {
                        return Ok(false);
                    };
                    return match ps.as_slice() {
                        [] => Ok(capture == Value::Unit),
                        [pattern] => self.bind_pattern(pattern, &capture, env),
                        _ => Ok(false),
                    };
                }
                match f {
                    Value::Variant(id, tag, _) | Value::Ctor(id, tag, _) => {
                        if let Value::Variant(vid, vtag, args) = v {
                            id == *vid && tag == *vtag && self.bind_all(ps, args, env)?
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
        for Arm(pat, body, guard) in arms {
            let scope = env.child();
            if !self.bind_pattern(pat, v, &scope)? {
                continue;
            }
            if let Some(test) = guard {
                let value = self.eval(test, &scope)?;
                if !self.require_bool(value, test.span)? {
                    continue;
                }
            }
            return self.scoped(body, &scope);
        }
        Err(self.no_match(span, v))
    }
    // An uninitialized lexical binding shadows a same-spelled primitive.
    pub(crate) fn lexical(&self, n: &str, env: &Env, span: Range) -> EvalResult<Option<Value>> {
        env.lookup(n)
            .map(|b| self.read_binding(&b, n, span))
            .transpose()
    }
    fn read_binding(&self, binding: &Binding, n: &str, span: Range) -> EvalResult<Value> {
        binding.value().ok_or_else(|| self.uninitialized(n, span))
    }
    fn uninitialized(&self, n: &str, span: Range) -> Signal {
        self.error(span, "requirement", format!("binding {n} is uninitialized"))
            .into()
    }
    fn name(&self, n: &str, env: &Env, span: Range) -> EvalResult<Value> {
        self.lexical(n, env, span)?
            .or_else(|| {
                (crate::runtime_module(&self.path) && n.starts_with("__"))
                    .then(|| Value::Primitive(n.to_owned()))
            })
            .ok_or_else(|| self.uninitialized(n, span))
    }
    pub fn call(&mut self, fun: Value, args: Vec<Value>, site: Range) -> EvalResult<Value> {
        match fun {
            Value::Ctor(id, tag, n) if n == args.len() => Ok(Value::Variant(id, tag, args)),
            Value::Cursor(cursor) if args.is_empty() => {
                let item = cursor.next.borrow_mut().next();
                match item {
                    Some(v) => self.call(cursor.some.clone(), vec![v], site),
                    None => Ok(cursor.none.clone()),
                }
            }
            Value::Primitive(name) => crate::builtins::invoke(self, &name, args, site),
            Value::Mutator(bound) => self.mutate_bound(&bound, args, site),
            Value::Method(method) => {
                let mut bound =
                    Vec::with_capacity(1 + method.plan.as_ref().map_or(args.len(), Vec::len));
                bound.push(method.receiver.clone());
                match &method.plan {
                    Some(plan) => bound.extend(self.arrange_arguments(
                        &method.function,
                        &args,
                        plan,
                        1,
                        site,
                    )?),
                    None => bound.extend(args),
                }
                self.call(method.function.clone(), bound, site)
            }
            Value::Fn(f) => {
                let caller = std::mem::replace(&mut self.path, f.path.clone());
                let scope = f.env.child();
                let result = (|| match &f.body {
                    FunctionBody::Lambda(params, body) if params.len() == args.len() => {
                        for (param, arg) in params.iter().zip(args) {
                            self.must_bind(&param.pattern, arg, &scope)?;
                        }
                        self.scoped(body, &scope)
                    }
                    FunctionBody::Match(arms, span) if args.len() == 1 => {
                        self.arms(arms, &args[0], &scope, *span)
                    }
                    FunctionBody::Pattern(rules, _) => {
                        crate::grammar::run_rules(self, &f.env, rules, &args, site)
                    }
                    _ => Err(self.error([0, 0], "type", "function arity mismatch").into()),
                })();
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
            E::List(xs) => Value::array(self.eval_many(xs, env)?),
            E::Record(None, fs) if fs.is_empty() => Value::OrderedMap(Rc::default()),
            E::Record(n, fs) => {
                let mut fields = BTreeMap::new();
                for (name, expr) in fs {
                    fields.insert(name.clone(), self.eval(expr, env)?);
                }
                let id = n.as_ref().map(|n| {
                    if n.contains("::") {
                        return n.clone();
                    }
                    env.ty(n).unwrap_or_else(|| format!("{}::{n}", self.path))
                });
                let id = id.and_then(|name| {
                    self.program
                        .type_aliases
                        .get(&name)
                        .cloned()
                        .unwrap_or(Some(name))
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
                Value::text(origin.source.clone(), Some(origin))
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
                let b = self.eval(b, env)?;
                self.binary(op, a, b, site)?
            }
            E::Call(f, args) => {
                let f = match &f.kind {
                    E::Field(receiver, name) => self.field(receiver, name, true, env, f.span)?,
                    _ => self.eval(f, env)?,
                };
                let mut args = self.eval_args(args, env)?;
                if let Some(order) = self
                    .program
                    .argument_orders
                    .get(&self.path)
                    .and_then(|orders| orders.get(&site[0]))
                    .and_then(|orders| orders.get(&site[1]))
                {
                    args = self.arrange_arguments(&f, &args, order, 0, site)?;
                }
                self.call(f, args, site).map_err(|mut signal| {
                    if let Signal::Fault(diagnostic) = &mut signal {
                        if (e.generated || !self.path.starts_with("std/"))
                            && matches!(diagnostic.code, "requirement" | "bounds" | "key")
                            && diagnostic.source.path.starts_with("std/")
                        {
                            diagnostic.source = crate::Span::new(
                                &self.path,
                                &self.program.sources[&self.path],
                                site,
                            );
                        }
                    }
                    signal
                })?
            }
            E::Field(base, n) => self.field(base, n, false, env, site)?,
            E::Index(base, key, default) => {
                let base = self.eval(base, env)?;
                let k = self.eval(key, env)?;
                match self.lookup_index(&base, &k, default.is_some(), site)? {
                    Some(v) => v,
                    None => match default {
                        Some(f) => self.eval(f, env)?,
                        None => return Err(self.missing_key(&k, site)),
                    },
                }
            }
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
            E::Block(body) => self.scoped(body, &env.child())?,
            E::Match(None, arms) => self.function(FunctionBody::Match(arms.clone(), site), env),
            E::Match(Some(subject), arms) => {
                let v = self.eval(subject, env)?;
                self.arms(arms, &v, env, site)?
            }
            E::Grammar(rules) => {
                let run = self.function(FunctionBody::Pattern(rules.clone(), site), env);
                Value::Record(
                    Some(crate::PATTERN_TYPE.into()),
                    BTreeMap::from([("run".into(), run)]),
                )
            }
        })
    }
    fn eval_many(&mut self, xs: &[Expr], env: &Env) -> EvalResult<Vec<Value>> {
        xs.iter().map(|x| self.eval(x, env)).collect()
    }
    fn arrange_arguments(
        &self,
        function: &Value,
        args: &[Value],
        plan: &[crate::ArgumentSource],
        offset: usize,
        site: Range,
    ) -> EvalResult<Vec<Value>> {
        plan.iter()
            .map(|source| match source {
                crate::ArgumentSource::Direct(index) => Ok(args[*index].clone()),
                crate::ArgumentSource::TupleItem(index, item) => {
                    let Value::Tuple(items) = &args[*index] else {
                        unreachable!("checked tuple argument");
                    };
                    Ok(items[*item].clone())
                }
                crate::ArgumentSource::RecordField(index, field) => {
                    let Value::Record(_, fields) = &args[*index] else {
                        unreachable!("checked record argument");
                    };
                    Ok(fields[field].clone())
                }
                crate::ArgumentSource::Default(slot) => {
                    self.default_argument(function, *slot + offset, site)
                }
            })
            .collect()
    }

    fn default_argument(&self, function: &Value, slot: usize, site: Range) -> EvalResult<Value> {
        let (callee, slot) = match function {
            Value::Method(method) => (&method.function, slot + 1),
            _ => (function, slot),
        };
        let Value::Fn(callee) = callee else {
            unreachable!("checked function default")
        };
        let value = callee.defaults.borrow().get(&slot).cloned();
        value.ok_or_else(|| {
            self.error(
                site,
                "requirement",
                "function default used before its declaration initialized",
            )
            .into()
        })
    }

    fn eval_args(&mut self, xs: &[Arg], env: &Env) -> EvalResult<Vec<Value>> {
        xs.iter().map(|(_, x)| self.eval(x, env)).collect()
    }
    fn binary(&mut self, op: &str, a: Value, b: Value, span: Range) -> EvalResult<Value> {
        use Value::*;
        Ok(match (op, &a, &b) {
            ("==", _, _) => Bool(a == b),
            ("!=", _, _) => Bool(a != b),
            ("+", Int(x), Int(y)) => Int(x + y),
            ("-", Int(x), Int(y)) => Int(x - y),
            ("*", Int(x), Int(y)) => Int(x * y),
            ("+", Tuple(a), Tuple(b)) if a.len() == 2 && b.len() == 2 => Tuple(vec![
                self.binary("+", a[0].clone(), b[0].clone(), span)?,
                self.binary("+", a[1].clone(), b[1].clone(), span)?,
            ]),
            ("div" | "%", Int(x), Int(y)) => {
                if y.is_zero() {
                    return Err(self
                        .error(
                            span,
                            "arithmetic",
                            format!("{op} requires a nonzero divisor, got 0"),
                        )
                        .into());
                }
                Int(if op == "div" {
                    x.div_floor(y)
                } else {
                    x.mod_floor(y)
                })
            }
            ("<" | "<=" | ">" | ">=", Record(..) | Variant(..), _) if a.as_text().is_none() => {
                let (receiver, other) = if matches!(op, ">" | "<=") {
                    (b, a)
                } else {
                    (a, b)
                };
                let method = self.checked_method(receiver, "@require/before", "before", span)?;
                let answer = self.call(method, vec![other], span)?;
                let before = self.require_bool(answer, span)?;
                Bool(if matches!(op, "<=" | ">=") {
                    !before
                } else {
                    before
                })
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
            ("in", _, Record(..) | Variant(..)) if b.as_text().is_none() => {
                let method = self.checked_method(b, "@require/contains", "contains", span)?;
                self.call(method, vec![a], span)?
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
    fn traversal(&mut self, domain: Value, site: Range) -> EvalResult<Traversal> {
        if domain.as_text().is_none() && matches!(domain, Value::Record(..) | Value::Variant(..)) {
            let method = self.checked_method(domain, "@require/iter", "iter", site)?;
            Ok(Traversal::Function(self.call(method, vec![], site)?))
        } else {
            Ok(Traversal::Storage(self.iter(domain, site)?))
        }
    }

    pub(crate) fn storage_cursor(
        &self,
        domain: Value,
        some: Value,
        none: Value,
        site: Range,
    ) -> EvalResult<Value> {
        Ok(Value::Cursor(Rc::new(StorageCursor {
            next: RefCell::new(self.iter(domain, site)?),
            some,
            none,
        })))
    }

    fn iter(&self, v: Value, site: Range) -> EvalResult<Box<dyn Iterator<Item = Value>>> {
        // Owning the original value preserves copy-on-write snapshots without
        // copying the collection or allocating the elements of a range.
        Ok(match (v.packed_sequence().map(|s| s.bytes.clone()), v) {
            (Some(text), _) => {
                let mut byte = 0;
                Box::new(std::iter::from_fn(move || {
                    let ch = text[byte..].chars().next()?;
                    byte += ch.len_utf8();
                    Some(Value::Char(ch))
                }))
            }
            (_, Value::Array(xs)) => Box::new((0..xs.len()).map(move |i| xs[i].clone())),
            (_, Value::OrderedMap(xs)) => Box::new((0..xs.len()).map(move |i| {
                let (k, v) = xs.get_index(i).unwrap();
                Value::Tuple(vec![k.clone(), v.clone()])
            })),
            _ => return Err(self.error(site, "type", "expected iterable value").into()),
        })
    }
}
