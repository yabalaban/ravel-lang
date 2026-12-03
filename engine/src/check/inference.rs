use super::*;

impl Y {
    pub(super) fn contains_type_argument(&self, ty: &Y) -> bool {
        let contains = |child: &Y| child == ty || child.contains_type_argument(ty);
        match self {
            Y::Named(_, args) | Y::Tuple(args) => args.iter().any(contains),
            Y::Record(fields) => fields.values().any(contains),
            Y::Fn(args, out, _) => contains(out) || args.iter().any(contains),
            _ => false,
        }
    }

    fn map_vars(&self, f: &mut impl FnMut(Id) -> Y) -> Y {
        match self {
            Y::Never => Y::Never,
            Y::Var(v) => f(*v),
            Y::Named(n, a) => app(n, a.iter().map(|t| t.map_vars(f)).collect()),
            Y::Fn(p, r, contract) => Y::Fn(
                p.iter().map(|t| t.map_vars(f)).collect(),
                Box::new(r.map_vars(f)),
                contract.clone(),
            ),
            Y::Record(r) => Y::Record(r.iter().map(|(n, t)| (n.clone(), t.map_vars(f))).collect()),
            Y::Tuple(a) => Y::Tuple(a.iter().map(|t| t.map_vars(f)).collect()),
        }
    }
    pub(super) fn replace(&self, sub: &Map<Id, Y>) -> Y {
        self.map_vars(&mut |v| sub.get(&v).cloned().unwrap_or(Y::Var(v)))
    }
}
impl Cx<'_> {
    pub(super) fn fresh(&mut self) -> Y {
        let n = self.vars.len();
        self.vars.push(None);
        Y::Var(n)
    }
    pub(super) fn norm(&self, t: &Y) -> Y {
        t.map_vars(&mut |v| {
            self.vars[v]
                .as_ref()
                .map(|x| self.norm(x))
                .unwrap_or(Y::Var(v))
        })
    }
    // Read the substitution graph without allocating a normalized type tree.
    fn visit_free(&self, ty: &Y, visit: &mut impl FnMut(Id)) {
        match ty {
            Y::Never => {}
            Y::Var(v) => match &self.vars[*v] {
                Some(t) => self.visit_free(t, visit),
                None => visit(*v),
            },
            Y::Tuple(ts) | Y::Named(_, ts) => ts.iter().for_each(|t| self.visit_free(t, visit)),
            Y::Record(fs) => fs.values().for_each(|t| self.visit_free(t, visit)),
            Y::Fn(ts, out, _) => {
                ts.iter().for_each(|t| self.visit_free(t, visit));
                self.visit_free(out, visit);
            }
        }
    }

    pub(super) fn free(&self, t: &Y) -> Set<Id> {
        let mut vars = Set::new();
        self.visit_free(t, &mut |v| {
            vars.insert(v);
        });
        vars
    }
    pub(super) fn unify(&mut self, span: Range, a: &Y, b: &Y) -> Result<()> {
        self.unify_inner(span, a, b, true)
    }

    // Bottom compatibility is for a computation that may not produce a
    // value. It must not flow through invariant positions in a value type.
    fn unify_inner(&mut self, span: Range, a: &Y, b: &Y, bottom: bool) -> Result<()> {
        // A fixed result slot used by several branches may have seen only
        // diverging branches so far. A returning branch fixes its real type.
        let (left, right) = (self.norm(a), self.norm(b));
        if bottom {
            for (slot, current, other) in [(a, &left, &right), (b, &right, &left)] {
                if let (Y::Var(i), Y::Never) = (slot, current) {
                    if !matches!(other, Y::Never | Y::Var(_)) {
                        self.vars[*i] = Some(other.clone());
                        return Ok(());
                    }
                }
            }
        }
        let (a, b) = (left, right);
        if matches!((&a, &b), (Y::Var(x), Y::Var(y)) if x == y) {
            return Ok(());
        }
        match (&a, &b) {
            (Y::Var(v), x) | (x, Y::Var(v)) if self.rigid.contains_key(v) => match x {
                Y::Never => {}
                Y::Var(other) if !self.rigid.contains_key(other) => {
                    self.vars[*other] = Some(Y::Var(*v))
                }
                _ => {
                    return Err(self.error(
                        span,
                        "type",
                        "body specializes a constrained parameter",
                    ))
                }
            },
            (Y::Var(v), x) | (x, Y::Var(v)) => {
                if x.contains_type_argument(&Y::Var(*v)) {
                    return Err(self.error(span, "type", "recursive type inferred"));
                }
                self.vars[*v] = Some(x.clone());
            }
            (Y::Never, Y::Never) => {}
            (Y::Never, _) | (_, Y::Never) if bottom => {}
            (Y::Fn(p, r, left), Y::Fn(q, s, right)) if p.len() == q.len() => {
                left.merge(right);
                self.unify_inner(span, r, s, false)?;
                for (l, r) in p.iter().zip(q) {
                    self.unify_inner(span, l, r, false)?;
                }
            }
            (Y::Fn(p, _, _), Y::Fn(q, _, _)) => {
                return Err(self.error(span, "type", format!(
                    "function arity mismatch: expected {} parameter(s), found {}", p.len(), q.len()
                )));
            }
            (Y::Tuple(p), Y::Tuple(q)) if p.len() == q.len() => {
                for (l, r) in p.iter().zip(q) {
                    self.unify_inner(span, l, r, false)?;
                }
            }
            (Y::Named(n, p), Y::Named(m, q)) if n == m && p.len() == q.len() => {
                for (l, r) in p.iter().zip(q) {
                    self.unify_inner(span, l, r, false)?;
                }
            }
            (Y::Record(p), Y::Record(q)) if p.keys().eq(q.keys()) => {
                for (k, t) in p {
                    self.unify_inner(span, t, &q[k], false)?;
                }
            }
            _ => return Err(self.error(span, "type", format!("expected {a}, found {b}"))),
        }
        Ok(())
    }
    pub(super) fn join_branches(&mut self, span: Range, left: &Y, right: &Y) -> Result<Y> {
        let a = self.norm(left);
        let b = self.norm(right);
        match (&a, &b) {
            (Y::Never, _) => Ok(b),
            (_, Y::Never) => Ok(a),
            (Y::Fn(p, r, contract), Y::Fn(q, s, other)) if p.len() == q.len() => {
                for (x, y) in p.iter().zip(q) {
                    self.unify_inner(span, x, y, false)?;
                }
                let output = self.join_branches(span, r, s)?;
                contract.merge(other);
                Ok(Y::Fn(p.clone(), Box::new(output), contract.clone()))
            }
            _ => {
                self.unify(span, left, right)?;
                Ok(self.norm(left))
            }
        }
    }

    pub(super) fn require(&mut self, s: Range, k: Check, args: Vec<Y>) {
        self.pending.push(Req {
            access: self.path.clone(),
            evidence: vec![],
            kind: k,
            path: self.path.clone(),
            args,
            span: s,
        });
    }
    pub(super) fn instance(&mut self, b: &Binding, site: Range) -> Y {
        let sub = b.vars.iter().map(|k| (*k, self.fresh())).collect();
        let ty = self.norm(&b.ty).replace(&sub);
        for req in &b.constraints {
            let mut r = req.clone();
            r.path = self.path.clone();
            r.span = site;
            r.args = r.args.iter().map(|t| self.norm(t).replace(&sub)).collect();
            self.pending.push(r);
        }
        ty
    }
    pub(super) fn generalize(
        &mut self,
        b: &mut Binding,
        exclude: Option<&str>,
        retained: &[Y],
    ) -> Result<()> {
        self.solve()?;
        let mut vars = self.free(&b.ty);
        vars.extend(
            b.constraints
                .iter()
                .flat_map(|r| &r.args)
                .flat_map(|t| self.free(t)),
        );
        // A closed signature has no starting variable from which a pending
        // constraint could become reachable. Avoid walking all prior bindings.
        if vars.is_empty() && self.empty.is_empty() {
            b.vars.clear();
            return Ok(());
        }
        let mut env = retained
            .iter()
            .flat_map(|ty| self.free(ty))
            .collect::<Set<_>>();
        for (i, s) in self.scopes.iter().enumerate() {
            for (n, v) in s.values.iter().chain(s.methods.iter()) {
                if i + 1 == self.scopes.len() && exclude == Some(n.as_str()) {
                    continue;
                }
                self.visit_free(&v.ty, &mut |id| {
                    if !v.vars.contains(&id) {
                        env.insert(id);
                    }
                });
            }
        }
        // Associated types may be absent from the signature. Each pending
        // obligation contributes one fixed set throughout this closure.
        let pending = std::mem::take(&mut self.pending)
            .into_iter()
            .map(|r| {
                let free: Set<_> = r.args.iter().flat_map(|t| self.free(t)).collect();
                (r, free)
            })
            .collect::<Vec<_>>();
        vars.retain(|v| !env.contains(v));
        loop {
            let prev = vars.len();
            for (_, free) in &pending {
                if !free.is_disjoint(&vars) {
                    vars.extend(free.difference(&env).copied());
                }
            }
            if prev == vars.len() {
                break;
            }
        }
        for (r, free) in pending {
            if free.is_disjoint(&vars) {
                self.pending.push(r);
            } else {
                b.constraints.push(r);
            }
        }
        let empties = std::mem::take(&mut self.empty);
        for e in empties {
            if !self.free(&e.0).is_subset(&vars) {
                self.empty.push(e);
            }
        }
        b.vars = vars;
        Ok(())
    }
    /// Declarations supply their named parameters and must fix their entire shape.
    /// Annotations may introduce a fresh inference variable at each underscore.
    pub(super) fn translate(&mut self, t: &Ty, params: Option<&Map<String, Y>>) -> Result<Y> {
        let rec = |cx: &mut Self, a: &[Ty]| {
            a.iter()
                .map(|x| cx.translate(x, params))
                .collect::<Result<Vec<_>>>()
        };
        Ok(match &t.kind {
            T::Named(n, _) if n == "_" => {
                if params.is_some() {
                    return Err(self.error(
                        t.span,
                        "type",
                        "an inferred type is only allowed in an annotation",
                    ));
                }
                self.fresh()
            }
            // Lowering a text-pattern syntax capture creates an annotation with
            // the unspellable qualified identity. A caller may shadow Pattern.
            T::Named(n, args) if n == crate::PATTERN_TYPE => {
                self.require_pattern(t.span)?;
                app(crate::PATTERN_TYPE, rec(self, args)?)
            }
            T::Named(n, args) => {
                if let Some(p) = params.and_then(|p| p.get(n)) {
                    if !args.is_empty() {
                        return Err(self.error(
                            t.span,
                            "type",
                            "type parameter cannot accept arguments",
                        ));
                    }
                    return Ok(p.clone());
                }
                let (name, arity) = if let Some(id) = self.typename(n) {
                    let l = self.decls[&id].vars.len();
                    (id, l)
                } else {
                    let count = match n.as_str() {
                        "Int" | "Bool" | "Char" | "Unit" => 0,
                        "Array" => 1,
                        "OrderedMap" => 2,
                        _ => return Err(self.error(t.span, "type", format!("unknown type {n}"))),
                    };
                    (n.clone(), count)
                };
                if args.len() != arity {
                    return Err(self.error(
                        t.span,
                        "type",
                        format!(
                            "{name} expects {arity} type arguments, found {}",
                            args.len()
                        ),
                    ));
                }
                let args = rec(self, args)?;
                self.apply_type(&name, args)
            }
            T::Fn(a, r) => fun(rec(self, a)?, self.translate(r, params)?),
            T::Tuple(a) => Y::Tuple(rec(self, a)?),
            T::Record(fs) => Y::Record(self.declared_fields(fs, params)?),
        })
    }
    /// Collect the hashability obligations of an application without expanding
    /// recursive types. Nominal declarations carry their inferred obligations
    /// on their formal parameters, including obligations from other modules.
    pub(super) fn storage_bounds(&mut self, ty: &Y, span: Range) {
        match ty {
            Y::Named(n, args) => {
                if n == "OrderedMap" {
                    self.require(span, Check::Key, vec![args[0].clone()]);
                }
                if let Some(decl) = self.decls.get(n) {
                    let keys = decl
                        .vars
                        .iter()
                        .zip(args)
                        .filter(|(v, _)| decl.key_params.contains(v))
                        .map(|(_, arg)| arg.clone())
                        .collect::<Vec<_>>();
                    for key in keys {
                        self.require(span, Check::Key, vec![key]);
                    }
                }
                for arg in args {
                    self.storage_bounds(arg, span);
                }
            }
            Y::Fn(args, result, _) => {
                for arg in args {
                    self.storage_bounds(arg, span);
                }
                self.storage_bounds(result, span);
            }
            Y::Tuple(items) => {
                for item in items {
                    self.storage_bounds(item, span);
                }
            }
            Y::Record(fields) => {
                for item in fields.values() {
                    self.storage_bounds(item, span);
                }
            }
            Y::Var(_) | Y::Never => {}
        }
    }
    pub(super) fn annotation(&mut self, node: &Ty) -> Result<Y> {
        let ty = self.translate(node, None)?;
        self.storage_bounds(&ty, node.span);
        Ok(ty)
    }

    // Find the parameters that actually contribute a value to each nominal
    // representation. Recursive declarations can forward a parameter through
    // one another, so propagate until no declaration gains a represented slot.
    pub(super) fn infer_represented_parameters(&mut self, declarations: &[(String, Range)]) {
        fn visit(t: &Y, decls: &Map<String, Decl>, vars: &mut Set<Id>) {
            match t {
                Y::Var(id) => {
                    vars.insert(*id);
                }
                Y::Named(n, args) if decls.contains_key(n) => {
                    for i in &decls[n].represented {
                        visit(&args[*i], decls, vars);
                    }
                }
                Y::Named(_, args) | Y::Tuple(args) => {
                    for arg in args {
                        visit(arg, decls, vars);
                    }
                }
                Y::Record(fields) => {
                    for field in fields.values() {
                        visit(field, decls, vars);
                    }
                }
                Y::Fn(..) | Y::Never => {}
            }
        }
        loop {
            let mut changed = false;
            for (name, _) in declarations {
                let decl = &self.decls[name];
                let mut used = Set::new();
                for ty in decl
                    .fields
                    .iter()
                    .flat_map(|fs| fs.values())
                    .chain(decl.variants.values().flatten())
                {
                    visit(ty, &self.decls, &mut used);
                }
                let slots = decl
                    .vars
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| used.contains(v).then_some(i))
                    .collect();
                let decl = self.decls.get_mut(name).unwrap();
                changed |= decl.represented != slots;
                decl.represented = slots;
            }
            if !changed {
                break;
            }
        }
    }

    /// A field in A<T> may refer to B<T> before B's key constraint is
    /// discovered. Each pass only adds constraints, and the number of nominal
    /// parameters in a source bundle is finite.
    pub(super) fn infer_key_parameters(&mut self, declarations: &[(String, Range)]) -> Result<()> {
        let surrounding = std::mem::take(&mut self.pending);
        loop {
            let mut changed = false;
            for (name, span) in declarations {
                let decl = &self.decls[name];
                let members = decl
                    .fields
                    .iter()
                    .flat_map(|fs| fs.values())
                    .chain(decl.variants.values().flatten())
                    .chain(decl.alias.iter())
                    .cloned()
                    .collect::<Vec<_>>();
                for member in &members {
                    self.storage_bounds(member, *span);
                }
                self.solve()?;
                let residual = std::mem::take(&mut self.pending);
                let decl = self.decls.get_mut(name).unwrap();
                for requirement in residual {
                    // solve() decomposes structural hashability until every
                    // remaining obligation is on a declaration parameter.
                    if let [Y::Var(param)] = requirement.args.as_slice() {
                        changed |= decl.key_params.insert(*param);
                    }
                }
            }
            if !changed {
                break;
            }
        }
        self.pending = surrounding;
        for (name, span) in declarations {
            let decl = &self.decls[name];
            let obligations = decl
                .key_params
                .iter()
                .map(|p| Req {
                    access: self.path.clone(),
                    evidence: vec![],
                    kind: Check::Key,
                    args: vec![Y::Var(*p)],
                    path: self.path.clone(),
                    span: *span,
                })
                .collect::<Vec<_>>();
            for tag in decl.variants.keys().cloned().collect::<Vec<_>>() {
                self.scope()
                    .values
                    .get_mut(&tag)
                    .unwrap()
                    .constraints
                    .extend(obligations.clone());
            }
        }
        Ok(())
    }
    pub(super) fn declared_fields(
        &mut self,
        fs: &[(String, Ty)],
        ps: Option<&Map<String, Y>>,
    ) -> Result<Map<String, Y>> {
        let mut m = Map::new();
        for (n, t) in fs {
            if m.insert(n.clone(), self.translate(t, ps)?).is_some() {
                return Err(self.error(t.span, "type", format!("duplicate field {n}")));
            }
        }
        Ok(m)
    }
    pub(super) fn fields(&self, t: &Y) -> Option<Map<String, Y>> {
        self.fields_from(t, &self.path)
    }
    pub(super) fn fields_from(&self, t: &Y, access: &str) -> Option<Map<String, Y>> {
        match t {
            Y::Record(r) => Some(r.clone()),
            Y::Named(n, args) => {
                let decl = self.decls.get(n)?;
                if decl
                    .field_owner
                    .as_deref()
                    .is_some_and(|owner| owner != access)
                {
                    return None;
                }
                let sub = decl
                    .vars
                    .iter()
                    .copied()
                    .zip(args.iter().cloned())
                    .collect();
                Some(
                    decl.fields
                        .as_ref()?
                        .iter()
                        .map(|(n, t)| (n.clone(), t.replace(&sub)))
                        .collect(),
                )
            }
            _ => None,
        }
    }
    pub(super) fn solve(&mut self) -> Result<()> {
        let path = self.path.clone();
        loop {
            let mut rest = vec![];
            let mut progress = false;
            for mut r in std::mem::take(&mut self.pending) {
                self.path = r.path.clone();
                r.args = r.args.iter().map(|t| self.norm(t)).collect();
                if self.step(&r)? {
                    progress = true;
                } else {
                    rest.push(r);
                }
            }
            self.pending.extend(rest);
            if !progress {
                break;
            }
        }
        self.path = path;
        Ok(())
    }
    fn step(&mut self, r: &Req) -> Result<bool> {
        let t = &r.args[0];
        if matches!(r.kind, Check::Bound) {
            return Ok(true);
        }
        if let Check::Required(operation) = &r.kind {
            return self.resolve_requirement(r, operation);
        }
        if matches!(t, Y::Var(id) if self.rigid.contains_key(id))
            || matches!(t, Y::Record(_))
            || matches!(t, Y::Named(n, _) if n != TEXT_TYPE && self.decls.contains_key(n))
        {
            match r.kind {
                Check::Ord(effect) => return self.check_ordering(r, effect),
                Check::Iter(effect) => return self.check_user_iteration(r, effect),
                Check::Index(..) | Check::Contains(_) | Check::WritableIndex(_) => {
                    return self.check_collection_operation(r)
                }
                _ => {}
            }
        }
        if let Y::Var(id) = t {
            if let Some(bounds) = self.rigid.get(id) {
                if bounds.iter().any(|known| {
                    matches!(
                        (&r.kind, &known.kind),
                        (Check::Eq, Check::Eq | Check::Key) | (Check::Key, Check::Key)
                    )
                }) {
                    return Ok(true);
                }
                return Err(self.error(
                    r.span,
                    "type",
                    format!("the concept does not promise {:?}", r.kind),
                ));
            }
            return Ok(false);
        }
        let s = r.span;
        if t == &Y::Never {
            if matches!(
                r.kind,
                Check::Index(..) | Check::Field(_) | Check::WritableField(_) | Check::Member(..)
            ) {
                self.unify(s, r.args.last().unwrap(), t)?;
            }
            return Ok(true);
        }
        let name = if let Y::Named(n, _) = t {
            n.as_str()
        } else {
            ""
        };
        let args = if let Y::Named(_, a) = t {
            a.as_slice()
        } else {
            &[]
        };
        let valid = match &r.kind {
            Check::Required(_) => unreachable!(),
            Check::Iter(_) | Check::StorageIter | Check::Contains(_) => {
                let elem = match name {
                    "Array" => Some(args[0].clone()),
                    TEXT_TYPE => Some(atom("Char")),
                    "OrderedMap" if matches!(r.kind, Check::Contains(_)) => Some(args[0].clone()),
                    "OrderedMap" => Some(pair(args[0].clone(), args[1].clone())),
                    _ => None,
                };
                if let Some(v) = elem {
                    self.unify(s, &r.args[1], &v)?;
                    if matches!(r.kind, Check::Contains(_)) {
                        self.require(s, Check::Eq, vec![v]);
                    }
                    true
                } else {
                    false
                }
            }
            Check::Index(false, _, index) if matches!(t, Y::Tuple(_)) => {
                let Y::Tuple(items) = t else { unreachable!() };
                let index = index.ok_or_else(|| {
                    self.error(
                        s,
                        "type",
                        "tuple index must be a nonnegative integer literal",
                    )
                })?;
                let item = items.get(index).ok_or_else(|| {
                    self.error(
                        s,
                        "type",
                        format!("tuple index {index} outside 0..{}", items.len()),
                    )
                })?;
                self.unify(s, &r.args[2], item)?;
                true
            }
            Check::Index(..) | Check::WritableIndex(_) => {
                let defaulted = matches!(r.kind, Check::Index(true, ..));
                let writable = matches!(r.kind, Check::WritableIndex(_));
                let v = match name {
                    "OrderedMap" => Some((args[0].clone(), args[1].clone())),
                    "Array" if !defaulted => Some((atom("Int"), args[0].clone())),
                    TEXT_TYPE if !defaulted && !writable => Some((atom("Int"), atom("Char"))),
                    _ => None,
                };
                if let Some((key, elem)) = v {
                    self.unify(s, &r.args[1], &key)?;
                    self.unify(s, &r.args[2], &elem)?;
                    true
                } else {
                    false
                }
            }
            Check::Field(field) | Check::WritableField(field) => {
                if matches!(&r.kind, Check::WritableField(_))
                    && field == "run"
                    && matches!(t, Y::Named(id,_) if id == crate::PATTERN_TYPE)
                {
                    return Err(self.error(s, "effect", "a pattern driver cannot be reassigned"));
                }
                if let Some(v) = self
                    .fields_from(t, &r.access)
                    .and_then(|mut fs| fs.remove(field))
                {
                    self.unify(s, &r.args[1], &v)?;
                    true
                } else {
                    false
                }
            }
            Check::Member(n, b) => {
                if let Some(field) = self
                    .fields_from(t, &r.access)
                    .and_then(|mut fs| fs.remove(n))
                {
                    self.unify(s, &r.args[1], &field)?;
                } else {
                    let method = self.instance(b, s);
                    let Y::Fn(mut ps, out, contract) = self.norm(&method) else {
                        return Err(self.error(s, "type", "expected an extension function"));
                    };
                    self.unify(s, t, &ps.remove(0))?;
                    self.unify(s, &r.args[1], &Y::Fn(ps, out, contract.bound()))?;
                }
                true
            }
            Check::Bound => unreachable!(),
            Check::Indices => matches!(name, "Array" | TEXT_TYPE),
            Check::Ord(_) => matches!(name, "Int" | TEXT_TYPE | "Char"),
            Check::Add => {
                if matches!(t, Y::Tuple(_)) {
                    self.unify(s, t, &pair(atom("Int"), atom("Int")))?;
                    true
                } else {
                    name == "Int"
                }
            }
            Check::KeyedStorage => {
                if matches!(name, "OrderedMap" | crate::SET_TYPE) {
                    self.unify(s, &r.args[1], &args[0])?;
                    true
                } else {
                    false
                }
            }
            Check::Size => matches!(name, "Array" | "OrderedMap" | TEXT_TYPE),
            Check::Eq | Check::Key | Check::Print => {
                self.data_cap(t, &r.kind, s, &mut Set::new())?;
                true
            }
        };
        if !valid {
            return Err(self.error(
                s,
                "type",
                format!("unsupported {:?} operation for {t}", r.kind),
            ));
        }
        Ok(true)
    }
    fn data_cap(&mut self, t: &Y, kind: &Check, s: Range, seen: &mut Set<String>) -> Result<()> {
        let mut children = vec![];
        match t {
            Y::Never => return Ok(()),
            Y::Var(_) => {
                self.require(s, kind.clone(), vec![t.clone()]);
                return Ok(());
            }
            Y::Fn(..) => {
                return Err(self.error(s, "type", format!("functions cannot be used for {kind:?}")))
            }
            Y::Tuple(a) => children = a.clone(),
            Y::Record(fs) => children.extend(fs.values().cloned()),
            Y::Named(n, a) => {
                // The scalar sequence, including the empty sequence, is hashable.
                if n == TEXT_TYPE {
                    return Ok(());
                }
                if matches!(n.as_str(), crate::PATTERN_INPUT)
                    || (matches!(kind, Check::Print)
                        && self.decls.get(n).is_some_and(|d| !d.host_visible))
                {
                    return Err(self.error(s, "type", format!("{t} cannot be used for {kind:?}")));
                }
                if matches!(kind, Check::Key)
                    && matches!(n.as_str(), crate::RANGE_TYPE | "OrderedMap" | "Array")
                {
                    return Err(self.error(s, "type", format!("{t} is not hashable")));
                }
                if let Some(d) = self.decls.get(n) {
                    let represented = d.represented.clone();
                    for index in represented {
                        self.data_cap(&a[index], kind, s, &mut seen.clone())?;
                    }
                    if !seen.insert(n.clone()) {
                        return Ok(());
                    }
                    let d = &self.decls[n];
                    let sub = d.vars.iter().map(|v| (*v, Y::Never)).collect();
                    if let Some(fs) = &d.fields {
                        children.extend(fs.values().map(|t| t.replace(&sub)));
                    } else {
                        children.extend(d.variants.values().flatten().map(|t| t.replace(&sub)));
                    }
                } else {
                    children = a.clone();
                }
            }
        }
        for c in &children {
            self.data_cap(c, kind, s, &mut seen.clone())?;
        }
        Ok(())
    }
    pub(super) fn named_fresh(&mut self, n: &str, s: Range) -> Result<Y> {
        let id = if n.contains("::") && self.decls.contains_key(n) {
            n.to_owned()
        } else {
            self.typename(n)
                .ok_or_else(|| self.error(s, "type", format!("unknown type {n}")))?
        };
        let count = self.decls[&id].vars.len();
        let args = (0..count).map(|_| self.fresh()).collect();
        let ty = self.apply_type(&id, args);
        self.storage_bounds(&ty, s);
        Ok(ty)
    }
}

#[cfg(test)]
mod counter_tests {
    use crate::{compile_bundle, eval, Diagnostic, Files, PRELUDE_PATH};
    use serde_json::{json, Value};

    const COUNTER: &str = "export type Counter<K> = { counts: OrderedMap<K, Int> }\nexport extension fn at(self: Counter<_>, _ key) { self.counts[key, default: 0] }";

    fn execute(source: &str, prelude: &str) -> Result<Value, Diagnostic> {
        let project = Files::from([("main.rl".into(), source.into())]);
        let mut library = Files::from([(
            "std/text/text.rl".into(),
            include_str!("../../../std/text/text.rl").into(),
        )]);
        let mut imports = String::from("export import {Text} from \"std/text/text.rl\"\n");
        if !prelude.is_empty() {
            library.insert("std/collections/counter.rl".into(), prelude.into());
            imports.push_str("export import {Counter} from \"std/collections/counter.rl\"");
        }
        library.insert(PRELUDE_PATH.into(), imports);
        let program = compile_bundle("main.rl", &project, &library)?;
        eval::run(&program, &Files::new())
    }

    #[test]
    fn zero_default_is_specific_to_counter_and_does_not_insert() {
        let result = execute(
            r#"
var m: OrderedMap<Text,Int> = {}
m["present"] = 4
let c = Counter { counts: m }
fn get(_ xs, _ k) { xs[k] }
part 1 = (get(c,"present"), get(c,"missing"), c.counts == m)
"#,
            COUNTER,
        )
        .unwrap();
        assert_eq!(
            result["parts"][0]["value"],
            json!({"Tuple":[{"Int":"4"},{"Int":"0"},{"Bool":true}]})
        );
        let error = execute(
            "let m: OrderedMap<Text,Int> = {}\npart 1 = m[\"missing\"]",
            COUNTER,
        )
        .unwrap_err();
        assert_eq!((error.phase, error.code), ("run", "key"));
    }

    #[test]
    fn counter_keys_are_typed_and_its_subscript_is_read_only() {
        for access in [
            "part 1 = c[2]",
            "part 1 = c[\"x\", default: 9]",
            "c[\"x\"] += 1",
            "c[\"x\"] = 1",
        ] {
            let program = format!("var c: Counter<Text> = Counter {{ counts: {{}} }}\n{access}");
            let e = execute(&program, COUNTER).unwrap_err();
            assert_eq!((e.phase, e.code), ("compile", "type"), "{access}: {e:?}");
        }
    }

    #[test]
    fn a_record_named_counter_needs_a_subscript_operation() {
        let project_decl = r#"type Counter<K> = {counts: OrderedMap<K, Int>}
let c:Counter<Text> = Counter {counts: {}}
part 1 = c["absent"]"#;
        for (src, lib) in [
            (project_decl, ""),
            (
                "let c:Counter<Text> = Counter {counts: 42}\npart 1 = c[\"absent\"]",
                "export type Counter<K> = {counts:Int}",
            ),
            (
                "let c:Counter<Text> = Counter {counts: {}}\npart 1 = c[\"absent\"]",
                "export type Counter<K> = {counts:OrderedMap<K,Bool>}",
            ),
            (
                "let c = Counter {counts: 42}\npart 1 = c[\"absent\"]",
                "export type Counter = {counts:Int}",
            ),
        ] {
            let e = execute(src, lib).unwrap_err();
            assert_eq!((e.phase, e.code), ("compile", "type"), "{src}: {e:?}");
        }
    }
}
