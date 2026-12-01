use super::*;

impl Y {
    fn map_vars(&self, f: &mut impl FnMut(Id) -> Y) -> Y {
        match self {
            Y::Never => Y::Never,
            Y::Var(v) => f(*v),
            Y::Named(n, a) => app(n, a.iter().map(|t| t.map_vars(f)).collect()),
            Y::Fn(p, r) => fun(p.iter().map(|t| t.map_vars(f)).collect(), r.map_vars(f)),
            Y::Record(r) => Y::Record(r.iter().map(|(n, t)| (n.clone(), t.map_vars(f))).collect()),
            Y::Tuple(a) => Y::Tuple(a.iter().map(|t| t.map_vars(f)).collect()),
        }
    }
    fn replace(&self, sub: &Map<Id, Y>) -> Y {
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
    pub(super) fn free(&self, t: &Y) -> Set<Id> {
        let mut s = Set::new();
        self.norm(t).map_vars(&mut |v| {
            s.insert(v);
            Y::Var(v)
        });
        s
    }
    pub(super) fn unify(&mut self, span: Range, a: &Y, b: &Y) -> Result<()> {
        // A fixed result slot used by several branches may have seen only
        // diverging branches so far. A returning branch fixes its real type.
        for (slot, other) in [(a, b), (b, a)] {
            if let Y::Var(i) = slot {
                let result = self.norm(other);
                if self.norm(slot) == Y::Never && !matches!(result, Y::Never | Y::Var(_)) {
                    self.vars[*i] = Some(result);
                    return Ok(());
                }
            }
        }
        let a = self.norm(a);
        let b = self.norm(b);
        if a == b {
            return Ok(());
        }
        match (&a, &b) {
            (Y::Var(v), x) | (x, Y::Var(v)) => {
                if self.free(x).contains(v) {
                    return Err(self.error(span, "type", "recursive type inferred"));
                }
                self.vars[*v] = Some(x.clone());
            }
            (Y::Never, _) | (_, Y::Never) => {}
            (Y::Fn(p, r), Y::Fn(q, s)) if p.len() == q.len() => {
                self.unify(span, r, s)?;
                for (l, r) in p.iter().zip(q) {
                    self.unify(span, l, r)?;
                }
            }
            (Y::Tuple(p), Y::Tuple(q)) if p.len() == q.len() => {
                for (l, r) in p.iter().zip(q) {
                    self.unify(span, l, r)?;
                }
            }
            (Y::Named(n, p), Y::Named(m, q)) if n == m && p.len() == q.len() => {
                for (l, r) in p.iter().zip(q) {
                    self.unify(span, l, r)?;
                }
            }
            (Y::Record(p), Y::Record(q)) if p.keys().eq(q.keys()) => {
                for (k, t) in p {
                    self.unify(span, t, &q[k])?;
                }
            }
            _ => return Err(self.error(span, "type", format!("expected {a}, found {b}"))),
        }
        Ok(())
    }
    pub(super) fn require(&mut self, s: Range, k: Check, args: Vec<Y>) {
        self.pending.push(Req {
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
    pub(super) fn generalize(&mut self, b: &mut Binding, exclude: Option<&str>) -> Result<()> {
        self.solve()?;
        let mut vars = self.free(&b.ty);
        let mut env = Set::new();
        for (i, s) in self.scopes.iter().enumerate() {
            for (n, v) in s.values.iter().chain(s.methods.iter()) {
                if i + 1 == self.scopes.len() && exclude == Some(n.as_str()) {
                    continue;
                }
                env.extend(self.free(&v.ty).difference(&v.vars).copied());
            }
        }
        // Operation constraints carry associated types that may be absent from
        // the function's signature, e.g. the elements of an iterable.
        loop {
            let prev = vars.len();
            for r in &self.pending {
                let fv: Set<_> = r.args.iter().flat_map(|t| self.free(t)).collect();
                if fv.iter().any(|v| vars.contains(v) && !env.contains(v)) {
                    vars.extend(fv);
                }
            }
            if prev == vars.len() {
                break;
            }
        }
        vars.retain(|v| !env.contains(v));
        let mut rest = vec![];
        for r in std::mem::take(&mut self.pending) {
            let fv: Set<_> = r.args.iter().flat_map(|t| self.free(t)).collect();
            if !fv.is_disjoint(&vars) {
                b.constraints.push(r);
            } else {
                rest.push(r);
            }
        }
        self.pending = rest;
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
                        "Int" | "Bool" | "Text" | "Char" | "Unit" | "Range" => 0,
                        "List" | "Set" | "Grid" | "Graph" | "Grammar" => 1,
                        "Map" => 2,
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
                app(&name, rec(self, args)?)
            }
            T::Fn(a, r) => fun(rec(self, a)?, self.translate(r, params)?),
            T::Tuple(a) => Y::Tuple(rec(self, a)?),
            T::Record(fs) => Y::Record(self.declared_fields(fs, params)?),
        })
    }
    /// Collect the hashability obligations of an application without expanding
    /// recursive types. Nominal declarations carry their inferred obligations
    /// on their formal parameters, including obligations from other modules.
    fn storage_bounds(&mut self, ty: &Y, span: Range) {
        match ty {
            Y::Named(n, args) => {
                if matches!(n.as_str(), "Map" | "Set" | "Graph") {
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
            Y::Fn(args, result) => {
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
        match t {
            Y::Record(r) => Some(r.clone()),
            Y::Named(n, args) => {
                let decl = self.decls.get(n)?;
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
    fn counter_key(&self, args: &[Y]) -> Option<Y> {
        let [key] = args else { return None };
        let declaration = self.decls.get("std/prelude.rl::Counter")?;
        let [param] = declaration.vars.as_slice() else {
            return None;
        };
        let fields = declaration.fields.as_ref()?;
        let storage = app("Map", vec![Y::Var(*param), atom("Int")]);
        (fields.len() == 1 && fields.get("counts") == Some(&storage)).then(|| key.clone())
    }
    fn step(&mut self, r: &Req) -> Result<bool> {
        let t = &r.args[0];
        if matches!(t, Y::Var(_)) {
            return Ok(false);
        }
        let s = r.span;
        if t == &Y::Never {
            if matches!(
                r.kind,
                Check::Index(_) | Check::Field(_) | Check::Member(..)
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
        let pos = pair(atom("Int"), atom("Int"));
        let valid = match &r.kind {
            Check::Iter | Check::Contains => {
                let elem = match name {
                    "List" | "Set" => Some(args[0].clone()),
                    "Text" => Some(atom("Char")),
                    "Range" => Some(atom("Int")),
                    "Map" if matches!(r.kind, Check::Contains) => Some(args[0].clone()),
                    "Map" => Some(pair(args[0].clone(), args[1].clone())),
                    _ => None,
                };
                if let Some(v) = elem {
                    self.unify(s, &r.args[1], &v)?;
                    if matches!(r.kind, Check::Contains) {
                        self.require(s, Check::Eq, vec![v]);
                    }
                    true
                } else {
                    false
                }
            }
            Check::Index(defaulted) => {
                let v = match name {
                    "Map" => Some((args[0].clone(), args[1].clone())),
                    "std/prelude.rl::Counter" => {
                        match self.counter_key(args) {
                            Some(_) if *defaulted => {
                                return Err(self.error(s, "type", "Counter already returns zero for a missing key; use counter[key]"));
                            }
                            key => key.map(|key| (key, atom("Int"))),
                        }
                    }
                    "List" if !defaulted => Some((atom("Int"), args[0].clone())),
                    "Grid" if !defaulted => Some((pos, args[0].clone())),
                    "Text" if !defaulted => Some((atom("Int"), atom("Char"))),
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
            Check::Field(field) => {
                if let Some(v) = self.fields(t).and_then(|mut fs| fs.remove(field)) {
                    self.unify(s, &r.args[1], &v)?;
                    true
                } else {
                    false
                }
            }
            Check::Member(n, b) => {
                if let Some(field) = self.fields(t).and_then(|mut fs| fs.remove(n)) {
                    self.unify(s, &r.args[1], &field)?;
                } else {
                    let method = self.instance(b, s);
                    let Y::Fn(mut ps, out) = self.norm(&method) else {
                        return Err(self.error(s, "type", "expected an extension function"));
                    };
                    self.unify(s, t, &ps.remove(0))?;
                    self.unify(s, &r.args[1], &fun(ps, *out))?;
                }
                true
            }
            Check::WritableIndex
                if name == "std/prelude.rl::Counter" && self.counter_key(args).is_some() =>
            {
                return Err(self.error(s, "type", "Counter subscripts are read-only"));
            }
            Check::WritableIndex => matches!(name, "Map" | "Grid" | "List"),
            Check::Indices => matches!(name, "List" | "Text"),
            Check::Ord => matches!(name, "Int" | "Text" | "Char"),
            Check::Add => {
                if matches!(t, Y::Tuple(_)) {
                    self.unify(s, t, &pos)?;
                    true
                } else {
                    name == "Int"
                }
            }
            Check::Size => matches!(name, "List" | "Map" | "Set" | "Text" | "Grid" | "Range"),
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
            Y::Fn(_, _) => {
                return Err(self.error(s, "type", format!("functions cannot be used for {kind:?}")))
            }
            Y::Tuple(a) => children = a.clone(),
            Y::Record(fs) => children.extend(fs.values().cloned()),
            Y::Named(n, a) => {
                if matches!(n.as_str(), "Grammar" | "Graph")
                    || (matches!(kind, Check::Print)
                        && matches!(
                            n.as_str(),
                            "std/prelude.rl::BfsTree" | "std/prelude.rl::Routes"
                        ))
                {
                    return Err(self.error(s, "type", format!("{t} cannot be used for {kind:?}")));
                }
                if matches!(kind, Check::Key)
                    && matches!(n.as_str(), "Range" | "Set" | "Map" | "List" | "Grid")
                {
                    return Err(self.error(s, "type", format!("{t} is not hashable")));
                }
                if let Some(d) = self.decls.get(n) {
                    if !seen.insert(n.clone()) {
                        return Ok(());
                    }
                    let sub = d.vars.iter().copied().zip(a.iter().cloned()).collect();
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
        let id = self
            .typename(n)
            .ok_or_else(|| self.error(s, "type", format!("unknown type {n}")))?;
        let count = self.decls[&id].vars.len();
        let ty = app(&id, (0..count).map(|_| self.fresh()).collect());
        self.storage_bounds(&ty, s);
        Ok(ty)
    }
}

#[cfg(test)]
mod counter_tests {
    use crate::{compile_bundle, eval, Diagnostic, Files, PRELUDE_PATH};
    use serde_json::{json, Value};

    const COUNTER: &str = "export type Counter<K> = { counts: Map<K, Int> }";

    fn execute(source: &str, prelude: &str) -> Result<Value, Diagnostic> {
        let project = Files::from([("main.rl".into(), source.into())]);
        let library = Files::from([(PRELUDE_PATH.into(), prelude.into())]);
        let program = compile_bundle("main.rl", &project, &library)?;
        eval::run(&program, &Files::new())
    }

    #[test]
    fn zero_default_is_specific_to_counter_and_does_not_insert() {
        let result = execute(
            r#"
var m: Map<Text,Int> = {}
m["present"] = 4
let c = Counter { counts: m }
fn get(xs, k) { xs[k] }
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
            "let m: Map<Text,Int> = {}\npart 1 = m[\"missing\"]",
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
    fn a_counter_requires_its_standard_nominal_identity_and_storage_shape() {
        let project_decl = r#"type Counter<K> = {counts: Map<K, Int>}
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
                "export type Counter<K> = {counts:Map<K,Bool>}",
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
