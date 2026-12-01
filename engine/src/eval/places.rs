use super::*;

enum Segment {
    Field(String),
    Key(Value, Option<Value>),
}
struct Place {
    root: Binding,
    steps: Vec<Segment>,
}

pub struct BoundMutation {
    place: Place,
    method: String,
}

impl<'a> Context<'a> {
    fn index(&self, key: &Value, len: usize, site: Range) -> EvalResult<usize> {
        let Value::Int(i) = key else {
            return Err(self.error(site, "type", "index must be Int").into());
        };
        usize::try_from(i).ok().filter(|&n| n < len).ok_or_else(|| {
            self.error(site, "bounds", format!("index {i} outside 0..{len}"))
                .into()
        })
    }
    fn coordinate(
        &self,
        key: &Value,
        rows: &[Vec<Value>],
        site: Range,
    ) -> EvalResult<(usize, usize)> {
        if let Value::Tuple(xy) = key {
            if let [x, y] = xy.as_slice() {
                let y = self.index(y, rows.len(), site)?;
                let x = self.index(x, rows[y].len(), site)?;
                return Ok((x, y));
            }
        }
        Err(self
            .error(site, "type", "grid subscript must be an (x, y) pair")
            .into())
    }
    pub fn lookup_index(
        &self,
        base: &Value,
        key: &Value,
        site: Range,
    ) -> EvalResult<Option<Value>> {
        Ok(match base {
            Value::Map(m) => m.get(key).cloned(),
            Value::Record(Some(id), fields) if id == "std/prelude.rl::Counter" => {
                let Some(Value::Map(counts)) = fields.get("counts") else {
                    return Err(self
                        .error(site, "type", "Counter requires a counts map")
                        .into());
                };
                Some(
                    counts
                        .get(key)
                        .cloned()
                        .unwrap_or_else(|| Value::Int(0.into())),
                )
            }
            Value::List(xs) => Some(xs[self.index(key, xs.len(), site)?].clone()),
            Value::Grid(rows) => {
                let (x, y) = self.coordinate(key, rows, site)?;
                Some(rows[y][x].clone())
            }
            Value::Text(s, _) => {
                let i = self.index(key, s.chars().count(), site)?;
                s.chars().nth(i).map(Value::Char)
            }
            _ => {
                return Err(self
                    .error(site, "type", "value does not support subscripting")
                    .into())
            }
        })
    }
    pub(super) fn missing_key(&self, key: &Value, site: Range) -> Signal {
        self.error(site, "key", format!("missing map key {key:?}"))
            .into()
    }
    // Resolve a nested place once, from its root outwards. A saved default
    // supplies an intermediate map value only if the eventual write needs it.
    fn prepare(
        &mut self,
        target: &Expr,
        env: &Env,
        read: bool,
    ) -> EvalResult<(Place, Option<Value>)> {
        let site = target.span;
        match &target.kind {
            E::Name(n) => {
                let root = env.lookup(n).ok_or_else(|| {
                    self.error(site, "requirement", format!("binding {n} is uninitialized"))
                })?;
                if !root.mutable {
                    return Err(self.error(site, "type", format!("{n} is immutable")).into());
                }
                let value = read.then(|| root.cell.borrow().clone());
                Ok((
                    Place {
                        root,
                        steps: vec![],
                    },
                    value,
                ))
            }
            E::Field(base, name) => {
                let (mut place, base) = self.prepare(base, env, true)?;
                let Some(Value::Record(_, fields)) = base else {
                    return Err(self
                        .error(site, "type", "field assignment requires a record")
                        .into());
                };
                let val = fields
                    .get(name)
                    .ok_or_else(|| self.error(site, "type", format!("missing field {name}")))?;
                place.steps.push(Segment::Field(name.clone()));
                Ok((place, read.then(|| val.clone())))
            }
            E::Index(base, key, default) => {
                let (mut place, base) = self.prepare(base, env, true)?;
                let base = base.expect("read base value");
                let k = self.eval(key, env)?;
                let found = self.lookup_index(&base, &k, site)?;
                let seed = if read && found.is_none() {
                    Some(if let Some(expr) = default {
                        self.eval(expr, env)?
                    } else {
                        return Err(self.missing_key(&k, site));
                    })
                } else {
                    None
                };
                let value = if read {
                    found.or_else(|| seed.clone())
                } else {
                    None
                };
                place.steps.push(Segment::Key(k, seed));
                Ok((place, value))
            }
            _ => Err(self
                .error(site, "type", "assignment requires a writable place")
                .into()),
        }
    }
    fn descend<'v>(
        &self,
        base: &'v mut Value,
        steps: &[Segment],
        site: Range,
    ) -> EvalResult<&'v mut Value> {
        let mut value = base;
        for st in steps {
            value = match (st, value) {
                (Segment::Field(name), Value::Record(_, fs)) => fs
                    .get_mut(name)
                    .ok_or_else(|| self.error(site, "type", format!("missing field {name}")))?,
                (Segment::Key(k, seed), Value::Map(m)) => Rc::make_mut(m)
                    .entry(k.clone())
                    .or_insert_with(|| seed.clone().unwrap_or(Value::Unit)),
                (Segment::Key(k, _), Value::List(xs)) => {
                    let n = self.index(k, xs.len(), site)?;
                    &mut Rc::make_mut(xs)[n]
                }
                (Segment::Key(k, _), Value::Grid(rows)) => {
                    let (x, y) = self.coordinate(k, rows, site)?;
                    &mut Rc::make_mut(rows)[y][x]
                }
                _ => return Err(self.error(site, "type", "place cannot be modified").into()),
            }
        }
        Ok(value)
    }
    pub(super) fn assign(
        &mut self,
        target: &Expr,
        op: &str,
        rhs: &Expr,
        env: &Env,
    ) -> EvalResult<()> {
        let (p, old) = self.prepare(target, env, op != "=")?;
        let v = self.eval(rhs, env)?;
        let result = if let Some(old) = old {
            self.binary(op.trim_end_matches('='), old, v, target.span)?
        } else {
            v
        };
        *self.descend(&mut p.root.cell.borrow_mut(), &p.steps, target.span)? = result;
        Ok(())
    }
    pub(super) fn field(
        &mut self,
        target: &Expr,
        method: &str,
        args: Option<&[Arg]>,
        env: &Env,
        site: Range,
    ) -> EvalResult<Value> {
        let mut fun = env.method(method);
        if let (Some(arguments), Some(Value::Fn(f))) = (args, &fun) {
            if let FunctionBody::Lambda(params, _) = &f.body {
                let labels = params.iter().skip(1).map(|(p, _)| match &p.kind {
                    P::Name(n) => Some(n.as_str()),
                    _ => None,
                });
                if let Some(selector) = crate::overloads::call_selector(method, labels, arguments) {
                    if let Some(variant) = env.method(&selector) {
                        fun = Some(variant);
                    }
                }
            }
        }
        let mutator = matches!(method, "push" | "pop_last" | "add")
            && fun.as_ref().is_some_and(|v| is_mutator(v, method));
        let mut root = target;
        while let E::Field(next, _) | E::Index(next, ..) = &root.kind {
            root = next;
        }
        let writable = matches!(&root.kind,E::Name(n) if env.lookup(n).is_some_and(|b|b.mutable));
        let (place, value) = if mutator && writable {
            let (place, v) = self.prepare(target, env, true)?;
            (Some(place), v.expect("read receiver"))
        } else {
            (None, self.eval(target, env)?)
        };
        if let Value::Record(_, fields) = &value {
            if let Some(v) = fields.get(method) {
                return Ok(v.clone());
            }
        }
        if mutator {
            let place = place.ok_or_else(|| {
                self.error(
                    site,
                    "type",
                    format!("{method} requires a mutable receiver"),
                )
            })?;
            return Ok(Value::Mutator(Rc::new(BoundMutation {
                place,
                method: method.to_owned(),
            })));
        }
        let f = fun
            .ok_or_else(|| self.error(site, "type", format!("missing field or method {method}")))?;
        Ok(Value::Method(Rc::new(value), Rc::new(f)))
    }
    pub(super) fn mutate_bound(
        &mut self,
        bound: &BoundMutation,
        args: Vec<Value>,
        site: Range,
    ) -> EvalResult<Value> {
        let mut root = bound.place.root.cell.borrow_mut();
        let receiver = self.descend(&mut root, &bound.place.steps, site)?;
        crate::builtins::mutate(self, &bound.method, receiver, args, site)
    }
}

// Only the trusted library's receiver-first storage wrappers can write a place.
fn is_mutator(fun: &Value, method: &str) -> bool {
    let Value::Fn(f) = fun else { return false };
    if !f.path.starts_with("std/") {
        return false;
    }
    let FunctionBody::Lambda(_, body) = &f.body else {
        return false;
    };
    let [statement] = body.as_slice() else {
        return false;
    };
    let S::Expr(expr) = &statement.kind else {
        return false;
    };
    let E::Call(target, _) = &expr.kind else {
        return false;
    };
    matches!(&target.kind,E::Name(n) if n.strip_prefix("__")==Some(method))
}
