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
mod encoding;
pub use array::ArrayStorage;
mod lifetime;
mod places;
mod value;

#[derive(Clone, Default)]
pub struct Env(Rc<Frame>);
#[derive(Default)]
struct Frame {
    lifetime: lifetime::Lifetime,
    fixed: std::cell::Cell<bool>,
    prelude_exports: std::cell::Cell<bool>,
    snapshot: RefCell<std::rc::Weak<Frame>>,
    pending: RefCell<BTreeMap<String, Binding>>,
    parent: Option<Env>,
    names: RefCell<BTreeMap<String, Binding>>,
}
#[derive(Clone)]
struct Binding {
    cell: Rc<RefCell<Value>>,
    projection: Option<Rc<Vec<places::Segment>>>,
    mutable: bool,
}
impl Binding {
    fn value(&self) -> Option<Value> {
        match self.projected(&self.cell.borrow()) {
            Value::Uninitialized => None,
            v => Some(v.clone()),
        }
    }
    fn vacant(mutable: bool) -> Self {
        Self {
            cell: Rc::new(RefCell::new(Value::Uninitialized)),
            projection: None,
            mutable,
        }
    }
}
impl Env {
    fn install(&self, name: &str, binding: Binding) {
        *self.0.snapshot.borrow_mut() = std::rc::Weak::new();
        self.0.names.borrow_mut().insert(name.to_owned(), binding);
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
        self.install(name, binding);
    }
    fn reserve(&self, name: &str, mutable: bool, visible: &Env) {
        let b = Binding::vacant(mutable);
        self.0
            .pending
            .borrow_mut()
            .insert(name.to_owned(), b.clone());
        visible.install(name, b);
    }
    fn import_checked(&self, names: &std::collections::BTreeSet<String>, source: &Self) {
        debug_assert!(self.0.fixed.get());
        let mut values = self.0.names.borrow_mut();
        for name in names {
            let mut binding = source.lookup(name).expect("checked value binding");
            binding.mutable = false;
            values.insert(name.clone(), binding);
        }
    }
}

#[derive(Clone)]
pub struct Function {
    code: usize,
    defaults: RefCell<BTreeMap<usize, Value>>,
    env: Env,
    path: String,
}
#[derive(Clone, Copy)]
enum FunctionBody<'a> {
    Lambda(&'a [Param], &'a Block),
    Match(&'a Vec<Arm>, Range),
    Pattern(&'a Vec<Rule>, Range),
}

impl Value {
    pub(crate) fn pattern_driver(&self) -> Option<&Value> {
        match self {
            Value::Record(Some(id), fields) if id == crate::PATTERN_TYPE => fields.values().next(),
            _ => None,
        }
    }

    pub(crate) fn pattern_site(&self, ctx: &Context<'_>) -> Option<(&str, Range)> {
        if let Value::Fn(f) = self {
            if let Some(FunctionBody::Pattern(_, site)) = ctx.body(f) {
                return Some((&f.path, site));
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

impl Value {
    fn into_option(
        self,
        ctx: &Context<'_>,
        operation: &str,
        site: Range,
    ) -> EvalResult<Option<Value>> {
        match self {
            Self::Variant(_, tag, mut args) if tag == "Some" && args.len() == 1 => Ok(args.pop()),
            Self::Variant(_, tag, args) if tag == "None" && args.is_empty() => Ok(None),
            _ => Err(ctx
                .error(site, "type", format!("{operation} must return Option"))
                .into()),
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
            Self::Function(cursor) => ctx
                .call(cursor.clone(), vec![], site)?
                .into_option(ctx, "cursor", site),
        }
    }
}

pub struct StorageCursor {
    next: RefCell<Box<dyn Iterator<Item = Value>>>,
    some: Value,
    none: Value,
}
#[derive(Clone)]
pub struct BoundMethod {
    receiver: Value,
    function: Value,
    plan: Option<std::sync::Arc<[crate::ArgumentSource]>>,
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
    Record(Option<String>, Rc<BTreeMap<String, Value>>),
    Variant(String, String, Vec<Value>),
    Fn(Rc<Function>),
    Ctor(String, String, usize),
    Primitive(crate::Intrinsic),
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
    pub(crate) print_line: &'a dyn Fn(&str),
    pub(crate) pattern_input: Option<Rc<crate::grammar::Cursor>>,
    formatting: Vec<(usize, Value)>,
    observer: Option<Observer<'a>>,
    heap: Rc<lifetime::ScopeHeap>,
    code: IndexMap<*const (), FunctionBody<'a>>,
    extensions: Vec<Value>,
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
    run_buffered(
        program,
        resource,
        observer.map(|f| Observer::Native(f, BTreeMap::new())),
    )
}

/// Streams each completed print to the host, including output before a runtime fault.
pub fn run_with_output(
    program: &Program,
    resource: &dyn Fn(&str) -> Option<String>,
    print_line: &dyn Fn(&str),
) -> Result<Json, Diagnostic> {
    run_inner(program, resource, None, print_line)
}

fn run_buffered<'a>(
    program: &'a Program,
    resource: &'a dyn Fn(&str) -> Option<String>,
    observer: Option<Observer<'a>>,
) -> Result<Json, Diagnostic> {
    let lines = RefCell::new(Vec::new());
    let result = run_inner(program, resource, observer, &|s| {
        lines.borrow_mut().push(s.to_owned())
    });
    let lines = lines.into_inner();
    if lines.is_empty() {
        return result;
    }
    match result {
        Ok(mut report) => {
            report["printed"] = json!(lines);
            Ok(report)
        }
        Err(mut diagnostic) => {
            diagnostic.printed = lines;
            Err(diagnostic)
        }
    }
}

fn run_inner<'a>(
    program: &'a Program,
    resource: &'a dyn Fn(&str) -> Option<String>,
    observer: Option<Observer<'a>>,
    print_line: &'a dyn Fn(&str),
) -> Result<Json, Diagnostic> {
    let heap = Rc::new(lifetime::ScopeHeap::default());
    let mut ctx = Context {
        observer,
        print_line,
        program,
        path: program.entry.clone(),
        resource,
        pattern_input: None,
        formatting: vec![],
        heap: heap.clone(),
        code: IndexMap::new(),
        extensions: vec![
            Value::Uninitialized;
            program.layouts.values().map(|m| m.extensions.len()).sum()
        ],
        parts: Vec::new(),
    };
    // Explicit imports already name exactly the checked value bindings.
    // Only the implicit prelude needs a filtered parent frame.
    let mut modules = BTreeMap::new();
    let prelude = Env::root(&heap);
    prelude.0.prelude_exports.set(true);
    for path in &program.order {
        ctx.path = path.clone();
        let module = &program.modules[path];
        let parent = if path.starts_with("std/") {
            Env::root(&heap)
        } else {
            prelude.clone()
        };
        let env = parent.child();
        env.0.fixed.set(true);
        let layout = &program.layouts[path];
        for (target, names) in &layout.imports {
            env.import_checked(names, &modules[target.as_str()]);
        }
        if let Err(signal) = ctx.block(&module.body, &env) {
            return match signal {
                Signal::Fault(d) => Err(d),
                Signal::DebugStop(stop) => Ok(json!({"paused": stop})),
                _ => Err(ctx.error([0, 0], "requirement", "control escaped its enclosing block")),
            };
        }
        if path == crate::PRELUDE_PATH {
            prelude.import_checked(&program.prelude, &env);
        }
        modules.insert(path.as_str(), env);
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
    fn function(&mut self, body: FunctionBody<'a>, env: &Env) -> Value {
        // The Vec headers, including empty ones, are distinct live objects in
        // the borrowed program. Generated nodes can share a source span.
        let key = match body {
            FunctionBody::Lambda(_, b) => std::ptr::from_ref(b).cast(),
            FunctionBody::Match(a, _) => std::ptr::from_ref(a).cast(),
            FunctionBody::Pattern(r, _) => std::ptr::from_ref(r).cast(),
        };
        let (code, _) = self.code.insert_full(key, body);
        Value::Fn(Rc::new(Function {
            code,
            defaults: RefCell::new(BTreeMap::new()),
            env: env.capture(),
            path: self.path.clone(),
        }))
    }
    fn body(&self, f: &Function) -> Option<FunctionBody<'a>> {
        // Native observers can retain and rebind values across runs.
        f.env.belongs_to(&self.heap).then(|| self.code[f.code])
    }
    fn block(&mut self, stmts: &'a Block, env: &Env) -> EvalResult<Value> {
        self.declarations(stmts, env);
        let mut last = Value::Unit;
        for stmt in stmts {
            last = self.stmt(stmt, env)?;
        }
        Ok(last)
    }
    fn declarations(&mut self, stmts: &'a Block, env: &Env) {
        // A module's bindings have stable identities, even before their
        // initializers execute. In a local block only function names are hoisted.
        let module = env.0.fixed.get();
        if !module && !stmts.iter().any(|s| matches!(s.kind, S::Fn { .. })) {
            return;
        }
        for stmt in stmts {
            match &stmt.kind {
                S::Fn {
                    name,
                    extension: false,
                    ..
                } if !module => env.reserve(name, false, env),
                S::Type(name, _, TypeDef::Variant(ctors)) => {
                    let id = format!("{}::{name}", self.path);
                    for (tag, args) in ctors {
                        let v = if args.is_empty() {
                            Value::Variant(id.clone(), tag.clone(), vec![])
                        } else {
                            Value::Ctor(id.clone(), tag.clone(), args.len())
                        };
                        env.bind(tag, v, false);
                    }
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
            match &stmt.kind {
                S::Let(p, ..) | S::Expect(p, _) => {
                    p.visit_bindings(false, &mut |n, _| env.reserve(n, false, &visible));
                }
                S::Var(n, _, _) => env.reserve(n, true, &visible),
                S::Fn {
                    name,
                    params,
                    body,
                    extension,
                    ..
                } => {
                    let f = self.function(FunctionBody::Lambda(params, body), &visible);
                    if *extension {
                        let slot = self.program.layouts[&self.path].extensions[name];
                        self.extensions[slot] = f;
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

    fn stmt(&mut self, s: &'a Stmt, env: &Env) -> EvalResult<Value> {
        self.observe(s, env)?;
        let returned = |value| match s.some_return.get() {
            Some(option) => Value::Variant(option.clone(), "Some".into(), vec![value]),
            None => value,
        };
        match &s.kind {
            S::Export(_) => unreachable!("visibility is erased after checking"),
            S::Concept(..) | S::Type(..) => {}
            S::Fn {
                name,
                params,
                extension,
                ..
            } => {
                if params.iter().any(|param| param.default.is_some()) {
                    let function = if *extension {
                        Some(
                            self.extensions[self.program.layouts[&self.path].extensions[name]]
                                .clone(),
                        )
                    } else {
                        env.get(name)
                    };
                    let Some(Value::Fn(function)) = function else {
                        unreachable!("hoisted function")
                    };
                    let mut defaults = BTreeMap::new();
                    for (slot, param) in params.iter().skip(usize::from(*extension)).enumerate() {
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
                let val = self.encode(&v, expr.span)?;
                self.parts.push(json!({"label":label,"value":val}));
            }
            S::Assign(lhs, op, rhs) => self.assign(lhs, op, rhs, env)?,
            S::Expr(expr) => return self.eval(expr, env).map(returned),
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
                match self.block(body, &scope) {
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
                    match self.block(body, &scope) {
                        Err(Signal::Leave(id)) if *target == Some(id) => break,
                        Err(Signal::Break) if target.is_none() => break,
                        Err(Signal::Continue) if target.is_none() => continue,
                        result => {
                            result?;
                        }
                    }
                }
            }
            S::Return(e) => return Err(Signal::Return(returned(self.eval(e, env)?))),
            S::Leave(id) => return Err(Signal::Leave(*id)),
            S::Break => return Err(Signal::Break),
            S::Continue => return Err(Signal::Continue),
        }
        Ok(Value::Unit)
    }
    fn no_match(&self, span: Range, v: &Value) -> Signal {
        let mut diagnostic = self.error(span, "match", format!("no pattern matched {v:?}"));
        if let Some((text, Some(origin))) = v.as_text() {
            diagnostic.data = Some(Box::new(crate::DataSpan::new(
                &origin.path,
                &origin.source,
                [origin.offset, origin.offset + text.len()],
                vec!["matching pattern".to_owned()],
            )));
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
            P::Lit(l) => &self.literal(l) == v,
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
    fn arms(&mut self, arms: &'a [Arm], v: &Value, env: &Env, span: Range) -> EvalResult<Value> {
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
            return self.block(body, &scope);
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
                self.program.layouts[&self.path]
                    .intrinsics
                    .get(&span[0])
                    .copied()
                    .map(Value::Primitive)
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
            Value::Primitive(name) => crate::builtins::invoke(self, name, args, site),
            Value::Mutator(bound) => self.mutate_bound(&bound, args, site),
            Value::Method(method) => {
                let BoundMethod {
                    receiver,
                    function,
                    plan,
                } = Rc::unwrap_or_clone(method);
                let mut args = match plan {
                    Some(plan) => self.arrange_arguments(&function, args, &plan, site)?,
                    None => args,
                };
                args.insert(0, receiver);
                self.call(function, args, site)
            }
            Value::Fn(f) => self.call_function(&f, None, args, site),
            _ => Err(self
                .error(site, "type", "expected callable with matching arity")
                .into()),
        }
    }
    fn call_function(
        &mut self,
        f: &Function,
        receiver: Option<Binding>,
        args: Vec<Value>,
        site: Range,
    ) -> EvalResult<Value> {
        let caller =
            (self.path != f.path).then(|| std::mem::replace(&mut self.path, f.path.clone()));
        let result = self.invoke(f, receiver, args, site);
        if let Some(path) = caller {
            self.path = path;
        }
        match result {
            Err(Signal::Return(v)) => Ok(v),
            other => other,
        }
    }
    fn invoke(
        &mut self,
        f: &Function,
        receiver: Option<Binding>,
        args: Vec<Value>,
        site: Range,
    ) -> EvalResult<Value> {
        let code = self
            .body(f)
            .ok_or_else(|| self.error(site, "requirement", "function belongs to another run"))?;
        let (params, body) = match code {
            FunctionBody::Lambda(params, body) => (params, body),
            FunctionBody::Match(arms, span) if args.len() == 1 => {
                return self.arms(arms, &args[0], &f.env.child(), span);
            }
            FunctionBody::Pattern(rules, _) => {
                return crate::grammar::run_rules(self, &f.env, rules, &args, site);
            }
            _ => return Err(self.error([0, 0], "type", "function arity mismatch").into()),
        };
        let scope = f.env.child();
        let params = if let Some(binding) = receiver {
            let Some((param, rest)) = params.split_first() else {
                unreachable!("checked receiver")
            };
            let P::Name(n) = &param.pattern.kind else {
                unreachable!("checked mutable receiver")
            };
            scope.install(n, binding);
            rest
        } else {
            params
        };
        if params.len() != args.len() {
            return Err(self.error([0, 0], "type", "function arity mismatch").into());
        }
        for (param, arg) in params.iter().zip(args) {
            self.must_bind(&param.pattern, arg, &scope)?;
        }
        self.block(body, &scope)
    }
    pub fn eval(&mut self, e: &'a Expr, env: &Env) -> EvalResult<Value> {
        let site = e.span;
        Ok(match &e.kind {
            E::Lit(l) => self.literal(l),
            E::Interpolate(parts, tail) => {
                let mut output = String::new();
                for (prefix, mode, expr) in parts {
                    output.push_str(prefix);
                    let value = self.eval(expr, env)?;
                    self.interpolate(&value, *mode, expr.span, &mut output)?;
                }
                output.push_str(tail);
                self.text(output.into(), None)
            }
            E::Name(n) => self.name(n, env, site)?,
            E::Tuple(xs) => Value::Tuple(self.eval_many(xs, env)?),
            E::List(xs) => Value::array(self.eval_many(xs, env)?),
            E::Record(None, fs) if fs.is_empty() => Value::OrderedMap(Rc::default()),
            E::Record(n, fs) => {
                let mut fields = BTreeMap::new();
                for (name, expr) in fs {
                    fields.insert(name.clone(), self.eval(expr, env)?);
                }
                let id = n
                    .as_ref()
                    .and_then(|n| self.program.layouts[&self.path].records[n].clone());
                Value::Record(id, Rc::new(fields))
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
                self.text(origin.source.clone(), Some(origin))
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
            E::Binary(op, lhs, rhs) if op == "??" => {
                let value = self.eval(lhs, env)?;
                if self.zero_or_empty(&value, lhs.span)? {
                    self.eval(rhs, env)?
                } else {
                    value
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
                if let Value::Primitive(op) = f {
                    if op.writes_receiver() {
                        return self.mutate_intrinsic(op, args, env, site);
                    }
                }
                let mut supplied =
                    Vec::with_capacity(args.len() + usize::from(matches!(f, Value::Method(_))));
                for (_, arg) in args {
                    supplied.push(self.eval(arg, env)?);
                }
                if let Some(order) = self.program.layouts[&self.path]
                    .calls
                    .get(&site[0])
                    .and_then(|orders| orders.get(&site[1]))
                {
                    supplied = self.arrange_arguments(&f, supplied, order, site)?;
                }
                self.call(f, supplied, site).map_err(|mut signal| {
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
            E::Lambda(p, body) => self.function(FunctionBody::Lambda(p, body), env),
            E::If(test, yes, no) => {
                let cond = self.eval(test, env)?;
                if self.require_bool(cond, test.span)? {
                    let v = self.block(yes, &env.child())?;
                    if no.is_some() {
                        v
                    } else {
                        Value::Unit
                    }
                } else if let Some(body) = no {
                    self.block(body, &env.child())?
                } else {
                    Value::Unit
                }
            }
            E::Block(body) => self.block(body, &env.child())?,
            E::Match(None, arms) => self.function(FunctionBody::Match(arms, site), env),
            E::Match(Some(subject), arms) => {
                let v = self.eval(subject, env)?;
                self.arms(arms, &v, env, site)?
            }
            E::Grammar(rules) => {
                let run = self.function(FunctionBody::Pattern(rules, site), env);
                self.wrap(crate::PATTERN_TYPE, run)
            }
        })
    }
    fn eval_many(&mut self, xs: &'a [Expr], env: &Env) -> EvalResult<Vec<Value>> {
        xs.iter().map(|x| self.eval(x, env)).collect()
    }
    fn arrange_arguments(
        &self,
        function: &Value,
        mut args: Vec<Value>,
        plan: &[crate::ArgumentSource],
        site: Range,
    ) -> EvalResult<Vec<Value>> {
        // The checker assigns each argument or projected component at most
        // once. Move values out of the temporary, never out of a user binding.
        let take = |v: &mut Value| std::mem::replace(v, Value::Uninitialized);
        plan.iter()
            .map(|source| match source {
                crate::ArgumentSource::Direct(index) => Ok(take(&mut args[*index])),
                crate::ArgumentSource::TupleItem(index, item) => {
                    let Value::Tuple(items) = &mut args[*index] else {
                        unreachable!("checked tuple argument");
                    };
                    Ok(take(&mut items[*item]))
                }
                crate::ArgumentSource::RecordField(index, field) => {
                    let Value::Record(_, fields) = &mut args[*index] else {
                        unreachable!("checked record argument");
                    };
                    Ok(if let Some(unique) = Rc::get_mut(fields) {
                        unique.remove(field).expect("checked record field")
                    } else {
                        fields[field].clone()
                    })
                }
                crate::ArgumentSource::Default(slot) => {
                    self.default_argument(function, *slot, site)
                }
            })
            .collect()
    }

    fn default_argument(&self, function: &Value, slot: usize, site: Range) -> EvalResult<Value> {
        let callee = match function {
            Value::Method(method) => &method.function,
            Value::Mutator(method) => &method.function,
            _ => function,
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

    fn zero_or_empty(&mut self, value: &Value, site: Range) -> EvalResult<bool> {
        if let Some(text) = value.packed_sequence() {
            return Ok(text.bytes.is_empty());
        }
        match value {
            Value::Int(n) => Ok(n.is_zero()),
            Value::Array(items) => Ok(items.is_empty()),
            Value::OrderedMap(entries) => Ok(entries.is_empty()),
            _ => {
                let method = self.checked_method(value.clone(), "@require/len", "len", site)?;
                match self.call(method, vec![], site)? {
                    Value::Int(n) => Ok(n.is_zero()),
                    _ => Err(self.error(site, "type", "?? requires len() -> Int").into()),
                }
            }
        }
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
