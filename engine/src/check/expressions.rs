use super::*;
pub(super) fn literal(l: &Lit) -> Y {
    atom(match l {
        Lit::Unit => "Unit",
        Lit::Int(_) => "Int",
        Lit::Char(_) => "Char",
        Lit::Text(_) => "Text",
        Lit::Bool(_) => "Bool",
    })
}
impl Cx<'_> {
    pub(super) fn origin(&self, e: &Expr) -> Option<Id> {
        match &e.kind {
            E::Name(n) if n.starts_with(|c: char| c.is_ascii_uppercase()) => Some(0),
            E::Name(n) => self.find(n).and_then(|b| b.effect),
            _ => self.origins.get(&(self.path.clone(), e.span)).copied(),
        }
    }
    pub(super) fn read(&mut self, n: &str, s: Range) -> Result<Y> {
        let b = self
            .find(n)
            .ok_or_else(|| self.error(s, "type", format!("unknown value {n}")))?;
        self.ready(b.effect)?;
        let b = self.find(n).unwrap();
        if b.mutable && b.owner != self.current {
            if let Some(c) = self.current {
                self.effects[c].capture = true;
            }
        }
        Ok(self.instance(&b, s))
    }
    fn call_type(&mut self, t: &Y, args: &[Y], span: Range) -> Result<Y> {
        let out = self.fresh();
        self.unify(span, t, &fun(args.to_vec(), out.clone()))?;
        Ok(out)
    }
    pub(super) fn write_target(&mut self, e: &Expr) -> Result<()> {
        match &e.kind {
            E::Name(n) => {
                let b = self
                    .find(n)
                    .ok_or_else(|| self.error(e.span, "type", format!("unknown binding {n}")))?;
                if !b.mutable {
                    return Err(self.error(
                        e.span,
                        "type",
                        format!("cannot write through immutable binding {n}"),
                    ));
                }
                self.note_write(b.owner);
            }
            E::Field(receiver, _) => self.write_target(receiver)?,
            E::Index(receiver, _, _) => {
                self.write_target(receiver)?;
                let rt = self.expr(receiver)?;
                self.require(e.span, Check::WritableIndex, vec![rt]);
            }
            _ => {
                return Err(self.error(
                    e.span,
                    "type",
                    "mutable operation requires a writable place",
                ))
            }
        }
        Ok(())
    }
    pub(super) fn write(&mut self, e: &Expr) -> Result<()> {
        self.write_target(e)
    }
    fn trusted(&mut self, n: &str, args: &[Y], s: Range) -> Result<Y> {
        let element = self.fresh();
        let pos = pair(atom("Int"), atom("Int"));
        let signature = match n {
            "__len" => {
                self.require(s, Check::Size, vec![element.clone()]);
                fun(vec![element], atom("Int"))
            }
            "__contains" => {
                let member = self.fresh();
                self.require(s, Check::Contains, vec![element.clone(), member.clone()]);
                fun(vec![element, member], atom("Bool"))
            }
            "__indices" => {
                self.require(s, Check::Indices, vec![element.clone()]);
                fun(vec![element], atom("Range"))
            }
            "__grid" => fun(
                vec![list(list(element.clone()))],
                app("Grid", vec![element]),
            ),
            "__contains_pos" => fun(vec![app("Grid", vec![element]), pos], atom("Bool")),
            "__only_position" => {
                self.require(s, Check::Eq, vec![element.clone()]);
                fun(vec![app("Grid", vec![element.clone()]), element], pos)
            }
            "__neighbors" => {
                self.require(s, Check::Key, vec![element.clone()]);
                fun(
                    vec![app("Graph", vec![element.clone()]), element.clone()],
                    list(element),
                )
            }
            "__set" => {
                let domain = self.fresh();
                self.require(s, Check::Iter, vec![domain.clone(), element.clone()]);
                self.require(s, Check::Key, vec![element.clone()]);
                fun(vec![domain], app("Set", vec![element]))
            }
            "__empty_map" => {
                self.require(s, Check::Key, vec![element.clone()]);
                fun(vec![], app("Map", vec![element, self.fresh()]))
            }
            "__fail" => fun(vec![atom("Text")], Y::Never),
            "__push" => fun(vec![list(element.clone()), element], atom("Unit")),
            "__pop_last" => fun(vec![list(element.clone())], element),
            "__add" => {
                self.require(s, Check::Key, vec![element.clone()]);
                fun(
                    vec![app("Set", vec![element.clone()]), element],
                    atom("Unit"),
                )
            }
            _ => return Err(self.error(s, "type", format!("unknown primitive {n}"))),
        };
        self.call_type(&signature, args, s)
    }
    fn call(&mut self, callee: &Expr, args: &[Arg], s: Range) -> Result<Y> {
        if let E::Name(n) = &callee.kind {
            if n.starts_with("__") && self.path.starts_with("std/") && self.find(n).is_none() {
                let types = args
                    .iter()
                    .map(|(_, e)| self.expr(e))
                    .collect::<Result<Vec<_>>>()?;
                return self.trusted(n, &types, s);
            }
        }
        let binding = match &callee.kind {
            E::Name(n) => self.find(n),
            E::Field(_, n) => self.method(n).map(|mut b| {
                if let Some(labels) = &mut b.labels {
                    if !labels.is_empty() {
                        labels.remove(0);
                    }
                }
                b
            }),
            _ => None,
        };
        let ty = self.expr(callee)?;
        if args.iter().any(|(l, _)| l.is_some()) {
            let labels = binding.as_ref().and_then(|b| b.labels.as_ref());
            for (i, (l, _)) in args.iter().enumerate() {
                if l.is_some() && labels.and_then(|ls| ls.get(i)) != Some(l) {
                    return Err(self.error(
                        s,
                        "type",
                        format!("unexpected argument label {}", l.as_deref().unwrap()),
                    ));
                }
            }
        }
        let mut actual = vec![];
        for (_, e) in args {
            actual.push(self.expr(e)?);
        }
        let callable = self.origin(callee);
        let passed = args.iter().map(|(_, e)| self.origin(e)).collect();
        self.search_obligations(callable, args)?;
        self.call_effect(callable, passed, s);
        self.call_type(&ty, &actual, s)
    }
    pub(super) fn expr(&mut self, e: &Expr) -> Result<Y> {
        let s = e.span;
        Ok(match &e.kind {
            E::Lit(l) => literal(l),
            E::Name(n) => self.read(n, s)?,
            E::Tuple(xs) => Y::Tuple(xs.iter().map(|x| self.expr(x)).collect::<Result<_>>()?),
            E::List(xs) => {
                let ty = self.fresh();
                for x in xs {
                    let a = self.expr(x)?;
                    self.unify(x.span, &ty, &a)?;
                }
                if xs.is_empty() {
                    self.empty.push((ty.clone(), self.path.clone(), s));
                }
                list(ty)
            }
            E::Record(None, fs) if fs.is_empty() => {
                let k = self.fresh();
                let v = self.fresh();
                let ty = app("Map", vec![k.clone(), v]);
                self.require(s, Check::Key, vec![k]);
                self.empty.push((ty.clone(), self.path.clone(), s));
                ty
            }
            E::Record(name, fs) => {
                let mut fields = Map::new();
                for (n, x) in fs {
                    self.record_fields.insert(n.clone());
                    let t = self.expr(x)?;
                    if fields.insert(n.clone(), t).is_some() {
                        return Err(self.error(x.span, "type", format!("duplicate field {n}")));
                    }
                }
                let anon = Y::Record(fields);
                if let Some(n) = name {
                    let ty = self.named_fresh(n, s)?;
                    let fs = self
                        .fields(&ty)
                        .ok_or_else(|| self.error(s, "type", format!("{n} is not a record")))?;
                    self.unify(s, &Y::Record(fs), &anon)?;
                    ty
                } else {
                    anon
                }
            }
            E::Resource(path) => {
                crate::resolve(&self.path, path).map_err(|m| self.error(s, "module", m))?;
                self.note_effect(None);
                atom("Text")
            }
            E::Unary(op, x) => {
                let t = self.expr(x)?;
                let required = atom(if op == "not" { "Bool" } else { "Int" });
                self.unify(s, &required, &t)?;
                required
            }
            E::Binary(op, a, b) => {
                let left = self.expr(a)?;
                let right = self.expr(b)?;
                if op == "in" {
                    self.require(s, Check::Contains, vec![right, left]);
                    atom("Bool")
                } else {
                    self.unify(s, &left, &right)?;
                    match op.as_str() {
                        "and" | "or" => {
                            self.unify(s, &left, &atom("Bool"))?;
                            atom("Bool")
                        }
                        "==" | "!=" => {
                            self.require(s, Check::Eq, vec![left]);
                            atom("Bool")
                        }
                        "<" | "<=" | ">" | ">=" => {
                            self.require(s, Check::Ord, vec![left]);
                            atom("Bool")
                        }
                        "+" => {
                            self.require(s, Check::Add, vec![left.clone()]);
                            left
                        }
                        ".." => {
                            self.unify(s, &left, &atom("Int"))?;
                            atom("Range")
                        }
                        _ => {
                            self.unify(s, &left, &atom("Int"))?;
                            atom("Int")
                        }
                    }
                }
            }
            E::Call(c, args) => self.call(c, args, s)?,
            E::Field(x, n) => {
                let recv = self.expr(x)?;
                let result = self.fresh();
                let field = self
                    .fields(&self.norm(&recv))
                    .is_some_and(|fs| fs.contains_key(n));
                let cap = if let Some(method) = self.method(n).filter(|_| !field) {
                    if let Y::Fn(inputs, _) = self.norm(&method.ty) {
                        self.bind_method_effect(
                            x,
                            &recv,
                            n,
                            method.effect,
                            inputs.len().saturating_sub(1),
                            s,
                        )?;
                    }
                    Check::Member(n.clone(), Box::new(method))
                } else {
                    Check::Field(n.clone())
                };
                self.require(s, cap, vec![recv, result.clone()]);
                result
            }
            E::Index(x, k, d) => {
                let recv = self.expr(x)?;
                let key = self.expr(k)?;
                let val = self.fresh();
                self.require(s, Check::Index(d.is_some()), vec![recv, key, val.clone()]);
                if let Some(f) = d {
                    let t = self.expr(f)?;
                    self.unify(f.span, &val, &t)?;
                }
                val
            }
            E::Unwrap(x) => {
                let t = self.expr(x)?;
                let v = self.fresh();
                let op = self
                    .typename("Option")
                    .ok_or_else(|| self.error(s, "type", "Option is unavailable"))?;
                self.unify(s, &app(&op, vec![v.clone()]), &t)?;
                v
            }
            E::Lambda(ps, body) => {
                let id = self.effect();
                self.origins.insert((self.path.clone(), s), id);
                let args = (0..ps.len()).map(|_| self.fresh()).collect::<Vec<_>>();
                let out = self.fresh();
                self.function(id, ps, body, &args, &out)?;
                fun(args, out)
            }
            E::If(c, yes, no) => {
                let cond = self.expr(c)?;
                self.unify(c.span, &atom("Bool"), &cond)?;
                let a = self.block(yes)?;
                if let Some(no) = no {
                    let b = self.block(no)?;
                    self.unify(s, &a, &b)?;
                    if self.norm(&a) == Y::Never {
                        b
                    } else {
                        a
                    }
                } else {
                    atom("Unit")
                }
            }
            E::Collect(body) => {
                let elem = self.fresh();
                let outer = self.collect.replace(elem.clone());
                self.block(body)?;
                self.collect = outer;
                list(elem)
            }
            E::Match(subject, arms) => {
                if let Some(x) = subject {
                    let t = self.expr(x)?;
                    self.arms(arms, &t)?
                } else {
                    let t = self.fresh();
                    let id = self.effect();
                    self.origins.insert((self.path.clone(), s), id);
                    let (cur, ret, col, lp) = (
                        self.current.replace(id),
                        self.ret.take(),
                        self.collect.take(),
                        self.loops,
                    );
                    self.loops = 0;
                    let out = self.fresh();
                    self.ret = Some(out.clone());
                    let a = self.arms(arms, &t)?;
                    self.unify(s, &out, &a)?;
                    self.current = cur;
                    self.ret = ret;
                    self.collect = col;
                    self.loops = lp;
                    fun(vec![t], out)
                }
            }
            E::Grammar(rules) => {
                let out = self.fresh();
                for (seq, proj) in rules {
                    self.scopes.push(Scope::default());
                    let (t, binds) = self.sequence(seq)?;
                    for (n, b) in binds {
                        self.define(&n, Binding::new(b), s)?;
                    }
                    let t = if let Some(x) = proj {
                        let id = self.effect();
                        let owner = self.current.replace(id);
                        let value = self.expr(x)?;
                        self.current = owner;
                        self.callsafe.push((id, self.path.clone(), x.span));
                        value
                    } else {
                        t.unwrap_or_else(|| atom("Unit"))
                    };
                    self.unify(s, &out, &t)?;
                    self.scopes.pop();
                }
                app("Grammar", vec![out])
            }
            E::Parse { scan, text, seq } => {
                let t = self.expr(text)?;
                self.unify(text.span, &t, &atom("Text"))?;
                let (v, _) = self.sequence(seq)?;
                let v = v.unwrap_or_else(|| atom("Unit"));
                if *scan {
                    list(v)
                } else {
                    v
                }
            }
            E::Query {
                op,
                pat,
                domain,
                filter,
                term,
            } => {
                let d = self.expr(domain)?;
                let elem = self.fresh();
                self.require(domain.span, Check::Iter, vec![d, elem.clone()]);
                self.scopes.push(Scope::default());
                self.pattern(pat, &elem)?;
                if let Some(c) = filter {
                    let t = self.expr(c)?;
                    self.unify(c.span, &atom("Bool"), &t)?;
                }
                if let Some(c) = term {
                    let t = self.expr(c)?;
                    self.unify(c.span, &atom("Int"), &t)?;
                }
                self.scopes.pop();
                atom(if matches!(op.as_str(), "count" | "sum") {
                    "Int"
                } else {
                    "Bool"
                })
            }
            E::Graph { edges, .. } => {
                let v = self.fresh();
                for (l, r) in edges {
                    let a = self.expr(l)?;
                    self.unify(l.span, &v, &a)?;
                    if let Some(x) = r {
                        let b = self.expr(x)?;
                        self.unify(x.span, &v, &b)?;
                    }
                }
                self.require(s, Check::Key, vec![v.clone()]);
                app("Graph", vec![v])
            }
        })
    }
}
