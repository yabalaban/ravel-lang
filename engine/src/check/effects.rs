//! Track callable identities through immutable bindings and higher-order calls.
//! A function parameter has a symbolic identity until its caller supplies it.
use super::*;

#[derive(Clone)]
pub(super) struct Invocation {
    callee: Option<Id>,
    arguments: Vec<Option<Id>>,
    path: String,
    span: Range,
}
#[derive(Default)]
pub(super) struct Effect {
    pub(super) capture: bool,
    impure: bool,
    writes: Set<Option<Id>>,
    calls: Vec<Invocation>,
    params: Vec<Option<Id>>,
    parameter: bool,
    member: Option<(Y, String)>,
    pub(super) search: bool,
}

type Actuals = Map<Id, Option<Id>>;
type Visited = Set<(Id, Actuals, Set<Id>, bool)>;

impl Cx<'_> {
    pub(super) fn effect(&mut self) -> Id {
        let i = self.effects.len();
        self.effects.push(Effect::default());
        i
    }
    pub(super) fn parameter_effect(&mut self, owner: Id, slot: usize) -> Id {
        let parameter = self.effect();
        self.effects[parameter].parameter = true;
        let params = &mut self.effects[owner].params;
        if params.len() <= slot {
            params.resize(slot + 1, None);
        }
        params[slot] = Some(parameter);
        parameter
    }
    pub(super) fn note_effect(&mut self, callee: Option<Id>) {
        if let Some(owner) = self.current {
            if callee.is_none() {
                self.effects[owner].impure = true;
            } else {
                self.call_effect(callee, vec![], [0, 0]);
            }
        }
    }
    pub(super) fn note_write(&mut self, binding_owner: Option<Id>) {
        if let Some(owner) = self.current {
            if binding_owner != Some(owner) {
                self.effects[owner].writes.insert(binding_owner);
            }
        }
    }

    pub(super) fn call_effect(
        &mut self,
        callee: Option<Id>,
        arguments: Vec<Option<Id>>,
        span: Range,
    ) {
        let call = Invocation {
            callee,
            arguments,
            path: self.path.clone(),
            span,
        };
        if let Some(owner) = self.current {
            self.effects[owner].calls.push(call);
        } else {
            self.entries.push(call);
        }
    }

    /// Check known callbacks even in functions that are never called. A formal
    /// callback parameter is resolved against its actual argument by visit_effect.
    pub(super) fn search_obligations(&mut self, callee: Option<Id>, args: &[Arg]) -> Result<()> {
        if !callee.is_some_and(|id| self.effects[id].search) {
            return Ok(());
        }
        for (_, e) in args.iter().skip(1) {
            let id = self.origin(e).ok_or_else(|| {
                self.error(
                    e.span,
                    "effect",
                    "cannot establish a read-only search callback",
                )
            })?;
            if !self.effects[id].parameter {
                self.callsafe.push((id, self.path.clone(), e.span));
            }
        }
        Ok(())
    }
    pub(super) fn bind_method_effect(
        &mut self,
        recv: &Expr,
        ty: &Y,
        method: &str,
        callee: Option<Id>,
        arity: usize,
        site: Range,
    ) -> Result<()> {
        let bound = self.effect();
        self.effects[bound].member = Some((ty.clone(), method.to_owned()));
        let mut actuals = vec![self.origin(recv)];
        for i in 0..arity {
            actuals.push(Some(self.parameter_effect(bound, i)));
        }
        let outer = self.current.replace(bound);
        if matches!(method, "push" | "add" | "pop_last") {
            // Capturing a place evaluates its indices now. Invoking the method
            // later writes to its root; the index expressions do not run again.
            let mut root = recv;
            while let E::Field(parent, _) | E::Index(parent, _, _) = &root.kind {
                root = parent;
            }
            let E::Name(name) = &root.kind else {
                return Err(self.error(
                    recv.span,
                    "type",
                    "mutating method requires a writable receiver",
                ));
            };
            let b = self
                .find(name)
                .ok_or_else(|| self.error(root.span, "type", format!("unknown binding {name}")))?;
            if !b.mutable {
                return Err(self.error(
                    root.span,
                    "type",
                    format!("cannot write through immutable binding {name}"),
                ));
            }
            self.note_write(b.owner);
            self.effects[bound].capture = true;
        }
        self.call_effect(callee, actuals, site);
        self.current = outer;
        self.origins.insert((self.path.clone(), site), bound);
        Ok(())
    }

    fn resolve_callable(&self, id: Option<Id>, env: &Actuals) -> Option<Id> {
        let id = id?;
        if self.effects[id].parameter {
            env.get(&id).copied().flatten()
        } else {
            Some(id)
        }
    }

    fn visit_effect(
        &self,
        call: &Invocation,
        env: &Actuals,
        fresh: &Set<Id>,
        readonly: bool,
        seen: &mut Visited,
    ) -> Result<()> {
        let Some(callee) = self.resolve_callable(call.callee, env) else {
            if readonly {
                return Err(self.p.error(
                    &call.path,
                    call.span,
                    "compile",
                    "effect",
                    "cannot prove that the callback is read-only",
                ));
            }
            return Ok(());
        };
        let effect = &self.effects[callee];
        let mut next_env = env.clone();
        for (i, param) in effect.params.iter().enumerate() {
            if let Some(param) = param {
                next_env.insert(
                    *param,
                    self.resolve_callable(call.arguments.get(i).copied().flatten(), env),
                );
            }
        }
        let mut next_fresh = fresh.clone();
        if readonly {
            next_fresh.insert(callee);
        }
        if !seen.insert((callee, next_env.clone(), next_fresh.clone(), readonly)) {
            return Ok(());
        }
        if readonly
            && effect.member.as_ref().is_some_and(|(ty, name)| {
                // A field shadows a same-named extension. A polymorphic receiver
                // can only select a field if records with that field can exist in
                // this closed project. Its callable effects are then unknown.
                match self.norm(ty) {
                    Y::Var(_) => self.record_fields.contains(name),
                    ty => self.fields(&ty).is_some_and(|fs| fs.contains_key(name)),
                }
            })
        {
            return Err(self.p.error(
                &call.path,
                call.span,
                "compile",
                "effect",
                "cannot prove read-only dispatch for a callable record field",
            ));
        }
        if readonly
            && (effect.impure
                || effect
                    .writes
                    .iter()
                    .any(|owner| !owner.is_some_and(|id| next_fresh.contains(&id))))
        {
            return Err(self.p.error(
                &call.path,
                call.span,
                "compile",
                "effect",
                "read-only computation may modify a captured binding or read a resource",
            ));
        }
        if effect.search {
            for slot in [1, 2] {
                let cb = Invocation {
                    callee: call.arguments.get(slot).copied().flatten(),
                    arguments: vec![],
                    path: call.path.clone(),
                    span: call.span,
                };
                self.visit_effect(&cb, env, &Set::new(), true, seen)?;
            }
        }
        for inner in &effect.calls {
            self.visit_effect(inner, &next_env, &next_fresh, readonly, seen)?;
        }
        Ok(())
    }
    pub(super) fn verify_effects(&self) -> Result<()> {
        let mut seen = Visited::new();
        for &(id, ref path, span) in &self.callsafe {
            let call = Invocation {
                callee: Some(id),
                arguments: vec![],
                path: path.clone(),
                span,
            };
            // Attribute a failed proof to the pattern/projection selecting it.
            self.visit_effect(&call, &Actuals::new(), &Set::new(), true, &mut seen)
                .map_err(|e| self.p.error(path, span, "compile", "effect", e.message))?;
        }
        for call in &self.entries {
            self.visit_effect(call, &Actuals::new(), &Set::new(), false, &mut seen)?;
        }
        Ok(())
    }
}
