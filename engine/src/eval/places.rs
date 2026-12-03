use super::*;

#[derive(Clone)]
pub(super) enum Segment {
    Field(String),
    Key(Value, Option<Value>),
    Custom {
        key: Value,
        initial: Option<Value>,
        seed: Option<Value>,
        defaulted: bool,
    },
}
struct Place {
    root: Binding,
    steps: Vec<Segment>,
}

pub struct BoundMutation {
    place: Place,
    pub(super) function: Value,
    immediate: bool,
    // Structural getter and setter witnesses belong to the selection site.
    witness_module: Option<String>,
}

impl Binding {
    // Project a writable receiver without cloning the containing collection.
    // Structural subscripts use updated() at the call boundary and never
    // reach this path. Reading a binding must not run user code (debugger).
    pub(super) fn projected<'v>(&'v self, root: &'v Value) -> &'v Value {
        let Some(steps) = &self.projection else {
            return root;
        };
        let mut value = root;
        for step in steps.iter() {
            let next = match (step, value) {
                (Segment::Field(name), Value::Record(_, fs)) => fs.get(name),
                (Segment::Key(key, seed), Value::OrderedMap(m)) => m.get(key).or(seed.as_ref()),
                (Segment::Key(Value::Int(i), _), Value::Array(xs)) => {
                    usize::try_from(i).ok().and_then(|i| xs.get(i))
                }
                _ => None,
            };
            let Some(next) = next else {
                return &Value::Uninitialized;
            };
            value = next;
        }
        value
    }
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
    fn storage_index(&self, base: &Value, key: &Value, site: Range) -> EvalResult<Option<Value>> {
        Ok(match (base, base.packed_sequence()) {
            (_, Some(s)) => {
                let Value::Int(i) = key else {
                    return Err(self.error(site, "type", "index must be Int").into());
                };
                let ch = usize::try_from(i)
                    .ok()
                    .and_then(|n| s.offset(n))
                    .and_then(|byte| s.bytes[byte..].chars().next())
                    .ok_or_else(|| {
                        self.error(site, "bounds", format!("index {i} outside 0..{}", s.len()))
                    })?;
                Some(Value::Char(ch))
            }
            (Value::OrderedMap(m), _) => m.get(key).cloned(),
            (Value::Array(xs), _) => Some(xs[self.index(key, xs.len(), site)?].clone()),
            (Value::Tuple(xs), _) => Some(xs[self.index(key, xs.len(), site)?].clone()),
            _ => {
                return Err(self
                    .error(site, "type", "value does not support subscripting")
                    .into())
            }
        })
    }
    pub(super) fn lookup_index(
        &mut self,
        base: &Value,
        key: &Value,
        defaulted: bool,
        site: Range,
    ) -> EvalResult<Option<Value>> {
        if base.as_text().is_some() || !matches!(base, Value::Record(..) | Value::Variant(..)) {
            return self.storage_index(base, key, site);
        }
        let name = if defaulted { "lookup" } else { "at" };
        let method = self.checked_method(base.clone(), &format!("@require/{name}"), name, site)?;
        let value = self.call(method, vec![key.clone()], site)?;
        if !defaulted {
            return Ok(Some(value));
        }
        value.into_option(self, "lookup", site)
    }
    pub(super) fn missing_key(&self, key: &Value, site: Range) -> Signal {
        self.error(site, "key", format!("missing map key {key:?}"))
            .into()
    }
    // Resolve a nested place once, from its root outwards. A saved default
    // supplies an intermediate map value only if the eventual write needs it.
    fn prepare(
        &mut self,
        target: &'a Expr,
        env: &Env,
        read: bool,
    ) -> EvalResult<(Place, Option<Value>)> {
        let site = target.span;
        match &target.kind {
            E::Name(n) => {
                let mut root = env.lookup(n).ok_or_else(|| self.uninitialized(n, site))?;
                if !root.mutable {
                    return Err(self.error(site, "type", format!("{n} is immutable")).into());
                }
                let value = read
                    .then(|| self.read_binding(&root, n, site))
                    .transpose()?;
                let steps = root
                    .projection
                    .take()
                    .map(Rc::unwrap_or_clone)
                    .unwrap_or_default();
                Ok((Place { root, steps }, value))
            }
            E::Field(base, name) => {
                let (mut place, base) = self.prepare(base, env, true)?;
                let Some(fields) = base.as_ref().and_then(|v| self.visible_fields(v)) else {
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
                let custom = matches!(base, Value::Record(..) | Value::Variant(..));
                let found = if read || !custom {
                    self.lookup_index(&base, &k, default.is_some(), site)?
                } else {
                    None
                };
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
                place.steps.push(if custom {
                    Segment::Custom {
                        key: k,
                        initial: value.clone(),
                        seed,
                        defaulted: default.is_some(),
                    }
                } else {
                    Segment::Key(k, seed)
                });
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
                (Segment::Field(name), Value::Record(_, fs)) => Rc::make_mut(fs)
                    .get_mut(name)
                    .ok_or_else(|| self.error(site, "type", format!("missing field {name}")))?,
                (Segment::Key(k, seed), Value::OrderedMap(m)) => Rc::make_mut(m)
                    .entry(k.clone())
                    .or_insert_with(|| seed.clone().unwrap_or(Value::Unit)),
                (Segment::Key(k, _), Value::Array(xs)) => {
                    let n = self.index(k, xs.len(), site)?;
                    &mut Rc::make_mut(xs)[n]
                }
                _ => return Err(self.error(site, "type", "place cannot be modified").into()),
            }
        }
        Ok(value)
    }
    pub(super) fn assign(
        &mut self,
        target: &'a Expr,
        op: &str,
        rhs: &'a Expr,
        env: &Env,
    ) -> EvalResult<()> {
        let (p, old) = self.prepare(target, env, op != "=" && op != APPEND)?;
        let v = self.eval(rhs, env)?;
        if op == APPEND {
            self.edit_place(&p, false, target.span, |ctx, slot| {
                crate::builtins::mutate(ctx, crate::Intrinsic::Push, slot, vec![v], target.span)
            })?;
            return Ok(());
        }
        let result = if let Some(old) = old {
            if op == UPDATE {
                self.call(v, vec![old], target.span)?
            } else {
                self.binary(op.trim_end_matches('='), old, v, target.span)?
            }
        } else {
            v
        };
        self.edit_place(&p, false, target.span, |_, value| {
            *value = result;
            Ok(Value::Unit)
        })?;
        Ok(())
    }

    // Native paths edit storage in place. A structural update may call Ravel,
    // so release the binding borrow before invoking any getter or setter.
    fn edit_place(
        &mut self,
        place: &Place,
        refresh: bool,
        site: Range,
        edit: impl FnOnce(&mut Self, &mut Value) -> EvalResult<Value>,
    ) -> EvalResult<Value> {
        let Some(first_custom) = place
            .steps
            .iter()
            .position(|s| matches!(s, Segment::Custom { .. }))
        else {
            let mut root = place.root.cell.borrow_mut();
            let slot = self.descend(&mut root, &place.steps, site)?;
            return edit(self, slot);
        };
        let (prefix, custom) = place.steps.split_at(first_custom);
        let mut owner = place.root.cell.borrow().clone();
        for step in prefix {
            owner = match (step, &owner) {
                (Segment::Field(name), Value::Record(_, fields)) => fields
                    .get(name)
                    .cloned()
                    .ok_or_else(|| self.error(site, "type", format!("missing field {name}")))?,
                (Segment::Key(key, seed), base) => self
                    .storage_index(base, key, site)?
                    .or_else(|| seed.clone())
                    .ok_or_else(|| self.missing_key(key, site))?,
                _ => return Err(self.error(site, "type", "place cannot be modified").into()),
            };
        }
        let result = self.edit_nested(&mut owner, custom, refresh, site, edit)?;
        // The setter may itself have updated another slot in the same binding.
        *self.descend(&mut place.root.cell.borrow_mut(), prefix, site)? = owner;
        Ok(result)
    }

    fn edit_nested(
        &mut self,
        root: &mut Value,
        steps: &[Segment],
        refresh: bool,
        site: Range,
        edit: impl FnOnce(&mut Self, &mut Value) -> EvalResult<Value>,
    ) -> EvalResult<Value> {
        let n = steps
            .iter()
            .position(|s| matches!(s, Segment::Custom { .. }))
            .unwrap_or(steps.len());
        let (storage, rest) = steps.split_at(n);
        let owner = self.descend(root, storage, site)?;
        let Some((
            Segment::Custom {
                key,
                initial,
                seed,
                defaulted,
            },
            tail,
        )) = rest.split_first()
        else {
            return edit(self, owner);
        };
        let mut child = if refresh {
            self.lookup_index(owner, key, *defaulted, site)?
                .or_else(|| seed.clone())
                .ok_or_else(|| self.missing_key(key, site))?
        } else {
            initial.clone().unwrap_or(Value::Unit)
        };
        let result = self.edit_nested(&mut child, tail, refresh, site, edit)?;
        let setter = self.checked_method(owner.clone(), "@require/updated", "updated", site)?;
        *owner = self.call(setter, vec![key.clone(), child], site)?;
        Ok(result)
    }

    pub(super) fn visible_fields<'v>(
        &self,
        value: &'v Value,
    ) -> Option<&'v BTreeMap<String, Value>> {
        let Value::Record(id, fs) = value else {
            return None;
        };
        let owner = id
            .as_ref()
            .and_then(|id| self.program.private_records.get(id));
        owner
            .is_none_or(|record| record.owner == self.path)
            .then_some(fs)
    }
    pub(super) fn checked_method(
        &self,
        value: Value,
        selected: &str,
        method: &str,
        site: Range,
    ) -> EvalResult<Value> {
        let owner = match &value {
            Value::Record(Some(id), _) | Value::Variant(id, ..) => id.as_str(),
            Value::PatternInput(_) => crate::PATTERN_INPUT,
            Value::Record(None, fields) if fields.contains_key(method) => crate::ANONYMOUS_FIELD_WITNESS,
            _ => "",
        };
        let witness = self.program.witnesses.get(selected)
            .and_then(|modules| modules.get(&self.path))
            .and_then(|table| table.get(owner));
        let missing = || self.error(site, "type", format!("missing checked implementation of {method}"));
        match witness.ok_or_else(missing)? {
            crate::MethodWitness::Field => self.visible_fields(&value)
                .and_then(|fields| fields.get(method))
                .cloned()
                .ok_or_else(|| missing().into()),
            crate::MethodWitness::Extension { slot, arguments } => {
                Ok(Value::Method(Rc::new(BoundMethod {
                    receiver: value,
                    function: self.extensions[*slot].clone(),
                    plan: arguments.clone(),
                })))
            }
        }
    }
    pub(super) fn field(
        &mut self,
        target: &'a Expr,
        method: &str,
        immediate: bool,
        env: &Env,
        site: Range,
    ) -> EvalResult<Value> {
        use crate::MethodSite;
        let selection = self.program.layouts[&self.path].methods.get(&site[1]);
        let (place, value) = if matches!(selection, Some(MethodSite::Mutator(_))) {
            let (place, value) = self.prepare(target, env, true)?;
            (Some(place), value.expect("read receiver"))
        } else {
            (None, self.eval(target, env)?)
        };
        // A witness and a derived call each carry their own field-selection
        // policy. Only ordinary member access can fall back to an extension.
        let slot = match selection {
            Some(MethodSite::Witness(key)) => return self.checked_method(value, key, method, site),
            Some(MethodSite::Derived(slot)) => *slot,
            _ => {
                if let Some(field) = self.visible_fields(&value).and_then(|fs| fs.get(method)) {
                    return Ok(field.clone());
                }
                if let (Some(place), Some(MethodSite::Mutator(slot))) = (place, selection) {
                    return Ok(Value::Mutator(Rc::new(BoundMutation {
                        witness_module: place
                            .steps
                            .iter()
                            .any(|step| matches!(step, Segment::Custom { .. }))
                            .then(|| self.path.clone()),
                        place,
                        function: self.extensions[*slot].clone(),
                        immediate,
                    })));
                }
                let Some(MethodSite::Extension(slot)) = selection else {
                    return Err(self
                        .error(site, "type", format!("missing field or method {method}"))
                        .into());
                };
                *slot
            }
        };
        Ok(Value::Method(Rc::new(BoundMethod {
            receiver: value,
            function: self.extensions[slot].clone(),
            plan: None,
        })))
    }
    pub(super) fn mutate_intrinsic(
        &mut self,
        op: crate::Intrinsic,
        args: &'a [Arg],
        env: &Env,
        site: Range,
    ) -> EvalResult<Value> {
        let ((_, target), args) = args.split_first().expect("checked storage receiver");
        let (place, _) = self.prepare(target, env, true)?;
        let args = args
            .iter()
            .map(|(_, expr)| self.eval(expr, env))
            .collect::<EvalResult<_>>()?;
        self.edit_place(&place, false, site, |ctx, slot| {
            crate::builtins::mutate(ctx, op, slot, args, site)
        })
    }

    pub(super) fn mutate_bound(
        &mut self,
        bound: &BoundMutation,
        args: Vec<Value>,
        site: Range,
    ) -> EvalResult<Value> {
        let Value::Fn(function) = &bound.function else {
            unreachable!("checked method")
        };
        let place = &bound.place;
        let Some(module) = &bound.witness_module else {
            let mut receiver = place.root.clone();
            if !place.steps.is_empty() {
                receiver.projection = Some(Rc::new(place.steps.clone()));
            }
            if matches!(
                receiver.projected(&receiver.cell.borrow()),
                Value::Uninitialized
            ) {
                return Err(self
                    .error(site, "key", "mutable receiver is no longer available")
                    .into());
            }
            return self.call_function(function, Some(receiver), args, site);
        };
        // A user-defined subscript supplies a value plus a setter. Materialize
        // that value once and write it back once, including on early return.
        let caller =
            (self.path != *module).then(|| std::mem::replace(&mut self.path, module.clone()));
        let result = self.edit_place(place, !bound.immediate, site, |ctx, slot| {
            let receiver = Binding::vacant(true);
            std::mem::swap(slot, &mut *receiver.cell.borrow_mut());
            let result = ctx.call_function(function, Some(receiver.clone()), args, site)?;
            *slot = receiver.cell.borrow().clone();
            Ok(result)
        });
        if let Some(path) = caller {
            self.path = path;
        }
        result
    }
}
