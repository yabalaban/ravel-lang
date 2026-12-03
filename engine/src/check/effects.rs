//! Track callable identities through immutable bindings and higher-order calls.
//! A function parameter has a symbolic identity until its caller supplies it.
use super::*;
use std::{cell::RefCell, rc::Rc};

/// A function type carries its callback requirements even when its concrete
/// callee is hidden in storage. Unifying two value flows joins their contracts.
#[derive(Clone, Debug, Default)]
pub(super) struct CallbackContract(Rc<RefCell<ContractNode>>);
#[derive(Debug, Default)]
struct ContractNode {
    parent: Option<CallbackContract>,
    slots: Set<usize>,
}
impl PartialEq for CallbackContract {
    // Structural type equality ignores effect inference metadata.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for CallbackContract {}
impl CallbackContract {
    fn root(&self) -> Self {
        let mut node = self.clone();
        loop {
            let next = node.0.borrow().parent.clone();
            let Some(parent) = next else { break };
            node = parent;
        }
        if !Rc::ptr_eq(&node.0, &self.0) {
            self.0.borrow_mut().parent = Some(node.clone());
        }
        node
    }
    fn slots(&self) -> Set<usize> {
        self.root().0.borrow().slots.clone()
    }
    pub(super) fn add(&self, slots: &Set<usize>) {
        self.root().0.borrow_mut().slots.extend(slots);
    }
    pub(super) fn merge(&self, other: &Self) {
        let left = self.root();
        let right = other.root();
        if !Rc::ptr_eq(&left.0, &right.0) {
            let mut right = right.0.borrow_mut();
            left.0.borrow_mut().slots.append(&mut right.slots);
            right.parent = Some(left);
        }
    }
    pub(super) fn bound(&self) -> Self {
        let bound = Self::default();
        bound.add(
            &self
                .slots()
                .into_iter()
                .filter_map(|i| i.checked_sub(1))
                .collect(),
        );
        bound
    }
}

#[derive(Clone)]
pub(super) struct Invocation {
    callee: Option<Id>,
    arguments: Vec<Option<Id>>,
    signature: Option<Y>,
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
    fields: Map<String, Id>,
    field_of: Option<(Id, String)>,
    returned_fields: Map<String, FieldSource>,
    pub(super) readonly_params: Set<usize>,
}

enum FieldSource {
    Argument(usize),
    Function(Id),
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Actual {
    Function(Id),
    Record(Map<String, Id>),
}
type Actuals = Map<Id, Option<Actual>>;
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
        self.typed_call_effect(callee, arguments, span, None)
    }
    pub(super) fn typed_call_effect(
        &mut self,
        callee: Option<Id>,
        arguments: Vec<Option<Id>>,
        span: Range,
        signature: Option<Y>,
    ) {
        let call = Invocation {
            callee,
            arguments,
            signature,
            path: self.path.clone(),
            span,
        };
        if let Some(owner) = self.current {
            self.effects[owner].calls.push(call);
        } else {
            self.entries.push(call);
        }
    }

    pub(super) fn readonly_driver(&mut self, driver: &Expr) -> Result<()> {
        let id = self.origin(driver).ok_or_else(|| {
            self.error(
                driver.span,
                "effect",
                "cannot establish a read-only pattern driver",
            )
        })?;
        if self.effects[id].parameter {
            if !self.effects.iter().any(|owner| {
                owner
                    .readonly_params
                    .iter()
                    .any(|i| owner.params.get(*i) == Some(&Some(id)))
            }) {
                return Err(self.error(
                    driver.span,
                    "effect",
                    "a pattern driver parameter requires a readonly contract",
                ));
            }
        } else {
            self.callsafe.push((id, self.path.clone(), driver.span));
        }
        Ok(())
    }

    /// Check known callbacks even in functions that are never called. A formal
    /// callback parameter is resolved against its actual argument by visit_effect.
    pub(super) fn callback_obligations(
        &mut self,
        callee: Option<Id>,
        args: &[(Range, Option<Id>)],
    ) -> Result<()> {
        let Some(callee) = callee else { return Ok(()) };
        for &slot in &self.effects[callee].readonly_params {
            let Some(&(span, origin)) = args.get(slot) else {
                continue;
            };
            let id = origin.ok_or_else(|| {
                self.error(span, "effect", "cannot establish a read-only callback")
            })?;
            if !self.effects[id].parameter {
                self.callsafe.push((id, self.path.clone(), span));
            }
        }
        Ok(())
    }
    pub(super) fn mark_cursor_effect(&mut self, effect: Id) {
        self.effects[effect].impure = true;
    }

    pub(super) fn witness_effect(&mut self, key: &str) -> Id {
        if let Some(id) = self.witness_effects.get(key) {
            return *id;
        }
        let id = self.effect();
        self.witness_effects.insert(key.into(), id);
        id
    }

    pub(super) fn link_witness_effect(
        &mut self,
        id: Id,
        callee: Option<Id>,
        arity: usize,
        site: Range,
    ) {
        if self.effects[id]
            .calls
            .iter()
            .any(|call| call.callee == callee)
        {
            return;
        }
        while self.effects[id].params.len() < arity {
            let slot = self.effects[id].params.len();
            self.parameter_effect(id, slot);
        }
        let arguments = self.effects[id].params.clone();
        let outer = self.current.replace(id);
        self.call_effect(callee, arguments, site);
        self.current = outer;
    }

    pub(super) fn link_method_witness_effect(
        &mut self,
        id: Id,
        binding: &Binding,
        arity: usize,
        plan: Option<&[crate::ArgumentSource]>,
        site: Range,
    ) {
        let Some(plan) = plan else {
            self.link_witness_effect(id, binding.effect, arity, site);
            return;
        };
        while self.effects[id].params.len() < arity {
            let slot = self.effects[id].params.len();
            self.parameter_effect(id, slot);
        }
        let params = &self.effects[id].params;
        let mut arguments = vec![params[0]];
        arguments.extend(plan.iter().map(|source| match source {
            crate::ArgumentSource::Direct(index) => params[index + 1],
            crate::ArgumentSource::Default(slot) => {
                binding.defaults[*slot].and_then(|(_, origin)| origin)
            }
            _ => unreachable!("structural calls have no unpacked slots"),
        }));
        let outer = self.current.replace(id);
        self.call_effect(binding.effect, arguments, site);
        self.current = outer;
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
        if crate::builtins::writable_method(method) {
            // Capturing a place evaluates its indices now. Invoking the method
            // later writes to its root; the index expressions do not run again.
            self.write_target(recv)?;
            self.effects[bound].capture = true;
        }
        self.call_effect(callee, actuals, site);
        self.current = outer;
        self.origins.insert((self.path.clone(), site), bound);
        Ok(())
    }

    pub(super) fn record_origin(&mut self, site: Range, fields: Map<String, Id>) {
        if !fields.is_empty() {
            let id = self.effect();
            self.effects[id].fields = fields;
            self.origins.insert((self.path.clone(), site), id);
        }
    }

    pub(super) fn known_field_origin(&self, receiver: &Expr, name: &str) -> Option<Id> {
        let receiver = self.origin(receiver)?;
        self.effects[receiver].fields.get(name).copied()
    }

    pub(super) fn field_origin(&mut self, receiver: &Expr, name: &str, site: Range) {
        if let Some(owner) = self.origin(receiver) {
            let id = self.effect();
            self.effects[id].field_of = Some((owner, name.to_owned()));
            self.origins.insert((self.path.clone(), site), id);
        }
    }

    // A single record literal has exactly one return path. Track direct
    // parameters and module functions without guessing what an opaque factory returns.
    pub(super) fn record_factory(&mut self, id: Id, body: &Block) {
        let [statement] = body.as_slice() else { return };
        let S::Expr(expr) = &statement.kind else {
            return;
        };
        let E::Record(_, fields) = &expr.kind else {
            return;
        };
        // A computed sibling could return early from the enclosing function.
        if !fields
            .iter()
            .all(|(_, v)| matches!(v.kind, E::Name(_) | E::Lit(_)))
        {
            return;
        }
        for (field, value) in fields {
            let E::Name(name) = &value.kind else { continue };
            let Some(origin) = self.origin(value) else {
                continue;
            };
            let source = if let Some(slot) = self.effects[id]
                .params
                .iter()
                .position(|p| *p == Some(origin))
            {
                FieldSource::Argument(slot)
            } else if self
                .scopes
                .iter()
                .take(2)
                .rev()
                .find_map(|s| s.values.get(name))
                .is_some_and(|b| b.effect == Some(origin) && !b.mutable)
                && !self.effects[origin].parameter
                && self.effects[origin].fields.is_empty()
                && self.effects[origin].field_of.is_none()
            {
                FieldSource::Function(origin)
            } else {
                continue;
            };
            self.effects[id]
                .returned_fields
                .insert(field.clone(), source);
        }
    }

    pub(super) fn factory_result(&mut self, site: Range, callee: Option<Id>, args: &[Option<Id>]) {
        let Some(callee) = callee else { return };
        let fields = self.effects[callee]
            .returned_fields
            .iter()
            .filter_map(|(name, source)| {
                let id = match source {
                    FieldSource::Argument(slot) => args.get(*slot).copied().flatten()?,
                    FieldSource::Function(id) => *id,
                };
                Some((name.clone(), id))
            })
            .collect();
        self.record_origin(site, fields);
    }

    fn resolve_actual(&self, id: Option<Id>, env: &Actuals) -> Option<Actual> {
        let id = id?;
        let effect = &self.effects[id];
        if effect.parameter {
            return env.get(&id).cloned().flatten();
        }
        if let Some((owner, field)) = &effect.field_of {
            let Actual::Record(fields) = self.resolve_actual(Some(*owner), env)? else {
                return None;
            };
            return fields.get(field).copied().map(Actual::Function);
        }
        if effect.fields.is_empty() {
            return Some(Actual::Function(id));
        }
        let fields = effect
            .fields
            .iter()
            .filter_map(|(name, origin)| {
                Some((name.clone(), self.resolve_callable(Some(*origin), env)?))
            })
            .collect();
        Some(Actual::Record(fields))
    }

    fn resolve_callable(&self, id: Option<Id>, env: &Actuals) -> Option<Id> {
        if !self.effects[id?].fields.is_empty() {
            return None;
        }
        match self.resolve_actual(id, env)? {
            Actual::Function(id) => Some(id),
            Actual::Record(_) => None,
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
        let callee = self.resolve_callable(call.callee, env);
        // Field dispatch and dynamically selected functions can lose the
        // callable identity while retaining the checked signature.
        if callee.is_none_or(|id| self.effects[id].member.is_some()) {
            if let Some(Y::Fn(_, _, contract)) = call.signature.as_ref().map(|ty| self.norm(ty)) {
                self.check_callback_slots(call, env, seen, &contract.slots())?;
            }
        }
        let Some(callee) = callee else {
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
                    self.resolve_actual(call.arguments.get(i).copied().flatten(), env),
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
        self.check_callback_slots(call, env, seen, &effect.readonly_params)?;
        for inner in &effect.calls {
            self.visit_effect(inner, &next_env, &next_fresh, readonly, seen)?;
        }
        Ok(())
    }
    fn check_callback_slots(
        &self,
        call: &Invocation,
        env: &Actuals,
        seen: &mut Visited,
        slots: &Set<usize>,
    ) -> Result<()> {
        for &slot in slots {
            let cb = Invocation {
                callee: call.arguments.get(slot).copied().flatten(),
                arguments: vec![],
                signature: None,
                path: call.path.clone(),
                span: call.span,
            };
            self.visit_effect(&cb, env, &Set::new(), true, seen)?;
        }
        Ok(())
    }
    pub(super) fn verify_effects(&self) -> Result<()> {
        let mut seen = Visited::new();
        for &(id, ref path, span) in &self.callsafe {
            let call = Invocation {
                callee: Some(id),
                arguments: vec![],
                signature: None,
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
