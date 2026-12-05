use super::*;
fn upper(n: &str) -> bool {
    n.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
}
fn declared(p: &Pat, out: &mut Vec<String>) {
    p.visit_bindings(false, &mut |name, _| out.push(name.to_owned()));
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
        if self.scope().concepts.contains_key(n)
            || self.scope().types.insert(n.into(), id).is_some()
        {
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
        let mut published = Scope::default();
        let mut layout = crate::ModuleLayout::default();
        for imp in &m.imports {
            let path = &imp.kind.path;
            let mut names = Set::new();
            let exports =
                self.exports.get(path).cloned().ok_or_else(|| {
                    self.error(imp.span, "module", format!("missing import {path}"))
                })?;
            for n in &imp.kind.names {
                let mut found = self.p.modules[path].fragments.contains(n);
                if let Some(def) = exports.concepts.get(n) {
                    if self.scope().types.contains_key(n) {
                        return Err(self.error(
                            imp.span,
                            "module",
                            format!("duplicate type or concept import {n}"),
                        ));
                    }
                    found = true;
                    if self
                        .scope()
                        .concepts
                        .insert(n.clone(), def.clone())
                        .is_some()
                    {
                        return Err(self.error(
                            imp.span,
                            "module",
                            format!("duplicate concept import {n}"),
                        ));
                    }
                    if imp.kind.exported {
                        published.concepts.insert(n.clone(), def.clone());
                    }
                }
                let mut same_tag = false;
                for (key, binding) in &exports.values {
                    if crate::syntax::syntax_helper(key, n) {
                        found = true;
                        names.insert(key.clone());
                        self.define(key, binding.clone(), imp.span)?;
                        if imp.kind.exported {
                            published.values.insert(key.clone(), binding.clone());
                        }
                    }
                }
                if let Some(id) = exports.types.get(n) {
                    found = true;
                    if imp.kind.exported {
                        published.types.insert(n.clone(), id.clone());
                    }
                    self.add_type(n, id.clone(), imp.span).map_err(|_| {
                        self.error(imp.span, "module", format!("duplicate import {n}"))
                    })?;
                    for (method, binding) in &exports.methods {
                        if crate::overloads::belongs_to(method, id) {
                            self.scope().methods.insert(method.clone(), binding.clone());
                            if imp.kind.exported {
                                published.methods.insert(method.clone(), binding.clone());
                            }
                        }
                    }
                    let ctors = self.decls[id].variants.keys().cloned().collect::<Vec<_>>();
                    for ctor in ctors {
                        names.insert(ctor.clone());
                        same_tag |= ctor == *n;
                        if imp.kind.exported {
                            published
                                .values
                                .insert(ctor.clone(), exports.values[&ctor].clone());
                        }
                        self.define(&ctor, exports.values[&ctor].clone(), imp.span)
                            .map_err(|_| {
                                self.error(imp.span, "module", format!("duplicate import {ctor}"))
                            })?;
                    }
                }
                if let Some(v) = exports.values.get(n).filter(|_| !same_tag) {
                    if v.intrinsic.is_some() && imp.kind.exported {
                        return Err(self.error(
                            imp.span,
                            "module",
                            "raw intrinsics cannot be re-exported",
                        ));
                    }
                    found = true;
                    names.insert(n.clone());
                    if imp.kind.exported {
                        published.values.insert(n.clone(), v.clone());
                    }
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
                    if imp.kind.exported {
                        published.methods.insert(method.clone(), v.clone());
                    }
                    if method.contains('#')
                        && self
                            .scope()
                            .methods
                            .get(method)
                            .is_some_and(|present| present.method_target == v.method_target)
                    {
                        continue;
                    }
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
            if !names.is_empty() {
                layout.imports.push((path.clone(), names));
            }
        }
        self.layouts.insert(self.path.clone(), layout);
        let mut definitions = Vec::new();
        let mut aliases = Map::new();
        let mut concepts = Vec::new();
        // Register every nominal identity before inspecting any field or payload.
        for st in &m.body {
            let host_visible = self.path == self.p.entry || matches!(st.kind, S::Export(_));
            let st = st.unexported();
            if let S::Concept(name, params, members) = &st.kind {
                concepts.push((name, params, members, st.span));
            }
            if let S::Type(n, ps, def) = &st.kind {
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
                    "Unit" | "Int" | "Char" | "Bool" | "Array" | "OrderedMap"
                ) {
                    return Err(self.error(st.span, "type", format!("{n} is a primitive type")));
                }
                let id = format!("{}::{n}", self.path);
                if matches!(def, TypeDef::Opaque) && !crate::core_module(&self.path) {
                    return Err(self.error(
                        st.span,
                        "type",
                        "opaque representation declarations require a core module",
                    ));
                }
                if id == crate::PATTERN_INPUT {
                    self.require_opaque(&id, 0, st.span)?;
                }
                self.add_type(n, id.clone(), st.span)?;
                definitions.push(TypeDeclaration {
                    id: id.clone(),
                    span: st.span,
                    params: ps,
                    definition: def,
                });
                if let TypeDef::Alias(rhs) = def {
                    aliases.insert(n.as_str(), (ps.as_slice(), rhs));
                }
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
                        field_owner: matches!(def, TypeDef::OpaqueRecord(_))
                            .then(|| self.path.clone()),
                        alias: None,
                        host_visible,
                        represented: Set::new(),
                        key_params: Set::new(),
                        vars,
                        fields: None,
                        variants: Map::new(),
                    },
                );
            }
        }
        self.resolve_aliases(&aliases)?;
        for TypeDeclaration {
            id,
            span,
            params,
            definition,
        } in &definitions
        {
            let vs = self.decls[id].vars.clone();
            let params = params
                .iter()
                .cloned()
                .zip(vs.iter().copied().map(Y::Var))
                .collect();
            match definition {
                TypeDef::Opaque | TypeDef::Alias(_) => {}
                TypeDef::Record(fs) | TypeDef::OpaqueRecord(fs) => {
                    let fields = self.declared_fields(fs, Some(&params))?;
                    self.decls.get_mut(id).unwrap().fields = Some(fields);
                }
                TypeDef::Variant(cs) => {
                    for (c, a) in cs {
                        if !upper(c) {
                            return Err(self.error(
                                *span,
                                "type",
                                "constructors must begin with an uppercase letter",
                            ));
                        }
                        let args = a
                            .iter()
                            .map(|t| self.translate(t, Some(&params)))
                            .collect::<Result<Vec<_>>>()?;
                        let t = app(id, vs.iter().copied().map(Y::Var).collect());
                        let t = if args.is_empty() {
                            t
                        } else {
                            fun(args.clone(), t)
                        };
                        let mut b = Binding::new(t);
                        b.vars = vs.iter().copied().collect();
                        self.define(c, b, *span)?;
                        self.decls
                            .get_mut(id)
                            .unwrap()
                            .variants
                            .insert(c.clone(), args);
                    }
                }
            }
        }
        for TypeDeclaration { id, span: site, .. } in &definitions {
            if id == crate::PATTERN_TYPE {
                self.require_pattern(*site)?;
            }
            if id == TEXT_TYPE {
                self.text_type(*site)?;
            }
        }
        self.infer_represented_parameters(&definitions);
        self.infer_key_parameters(&definitions)?;
        for (name, params, members, span) in concepts {
            self.define_concept(name, params, members, span)?;
        }
        for top in &m.body {
            let st = top.unexported();
            let mut ns = vec![];
            match &st.kind {
                S::Fn {
                    name, extension, ..
                } => {
                    self.pre_fn(st, false)?;
                    if *extension && matches!(top.kind, S::Export(_)) {
                        self.register_output(name, st.span)?;
                    }
                }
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
        for top in &m.body {
            let st = top.unexported();
            self.statement(st, true)?;
            if matches!(top.kind, S::Export(_)) {
                let mut ns = vec![];
                match &st.kind {
                    S::Concept(name, ..) => {
                        published
                            .concepts
                            .insert(name.clone(), self.scope().concepts[name].clone());
                    }
                    S::Type(n, _, _) => {
                        let id = self.typename(n).unwrap();
                        published.types.insert(n.clone(), id.clone());
                        ns.extend(self.decls[&id].variants.keys().cloned());
                    }
                    S::Fn {
                        name,
                        extension: true,
                        ..
                    } => {
                        published
                            .methods
                            .insert(name.clone(), self.method(name).unwrap());
                    }
                    S::Fn { name, .. } | S::Var(name, ..) => ns.push(name.clone()),
                    S::Let(p, ..) => declared(p, &mut ns),
                    _ => {
                        return Err(self.error(st.span, "module", "expected a module declaration"))
                    }
                }
                for n in ns {
                    // Imports observe the owner's cell without acquiring a writable place.
                    let mut binding = self.find(&n).unwrap().clone();
                    binding.mutable = false;
                    published.values.insert(n, binding);
                }
            }
        }
        self.solve()?;
        self.exports.insert(self.path.clone(), published);
        Ok(())
    }
    fn pre_fn(&mut self, st: &Stmt, awaiting_declaration: bool) -> Result<()> {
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
            if *extension && params.is_empty() {
                return Err(self.error(st.span, "type", "an extension requires a receiver"));
            }
            if *extension && params[0].default.is_some() {
                return Err(self.error(
                    st.span,
                    "type",
                    "an extension receiver cannot have a default",
                ));
            }
            let mut ts = vec![];
            let mut obligations = vec![];
            for param in params {
                ts.push(if let Some(t) = &param.annotation {
                    self.parameter_type(t, &mut obligations)?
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
            b.constraints = obligations;
            b.params = Some(
                params[usize::from(*extension)..]
                    .iter()
                    .map(|p| Parameter {
                        label: p.name().map(str::to_owned),
                        default: p.default.as_ref().map(|e| (e.span, None)),
                    })
                    .collect(),
            );
            b.effect = Some(self.effect());
            self.deferred.insert(
                b.effect.unwrap(),
                DeferredFunction {
                    statement: st.clone(),
                    depth: self.scopes.len(),
                    enclosing_effect: self.current,
                    awaiting_declaration,
                    enclosing_return: self.ret.clone(),
                    enclosing_loops: self.loops,
                },
            );
            let slots: Set<_> = params
                .iter()
                .enumerate()
                .filter_map(|(i, param)| param.readonly.then_some(i))
                .collect();
            let Y::Fn(_, _, contract) = &b.ty else {
                unreachable!()
            };
            contract.add(&slots);
            self.effects[b.effect.unwrap()].readonly_params = slots;
            if *extension {
                let slot = self.implementations.len();
                self.layout().extensions.insert(name.clone(), slot);
                b.mutator = params[0].mutable;
                let target = (self.path.clone(), name.clone());
                b.method_target = Some(target.clone());
                self.implementations.insert(target, b.clone());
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
        if id.and_then(|id| self.deferred.get(&id)).is_some_and(|deferred| deferred.awaiting_declaration) {
            return Ok(());
        }
        let Some(deferred) = id.and_then(|id| self.deferred.remove(&id)) else {
            return Ok(());
        };
        let S::Fn {
            name,
            params,
            body,
            extension,
            ..
        } = &deferred.statement.kind
        else {
            unreachable!()
        };
        let child_scopes = self.scopes.split_off(deferred.depth);
        let mut b = (if *extension {
            self.method(name)
        } else {
            self.find(name).cloned()
        })
        .unwrap();
        let Y::Fn(ts, out, _) = self.norm(&b.ty) else {
            unreachable!()
        };
        let previous = std::mem::replace(&mut self.current, deferred.enclosing_effect);
        let previous_return = std::mem::replace(&mut self.ret, deferred.enclosing_return);
        let previous_loops = std::mem::replace(&mut self.loops, deferred.enclosing_loops);
        let mut monomorphic_defaults = Vec::new();
        for (slot, (param, ty)) in params.iter().zip(&ts).enumerate() {
            if let Some(default) = &param.default {
                let value = self.expr_hinted(default, false, Some(&self.norm(ty)))?;
                self.unify(default.span, ty, &value)?;
                let origin = self.origin(default);
                let slots = Rc::make_mut(b.params.as_mut().unwrap());
                slots[slot - usize::from(*extension)].default = Some((default.span, origin));
                if !syntactic(default)
                    || origin.is_some_and(|id| self.effects[id].capture)
                    || matches!(&default.kind, E::Name(name) if self.find(name).is_some_and(|b| b.mutable))
                {
                    monomorphic_defaults.push(value);
                }
            }
        }
        self.current = previous;
        self.ret = previous_return;
        self.loops = previous_loops;
        self.function(b.effect.unwrap(), params, body, &ts, &out, &b.constraints)?;
        if !self.effects[b.effect.unwrap()].capture {
            self.generalize(&mut b, Some(name), &monomorphic_defaults)?;
        }
        if *extension {
            self.implementations
                .insert(b.method_target.clone().unwrap(), b.clone());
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
        obligations: &[Req],
    ) -> Result<()> {
        let mut bound = Set::new();
        for r in obligations
            .iter()
            .filter(|r| matches!(r.kind, Check::Bound))
        {
            let Y::Var(id) = r.args[0] else {
                unreachable!()
            };
            if !bound.insert(id) {
                continue;
            }
            if !matches!(self.norm(&r.args[0]), Y::Var(_)) {
                return Err(self.error(
                    r.span,
                    "type",
                    "a constrained receiver was specialized before checking",
                ));
            }
            self.rigid.insert(
                id,
                obligations
                    .iter()
                    .filter(|o| o.args[0] == r.args[0])
                    .cloned()
                    .collect(),
            );
        }
        let (cur, ret, lp) = (
            self.current.replace(id),
            self.ret.replace(ReturnSites::new(out.clone())),
            self.loops,
        );
        self.loops = 0;
        self.scopes.push(Scope::default());
        for (slot, (param, t)) in params.iter().zip(args).enumerate() {
            let p = &param.pattern;
            self.pattern(p, t)?;
            self.check_binding_coverage(p, t);
            if let P::Name(n) = &p.kind {
                let effect = self.parameter_effect(id, slot);
                let binding = self.scope().values.get_mut(n).unwrap();
                binding.effect = Some(effect);
                binding.mutable = param.mutable;
                binding.owner = Some(id);
            }
        }
        self.stmts_mode(body, true)?;
        self.record_factory(id, body);
        let span = body.last().map_or([0, 0], |s| s.span);
        self.finish_returns(span, out)?;
        if !bound.is_empty() {
            self.solve()?;
            for id in bound {
                self.rigid.remove(&id);
            }
        }
        self.scopes.pop();
        self.current = cur;
        self.ret = ret;
        self.loops = lp;
        Ok(())
    }
    pub(super) fn block_mode(&mut self, body: &Block, returning: bool) -> Result<Y> {
        self.scopes.push(Scope::default());
        let res = self.stmts_mode(body, returning);
        self.scopes.pop();
        res
    }
    pub(super) fn stmts(&mut self, body: &Block) -> Result<Y> {
        self.stmts_mode(body, false)
    }
    pub(super) fn stmts_mode(&mut self, body: &Block, returning: bool) -> Result<Y> {
        for st in body {
            if matches!(st.kind, S::Fn { .. }) {
                self.pre_fn(st, true)?;
            }
        }
        let Some((last, prefix)) = body.split_last() else {
            let unit = atom("Unit");
            if returning {
                self.return_site([0, 0], unit.clone(), None);
            }
            return Ok(unit);
        };
        for st in prefix {
            self.statement(st, false)?;
        }
        if returning {
            if let S::Expr(expr) = &last.kind {
                return self.return_expr(expr, last);
            }
        }
        let result = self.statement(last, false)?;
        if returning
            && !matches!(
                last.kind,
                S::Return(_) | S::Break | S::Continue | S::Leave(_)
            )
        {
            self.return_site(last.span, result.clone(), None);
        }
        Ok(result)
    }
    fn statement(&mut self, st: &Stmt, top: bool) -> Result<Y> {
        let s = st.span;
        match &st.kind {
            S::Concept(..) | S::Type(..) if top => {}
            S::Concept(..) | S::Type(..) | S::Export(_) => {
                return Err(self.error(s, "module", "declaration requires module scope"))
            }
            S::Fn {
                name, extension, ..
            } => {
                let b = (if *extension {
                    self.method(name)
                } else {
                    self.find(name).cloned()
                })
                .unwrap();
                if let Some(deferred) = b.effect.and_then(|id| self.deferred.get_mut(&id)) {
                    deferred.awaiting_declaration = false;
                }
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
                self.require(e.span, Check::Output(Output::Encode), vec![t]);
            }
            S::Let(p, _, e) | S::Expect(p, e) => {
                let intrinsic = match (&st.kind, &e.kind) {
                    (S::Let(_, None, _), E::Name(n))
                        if top
                            && crate::runtime_module(&self.path)
                            && matches!(p.kind, P::Name(_))
                            && self.find(n).is_none()
                            && n.starts_with("__") =>
                    {
                        Some(crate::Intrinsic::resolve(n).ok_or_else(|| {
                            self.error(e.span, "type", format!("unknown value {n}"))
                        })?)
                    }
                    _ => None,
                };
                let annotation = if let S::Let(_, Some(a), _) = &st.kind {
                    Some(self.annotation(a)?)
                } else {
                    None
                };
                let ty = match intrinsic {
                    Some(op) => {
                        self.layout().intrinsics.insert(e.span[0], op);
                        self.intrinsic_signature(op, e.span)?
                    }
                    None => self.expr_hinted(e, false, annotation.as_ref())?,
                };
                if let Some(req) = annotation {
                    self.unify(e.span, &req, &ty)?;
                }
                let mut names = vec![];
                p.visit_bindings(false, &mut |name, computed| {
                    names.push((name.to_owned(), computed))
                });
                let mut previous = Map::new();
                if top {
                    for (n, _) in &names {
                        if let Some(v) = self.scope().values.remove(n) {
                            previous.insert(n.clone(), v.ty);
                        }
                    }
                }
                self.pattern(p, &ty)?;
                if matches!(&st.kind, S::Let(..)) {
                    self.check_binding_coverage(p, &ty);
                }
                for (n, placeholder) in previous {
                    let ty = self.find(&n).unwrap().ty.clone();
                    self.unify(s, &placeholder, &ty)?;
                }
                let effect = self.origin(e);
                let safe = effect.is_none_or(|id| !self.effects[id].capture);
                for (n, computed) in names {
                    let mut b = self.scope().values.remove(&n).unwrap();
                    if matches!(p.kind, P::Name(_)) {
                        b.intrinsic = intrinsic;
                        b.effect = effect;
                        b.matcher = matches!(e.kind, E::Match(None, _))
                            || matches!(&e.kind,E::Name(n) if self.find(n).is_some_and(|b|b.matcher));
                    }
                    if !computed
                        && syntactic(e)
                        && safe
                        && !matches!(&e.kind,E::Name(n) if self.find(n).is_some_and(|b|b.mutable))
                    {
                        self.generalize(&mut b, None, &[])?;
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
                let req = ann.as_ref().map(|a| self.annotation(a)).transpose()?;
                let ty = self.expr_hinted(e, false, req.as_ref())?;
                if let Some(req) = req {
                    self.unify(e.span, &req, &ty)?;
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
            S::Assign(place, op, e) if op == APPEND => {
                let slot = self
                    .find(COLLECTOR)
                    .cloned()
                    .filter(|b| b.owner == self.current)
                    .ok_or_else(|| self.error(s, "type", "yield outside collect"))?;
                let item = self.expr(e)?;
                self.unify(e.span, &slot.ty, &list(item))?;
                self.write_target(place)?;
            }
            S::Assign(place, op, e) => {
                let t = match (&place.kind, op.as_str()) {
                    (E::Index(x, k, d), "=") => {
                        self.index_type(x, k, d.as_deref(), place.span, false)?
                    }
                    _ => self.expr(place)?,
                };
                self.write_target(place)?;
                let v = self.expr_hinted(e, false, Some(&self.norm(&t)))?;
                if op == UPDATE {
                    self.unify(s, &v, &fun(vec![t.clone()], t))?;
                    self.call_effect(self.origin(e), vec![None], s);
                    return Ok(atom("Unit"));
                }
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
            S::While(subject, body, pattern) => {
                let t = self.expr(subject)?;
                self.scopes.push(Scope::default());
                if let Some(pat) = pattern {
                    self.pattern(pat, &t)?;
                } else {
                    self.unify(subject.span, &t, &atom("Bool"))?;
                }
                self.loops += 1;
                self.stmts(body)?;
                self.loops -= 1;
                self.scopes.pop();
            }
            S::For {
                target,
                pat,
                domain,
                body,
                ..
            } => {
                let d = self.expr(domain)?;
                let elem = self.fresh();
                self.iteration(domain.span, d, elem.clone());
                self.scopes.push(Scope::default());
                self.pattern(pat, &elem)?;
                let source_loop = usize::from(target.is_none());
                self.loops += source_loop;
                self.stmts(body)?;
                self.loops -= source_loop;
                self.scopes.pop();
            }
            S::Return(e) => {
                if self.ret.is_none() {
                    return Err(self.error(s, "type", "return outside a function"));
                }
                self.return_expr(e, st)?;
                return Ok(self.fresh());
            }
            S::Leave(_) => return Ok(Y::Never),
            S::Break | S::Continue => {
                if self.loops == 0 {
                    return Err(self.error(s, "type", "loop control outside a loop"));
                }
                return Ok(self.fresh());
            }
        }
        Ok(atom("Unit"))
    }
}
