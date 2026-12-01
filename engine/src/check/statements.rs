use super::*;
fn unexport(st: &Stmt) -> &Stmt {
    if let S::Export(s) = &st.kind {
        s
    } else {
        st
    }
}
fn upper(n: &str) -> bool {
    n.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
}
fn declared(p: &Pat, out: &mut Vec<String>) {
    match &p.kind {
        P::Name(n) => out.push(n.clone()),
        P::Record(ns) => out.extend(ns.clone()),
        P::Tuple(ps) | P::Apply(_, ps) => {
            for p in ps {
                declared(p, out)
            }
        }
        P::List(ps, tail) => {
            for p in ps {
                declared(p, out)
            }
            if let Some(p) = tail {
                declared(p, out)
            }
        }
        _ => {}
    }
}
fn syntactic(e: &Expr) -> bool {
    match &e.kind {
        E::Lambda(..) | E::Match(None, _) | E::Grammar(_) | E::Lit(_) | E::Name(_) => true,
        E::Tuple(xs) | E::List(xs) => !xs.is_empty() && xs.iter().all(syntactic),
        E::Record(_, xs) => !xs.is_empty() && xs.iter().all(|(_, x)| syntactic(x)),
        E::Call(c, args) => {
            matches!(&c.kind,E::Name(n) if upper(n)) && args.iter().all(|(_, e)| syntactic(e))
        }
        _ => false,
    }
}
impl Cx<'_> {
    pub(super) fn define(&mut self, n: &str, b: Binding, s: Range) -> Result<()> {
        if self.scope().values.contains_key(n) {
            return Err(self.error(s, "type", format!("duplicate binding {n}")));
        }
        self.scope().values.insert(n.into(), b);
        Ok(())
    }
    fn add_type(&mut self, n: &str, id: String, s: Range) -> Result<()> {
        if self.scope().types.insert(n.into(), id).is_some() {
            return Err(self.error(s, "type", format!("duplicate type {n}")));
        }
        Ok(())
    }
    pub(super) fn module(&mut self, m: &Module) -> Result<()> {
        let base = if self.path.starts_with("std/") {
            Scope::default()
        } else {
            self.exports
                .get(crate::PRELUDE_PATH)
                .cloned()
                .unwrap_or_default()
        };
        self.scopes = vec![base, Scope::default()];
        for imp in &m.imports {
            let path = crate::resolve(&self.path, &imp.kind.path)
                .map_err(|e| self.error(imp.span, "module", e))?;
            let exports =
                self.exports.get(&path).cloned().ok_or_else(|| {
                    self.error(imp.span, "module", format!("missing import {path}"))
                })?;
            for n in &imp.kind.names {
                let mut found = false;
                let mut same_tag = false;
                if let Some(id) = exports.types.get(n) {
                    found = true;
                    self.add_type(n, id.clone(), imp.span).map_err(|_| {
                        self.error(imp.span, "module", format!("duplicate import {n}"))
                    })?;
                    let ctors = self.decls[id].variants.keys().cloned().collect::<Vec<_>>();
                    for ctor in ctors {
                        same_tag |= ctor == *n;
                        self.define(&ctor, exports.values[&ctor].clone(), imp.span)
                            .map_err(|_| {
                                self.error(imp.span, "module", format!("duplicate import {ctor}"))
                            })?;
                    }
                }
                if let Some(v) = exports.values.get(n).filter(|_| !same_tag) {
                    found = true;
                    self.define(n, v.clone(), imp.span).map_err(|_| {
                        self.error(imp.span, "module", format!("duplicate import {n}"))
                    })?;
                }
                for (method, v) in exports
                    .methods
                    .iter()
                    .filter(|(method, _)| crate::overloads::member_of(method, n))
                {
                    found = true;
                    if self
                        .scope()
                        .methods
                        .insert(method.clone(), v.clone())
                        .is_some()
                    {
                        return Err(self.error(
                            imp.span,
                            "module",
                            format!("duplicate extension import {n}"),
                        ));
                    }
                }
                if !found {
                    return Err(self.error(
                        imp.span,
                        "module",
                        format!("{path} does not export {n}"),
                    ));
                }
            }
        }
        // Register every nominal identity before inspecting any field or payload.
        for st in &m.body {
            let st = unexport(st);
            if let S::Type(n, ps, _) = &st.kind {
                if !upper(n)
                    || ps.iter().any(|p| !upper(p))
                    || ps.iter().collect::<Set<_>>().len() != ps.len()
                {
                    return Err(self.error(
                        st.span,
                        "type",
                        "invalid type name or duplicate type parameter",
                    ));
                }
                if matches!(
                    n.as_str(),
                    "Unit"
                        | "Int"
                        | "Text"
                        | "Char"
                        | "Bool"
                        | "Range"
                        | "List"
                        | "Set"
                        | "Map"
                        | "Graph"
                        | "Grid"
                        | "Grammar"
                ) {
                    return Err(self.error(st.span, "type", format!("{n} is a primitive type")));
                }
                let id = format!("{}::{n}", self.path);
                self.add_type(n, id.clone(), st.span)?;
                let vars = ps
                    .iter()
                    .map(|_| {
                        let Y::Var(v) = self.fresh() else {
                            unreachable!()
                        };
                        v
                    })
                    .collect();
                self.decls.insert(
                    id,
                    Decl {
                        key_params: Set::new(),
                        vars,
                        fields: None,
                        variants: Map::new(),
                    },
                );
            }
        }
        for st in &m.body {
            let st = unexport(st);
            if let S::Type(n, ps, def) = &st.kind {
                let id = self.typename(n).unwrap();
                let vs = self.decls[&id].vars.clone();
                let params = ps
                    .iter()
                    .cloned()
                    .zip(vs.iter().copied().map(Y::Var))
                    .collect();
                match def {
                    TypeDef::Record(fs) => {
                        let fields = self.declared_fields(fs, Some(&params))?;
                        self.decls.get_mut(&id).unwrap().fields = Some(fields);
                    }
                    TypeDef::Variant(cs) => {
                        for (c, a) in cs {
                            if !upper(c) {
                                return Err(self.error(
                                    st.span,
                                    "type",
                                    "constructors must begin with an uppercase letter",
                                ));
                            }
                            let args = a
                                .iter()
                                .map(|t| self.translate(t, Some(&params)))
                                .collect::<Result<Vec<_>>>()?;
                            let t = app(&id, vs.iter().copied().map(Y::Var).collect());
                            let t = if args.is_empty() {
                                t
                            } else {
                                fun(args.clone(), t)
                            };
                            let mut b = Binding::new(t);
                            b.vars = vs.iter().copied().collect();
                            self.define(c, b, st.span)?;
                            self.decls
                                .get_mut(&id)
                                .unwrap()
                                .variants
                                .insert(c.clone(), args);
                        }
                    }
                }
            }
        }
        let nominal_declarations = m
            .body
            .iter()
            .filter_map(|top| {
                let st = unexport(top);
                if let S::Type(name, _, _) = &st.kind {
                    Some((self.typename(name).unwrap(), st.span))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        self.infer_key_parameters(&nominal_declarations)?;
        for st in &m.body {
            let st = unexport(st);
            let mut ns = vec![];
            match &st.kind {
                S::Fn { .. } => self.pre_fn(st)?,
                S::Let(p, _, _) | S::Expect(p, _) => declared(p, &mut ns),
                S::Var(n, _, _) => ns.push(n.clone()),
                _ => {}
            }
            for n in ns {
                if upper(&n) {
                    return Err(self.error(
                        st.span,
                        "type",
                        "value names must begin with lowercase or underscore",
                    ));
                }
                let mut b = Binding::new(self.fresh());
                b.mutable = matches!(st.kind, S::Var(..));
                self.define(&n, b, st.span)?;
            }
        }
        let mut exports = Scope::default();
        for top in &m.body {
            let st = unexport(top);
            self.statement(st, true)?;
            if matches!(top.kind, S::Export(_)) {
                let mut ns = vec![];
                match &st.kind {
                    S::Type(n, _, _) => {
                        let id = self.typename(n).unwrap();
                        exports.types.insert(n.clone(), id.clone());
                        ns.extend(self.decls[&id].variants.keys().cloned());
                    }
                    S::Fn {
                        name,
                        extension: true,
                        ..
                    } => {
                        exports
                            .methods
                            .insert(name.clone(), self.method(name).unwrap());
                    }
                    S::Fn { name, .. } => ns.push(name.clone()),
                    S::Let(p, ..) => declared(p, &mut ns),
                    _ => return Err(self.error(
                        st.span,
                        "module",
                        "only types, functions, extensions and immutable bindings can be exported",
                    )),
                }
                for n in ns {
                    exports.values.insert(n.clone(), self.find(&n).unwrap());
                }
            }
        }
        self.solve()?;
        self.exports.insert(self.path.clone(), exports);
        Ok(())
    }
    fn pre_fn(&mut self, st: &Stmt) -> Result<()> {
        if let S::Fn {
            name,
            params,
            result,
            extension,
            ..
        } = &st.kind
        {
            if upper(name) {
                return Err(self.error(
                    st.span,
                    "type",
                    "function names must begin with lowercase or underscore",
                ));
            }
            if *extension && (!self.path.starts_with("std/") || params.is_empty()) {
                return Err(self.error(
                    st.span,
                    "type",
                    "only standard library functions with a receiver may declare extensions",
                ));
            }
            let mut ts = vec![];
            for (_, t) in params {
                ts.push(if let Some(t) = t {
                    self.annotation(t)?
                } else {
                    self.fresh()
                });
            }
            let out = if let Some(t) = result {
                self.annotation(t)?
            } else {
                self.fresh()
            };
            let mut b = Binding::new(fun(ts, out));
            b.labels = Some(Self::labels(params));
            b.effect = Some(self.effect());
            self.deferred
                .insert(b.effect.unwrap(), (st.clone(), self.scopes.len()));
            self.effects[b.effect.unwrap()].search =
                self.path == crate::PRELUDE_PATH && name == "dijkstra" && !*extension;
            if *extension {
                if self.scope().methods.insert(name.clone(), b).is_some() {
                    return Err(self.error(st.span, "type", format!("duplicate extension {name}")));
                }
            } else {
                self.define(name, b, st.span)?;
            }
        }
        Ok(())
    }
    // Infer a referenced signature at its declaration scope. This makes
    // forward calls independently polymorphic while recursive calls share
    // the one placeholder until the body has been checked.
    pub(super) fn ready(&mut self, id: Option<Id>) -> Result<()> {
        let Some((st, depth)) = id.and_then(|id| self.deferred.remove(&id)) else {
            return Ok(());
        };
        let S::Fn {
            name,
            params,
            body,
            extension,
            ..
        } = &st.kind
        else {
            unreachable!()
        };
        let child_scopes = self.scopes.split_off(depth);
        let mut b = (if *extension {
            self.method(name)
        } else {
            self.find(name)
        })
        .unwrap();
        let Y::Fn(ts, out) = self.norm(&b.ty) else {
            unreachable!()
        };
        self.function(b.effect.unwrap(), params, body, &ts, &out)?;
        if !self.effects[b.effect.unwrap()].capture {
            self.generalize(&mut b, Some(name))?;
        }
        if *extension {
            self.scope().methods.insert(name.clone(), b);
        } else {
            self.scope().values.insert(name.clone(), b);
        }
        self.scopes.extend(child_scopes);
        Ok(())
    }
    pub(super) fn function(
        &mut self,
        id: Id,
        params: &[Param],
        body: &Block,
        args: &[Y],
        out: &Y,
    ) -> Result<()> {
        let (cur, ret, col, lp) = (
            self.current.replace(id),
            self.ret.replace(out.clone()),
            self.collect.take(),
            self.loops,
        );
        self.loops = 0;
        self.scopes.push(Scope::default());
        for (slot, ((p, ann), t)) in params.iter().zip(args).enumerate() {
            if let Some(a) = ann {
                let required = self.annotation(a)?;
                self.unify(a.span, &required, t)?;
            }
            self.pattern(p, t)?;
            if let P::Name(n) = &p.kind {
                let param = self.parameter_effect(id, slot);
                self.scope().values.get_mut(n).unwrap().effect = Some(param);
            }
        }
        let res = self.stmts(body)?;
        let span = body.last().map_or([0, 0], |s| s.span);
        self.unify(span, out, &res)?;
        self.scopes.pop();
        self.current = cur;
        self.ret = ret;
        self.collect = col;
        self.loops = lp;
        Ok(())
    }
    pub(super) fn block(&mut self, body: &Block) -> Result<Y> {
        self.scopes.push(Scope::default());
        let res = self.stmts(body);
        self.scopes.pop();
        res
    }
    pub(super) fn stmts(&mut self, body: &Block) -> Result<Y> {
        for st in body {
            if matches!(st.kind, S::Fn { .. }) {
                self.pre_fn(st)?;
            }
        }
        let mut res = atom("Unit");
        for st in body {
            res = self.statement(st, false)?;
        }
        Ok(res)
    }
    fn statement(&mut self, st: &Stmt, top: bool) -> Result<Y> {
        let s = st.span;
        match &st.kind {
            S::Type(..) if top => {}
            S::Type(..) | S::Export(_) => {
                return Err(self.error(s, "module", "declaration requires module scope"))
            }
            S::Fn {
                name, extension, ..
            } => {
                let b = (if *extension {
                    self.method(name)
                } else {
                    self.find(name)
                })
                .unwrap();
                self.ready(b.effect)?;
            }
            S::Part(n, e) => {
                if !top || self.path != self.p.entry {
                    return Err(self.error(
                        s,
                        "module",
                        "parts can only be declared in the entry module",
                    ));
                }
                let label = n.replace('_', "");
                let label = label.trim_start_matches('0');
                if label.is_empty() || !self.parts.insert(label.into()) {
                    return Err(self.error(s, "type", "part labels must be positive and unique"));
                }
                let t = self.expr(e)?;
                self.require(e.span, Check::Print, vec![t]);
            }
            S::Let(p, _, e) | S::Expect(p, e) => {
                let ty = self.expr(e)?;
                if let S::Let(_, Some(a), _) = &st.kind {
                    let req = self.annotation(a)?;
                    self.unify(a.span, &req, &ty)?;
                }
                let mut names = vec![];
                declared(p, &mut names);
                let mut previous = Map::new();
                if top {
                    for n in &names {
                        if let Some(v) = self.scope().values.remove(n) {
                            previous.insert(n.clone(), v.ty);
                        }
                    }
                }
                self.pattern(p, &ty)?;
                for (n, placeholder) in previous {
                    let value = self.find(&n).unwrap();
                    self.unify(s, &placeholder, &value.ty)?;
                }
                let effect = self.origin(e);
                let safe = effect.is_none_or(|id| !self.effects[id].capture);
                for n in names {
                    let mut b = self.scope().values.remove(&n).unwrap();
                    if matches!(p.kind, P::Name(_)) {
                        b.effect = effect;
                        b.matcher = matches!(e.kind, E::Match(None, _))
                            || matches!(&e.kind,E::Name(n) if self.find(n).is_some_and(|b|b.matcher));
                        b.labels = if let E::Lambda(ps, _) = &e.kind {
                            Some(Self::labels(ps))
                        } else if let E::Name(n) = &e.kind {
                            self.find(n).and_then(|b| b.labels)
                        } else {
                            None
                        };
                    }
                    if syntactic(e)
                        && safe
                        && !matches!(&e.kind,E::Name(n) if self.find(n).is_some_and(|b|b.mutable))
                    {
                        self.generalize(&mut b, None)?;
                    }
                    self.scope().values.insert(n, b);
                }
            }
            S::Var(n, ann, e) => {
                if upper(n) {
                    return Err(self.error(
                        s,
                        "type",
                        "variable names must begin with lowercase or underscore",
                    ));
                }
                let ty = self.expr(e)?;
                if let Some(a) = ann {
                    let req = self.annotation(a)?;
                    self.unify(a.span, &req, &ty)?;
                }
                if top {
                    let old = self.scope().values.remove(n).unwrap();
                    self.unify(s, &old.ty, &ty)?;
                }
                let mut b = Binding::new(ty);
                b.mutable = true;
                b.owner = self.current;
                self.define(n, b, s)?;
            }
            S::Assign(place, op, e) => {
                self.write(place)?;
                let t = self.expr(place)?;
                let v = self.expr(e)?;
                self.unify(s, &t, &v)?;
                if op == "+=" {
                    self.require(s, Check::Add, vec![t]);
                } else if op == "-=" {
                    self.unify(s, &t, &atom("Int"))?;
                }
            }
            S::Expr(e) => return self.expr(e),
            S::Discard(e) => {
                self.expr(e)?;
            }
            S::While(c, body) => {
                let t = self.expr(c)?;
                self.unify(c.span, &t, &atom("Bool"))?;
                self.loops += 1;
                self.block(body)?;
                self.loops -= 1;
            }
            S::For {
                pat, domain, body, ..
            } => {
                let d = self.expr(domain)?;
                let elem = self.fresh();
                self.require(domain.span, Check::Iter, vec![d, elem.clone()]);
                self.scopes.push(Scope::default());
                self.pattern(pat, &elem)?;
                self.loops += 1;
                self.stmts(body)?;
                self.loops -= 1;
                self.scopes.pop();
            }
            S::Return(e) => {
                let out = self
                    .ret
                    .clone()
                    .ok_or_else(|| self.error(s, "type", "return outside a function"))?;
                let t = self.expr(e)?;
                self.unify(s, &out, &t)?;
                return Ok(self.fresh());
            }
            S::Break | S::Continue => {
                if self.loops == 0 {
                    return Err(self.error(s, "type", "loop control outside a loop"));
                }
                return Ok(self.fresh());
            }
            S::Yield(e) => {
                let out = self
                    .collect
                    .clone()
                    .ok_or_else(|| self.error(s, "type", "yield outside collect"))?;
                let t = self.expr(e)?;
                self.unify(s, &out, &t)?;
            }
        }
        Ok(atom("Unit"))
    }
}
