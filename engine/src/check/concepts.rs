//! Structural parameter annotations. A generic body sees the promised method
//! signatures. Instantiating its type checks concrete implementations.
use super::*;

#[derive(Clone, Debug)]
pub(super) struct Operation {
    pub name: String,
    pub labels: Vec<Option<String>>,
    fallback: Option<(String, String)>,
    operator: bool,
}

impl Operation {
    fn params(&self) -> Parameters {
        self.labels
            .iter()
            .map(|label| Parameter {
                label: label.clone(),
                ..Parameter::default()
            })
            .collect()
    }

    fn key(&self) -> String {
        let base = match &self.fallback {
            Some((path, method)) => format!("@require/{}/{path}/{method}", path.len()),
            None => format!("@require/{}", self.name),
        };
        if self.operator {
            base
        } else {
            let labels = self
                .labels
                .iter()
                .map(|label| label.as_deref().unwrap_or("_"))
                .collect::<Vec<_>>();
            format!("{base}/({})", labels.join(","))
        }
    }
}

#[derive(Clone)]
pub(super) struct Concept {
    receiver: Id,
    requirements: Vec<Req>,
    locals: Vec<Id>,
    parameters: Vec<Id>,
}

impl Cx<'_> {
    fn concept(&self, name: &str) -> Option<Concept> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.concepts.get(name))
            .cloned()
    }

    fn obligation(&self, kind: Check, args: Vec<Y>, span: Range) -> Req {
        Req {
            access: self.path.clone(),
            kind,
            args,
            span,
            path: self.path.clone(),
            evidence: vec![],
        }
    }

    pub(super) fn define_concept(
        &mut self,
        name: &str,
        params: &[String],
        members: &[Node<Requirement>],
        span: Range,
    ) -> Result<()> {
        if self.typename(name).is_some()
            || self.concept(name).is_some()
            || matches!(
                name,
                "Int" | "Char" | "Unit" | "Bool" | "Array" | "OrderedMap"
            )
        {
            return Err(self.error(span, "type", format!("duplicate type or concept {name}")));
        }
        let Y::Var(receiver) = self.fresh() else {
            unreachable!()
        };
        let mut types = Map::from([("Self".to_owned(), Y::Var(receiver))]);
        let mut requirements = Vec::new();
        let mut parameters = Vec::new();
        for param in params {
            let Y::Var(id) = self.fresh() else {
                unreachable!()
            };
            if types.insert(param.clone(), Y::Var(id)).is_some() {
                return Err(self.error(
                    span,
                    "type",
                    format!("duplicate concept parameter {param}"),
                ));
            }
            parameters.push(id);
        }
        let mut operations = Map::new();
        for member in members {
            let added = match &member.kind {
                Requirement::Compare(op) => {
                    let kind = if op == "<" {
                        Check::Ord(None)
                    } else {
                        Check::Eq
                    };
                    vec![self.obligation(kind, vec![Y::Var(receiver)], member.span)]
                }
                Requirement::Storage(t) => {
                    let ty = self.translate(t, Some(&types))?;
                    let before = self.pending.len();
                    self.storage_bounds(&ty, t.span);
                    self.pending.split_off(before)
                }
                Requirement::Method(method, args, result) => {
                    let mut labels = Set::new();
                    for label in args.iter().filter_map(|(label, _)| label.as_ref()) {
                        if !labels.insert(label) {
                            return Err(self.error(
                                member.span,
                                "type",
                                format!("duplicate argument label {label}"),
                            ));
                        }
                    }
                    let inputs = args
                        .iter()
                        .map(|(_, t)| self.translate(t, Some(&types)))
                        .collect::<Result<_>>()?;
                    // An omitted concrete result is an associated type inferred per witness.
                    let result = if matches!(&result.kind, T::Named(n, a) if n == "_" && a.is_empty())
                    {
                        self.fresh()
                    } else {
                        self.translate(result, Some(&types))?
                    };
                    let local = self.p.modules[&self.path].body.iter().any(|stmt| {
                        let kind = &stmt.unexported().kind;
                        matches!(kind, S::Fn { name, extension: true, .. } if name == method)
                    });
                    let fallback = if local {
                        Some((self.path.clone(), method.clone()))
                    } else {
                        self.method(method).and_then(|b| b.method_target)
                    };
                    let op = Operation {
                        name: method.clone(),
                        labels: args.iter().map(|(l, _)| l.clone()).collect(),
                        fallback,
                        operator: false,
                    };
                    let signature = fun(inputs, result);
                    let before = self.pending.len();
                    self.storage_bounds(&signature, member.span);
                    let mut required = self.pending.split_off(before);
                    // A zero-argument output requirement promises the complete
                    // capability, including the results of nested projections.
                    if op.labels.is_empty() {
                        if let Some(mode) = Output::for_method(&op.name) {
                            required.push(self.obligation(
                                Check::Output(mode),
                                vec![Y::Var(receiver)],
                                member.span,
                            ));
                        }
                    }
                    required.push(self.obligation(
                        Check::Required(op),
                        vec![Y::Var(receiver), signature],
                        member.span,
                    ));
                    required
                }
                Requirement::Include(t) => {
                    let mut included = Vec::new();
                    self.apply_concept(t, Some(&types), Y::Var(receiver), &mut included)?;
                    included
                }
            };
            for req in added {
                if let Check::Required(op) = &req.kind {
                    let Y::Var(owner) = req.args[0] else {
                        unreachable!()
                    };
                    let key = (owner, op.name.clone(), op.labels.clone());
                    let implementation = (op.key(), op.labels.clone(), req.args[1].clone());
                    if let Some(previous) = operations.insert(key, implementation.clone()) {
                        if previous != implementation {
                            return Err(self.error(
                                member.span,
                                "type",
                                format!("conflicting requirement {}", op.name),
                            ));
                        }
                        continue;
                    }
                }
                requirements.push(req);
            }
        }
        let mut locals: Set<_> = requirements
            .iter()
            .flat_map(|r| &r.args)
            .flat_map(|t| self.free(t))
            .collect();
        locals.remove(&receiver);
        for id in &parameters {
            locals.remove(id);
        }
        self.scope().concepts.insert(
            name.into(),
            Concept {
                receiver,
                requirements,
                locals: locals.into_iter().collect(),
                parameters,
            },
        );
        Ok(())
    }

    fn apply_concept(
        &mut self,
        t: &Ty,
        params: Option<&Map<String, Y>>,
        receiver: Y,
        obligations: &mut Vec<Req>,
    ) -> Result<()> {
        let T::Named(name, args) = &t.kind else {
            return Err(self.error(t.span, "type", "expected a concept name"));
        };
        let def = self.concept(name).ok_or_else(|| {
            self.error(
                t.span,
                "type",
                format!("expected an earlier concept {name}"),
            )
        })?;
        if def.parameters.len() != args.len() {
            return Err(self.error(
                t.span,
                "type",
                format!("concept expects {} type arguments", def.parameters.len()),
            ));
        }
        let mut sub = Map::from([(def.receiver, receiver.clone())]);
        for (id, arg) in def.parameters.into_iter().zip(args) {
            let ty = self.concept_argument(arg, params, obligations)?;
            sub.insert(id, ty);
        }
        for local in def.locals {
            sub.insert(local, self.fresh());
        }
        obligations.push(self.obligation(Check::Bound, vec![receiver], t.span));
        for mut req in def.requirements {
            // A concept describes a signature. The function using it gets
            // its own module's access to the receiver's representation.
            req.access = self.path.clone();
            req.path = self.path.clone();
            req.span = t.span;
            req.args = req.args.iter().map(|a| a.replace(&sub)).collect();
            obligations.push(req);
        }
        Ok(())
    }

    fn concept_argument(
        &mut self,
        t: &Ty,
        params: Option<&Map<String, Y>>,
        obligations: &mut Vec<Req>,
    ) -> Result<Y> {
        if let T::Named(name, _) = &t.kind {
            if !params.is_some_and(|p| p.contains_key(name)) && self.concept(name).is_some() {
                let receiver = self.fresh();
                self.apply_concept(t, params, receiver.clone(), obligations)?;
                return Ok(receiver);
            }
        }
        let ty = self.translate(t, params)?;
        self.storage_bounds(&ty, t.span);
        Ok(ty)
    }

    pub(super) fn parameter_type(&mut self, t: &Ty, obligations: &mut Vec<Req>) -> Result<Y> {
        self.concept_argument(t, None, obligations)
    }

    pub(super) fn inferred_method_call(
        &mut self,
        receiver: &Expr,
        ty: Y,
        name: &str,
        args: &[Arg],
        fallback: Option<&Binding>,
        span: Range,
    ) -> Result<(Y, Option<Parameters>)> {
        let labels = args
            .iter()
            .map(|(kind, _)| kind.label().map(str::to_owned))
            .collect::<Vec<_>>();
        let signature = fun(
            (0..args.len()).map(|_| self.fresh()).collect(),
            self.fresh(),
        );
        let op = Operation {
            name: name.into(),
            labels,
            fallback: fallback.and_then(|b| b.method_target.clone()),
            operator: false,
        };
        let bound = self.operation_site(receiver, &ty, &op, span)?;
        self.require(span, Check::Required(op), vec![ty, signature.clone()]);
        Ok((signature, Some(bound)))
    }

    fn operation_site(
        &mut self,
        receiver: &Expr,
        ty: &Y,
        op: &Operation,
        span: Range,
    ) -> Result<Parameters> {
        let key = op.key();
        let effect = self.witness_effect(&key);
        self.bind_method_effect(
            receiver,
            ty,
            &key,
            MethodSite::Witness(key.clone()),
            Some(effect),
            op.labels.len(),
            span,
        )?;
        Ok(op.params())
    }

    pub(super) fn required_member(
        &mut self,
        receiver: &Expr,
        id: Id,
        name: &str,
        args: Option<&[Arg]>,
        expanded_types: Option<&[Y]>,
        span: Range,
    ) -> Result<(Y, Option<Parameters>)> {
        let candidates = self.rigid[&id]
            .iter()
            .filter(|r| matches!(&r.kind, Check::Required(op) if op.name == name))
            .cloned()
            .collect::<Vec<_>>();
        let mut selected = &candidates[0];
        if candidates.len() > 1 {
            let args = args.ok_or_else(|| {
                self.error(span, "type", format!("ambiguous requirement for {name}"))
            })?;
            let supplied = args.iter().map(|(kind, expr)| (kind, expr.span));
            let placeholders;
            let actual = match expanded_types {
                Some(types) => types,
                None => {
                    placeholders = vec![Y::Never; supplied.len()];
                    &placeholders
                }
            };
            let mut matching = None;
            for req in &candidates {
                let Check::Required(op) = &req.kind else {
                    unreachable!()
                };
                match self.bind_arguments(Some(&op.params()), supplied.clone(), actual, span) {
                    Ok(Some(_)) => {}
                    Ok(None) if op.labels.len() == supplied.len() => {}
                    _ => continue,
                }
                if matching.replace(req).is_some() {
                    return Err(self.error(
                        span,
                        "type",
                        format!("ambiguous requirement for {name}"),
                    ));
                }
            }
            selected = matching.ok_or_else(|| {
                self.error(span, "type", format!("no matching requirement for {name}"))
            })?;
        }
        let Check::Required(op) = &selected.kind else {
            unreachable!()
        };
        let ty = selected.args[1].clone();
        let bound = self.operation_site(receiver, &Y::Var(id), op, span)?;
        Ok((ty, Some(bound)))
    }

    pub(super) fn iteration(&mut self, span: Range, domain: Y, element: Y) {
        let effect = self.effect();
        self.call_effect(Some(effect), vec![], span);
        self.require(span, Check::Iter(effect), vec![domain, element]);
    }

    fn cursor_signature(&self, req: &Req, declared: Option<&Y>) -> Result<Y> {
        let declared_option = declared.and_then(|signature| {
            let Y::Fn(_, cursor, _) = signature else {
                return None;
            };
            let Y::Fn(_, next, _) = cursor.as_ref() else {
                return None;
            };
            let Y::Named(name, _) = next.as_ref() else {
                return None;
            };
            Some(name.clone())
        });
        let option = self.option_type(req.span, declared_option, "iteration")?;
        Ok(fun(
            vec![],
            fun(vec![], app(&option, vec![req.args[1].clone()])),
        ))
    }

    pub(super) fn option_type(
        &self,
        span: Range,
        declared_option: Option<String>,
        operation: &str,
    ) -> Result<String> {
        let option = self
            .exports
            .get(crate::PRELUDE_PATH)
            .and_then(|s| s.types.get("Option").cloned())
            .or(declared_option)
            .or_else(|| self.typename("Option"))
            .ok_or_else(|| self.error(span, "type", format!("{operation} requires Option")))?;
        let decl = self
            .decls
            .get(&option)
            .ok_or_else(|| self.error(span, "type", format!("{operation} requires Option")))?;
        if decl.vars.len() != 1
            || decl.variants.get("None").is_none_or(|v| !v.is_empty())
            || decl.variants.get("Some") != Some(&vec![Y::Var(decl.vars[0])])
            || decl.variants.len() != 2
        {
            return Err(self.error(
                span,
                "type",
                format!("{operation} requires Option<T> = None | Some(T)"),
            ));
        }
        Ok(option)
    }

    pub(super) fn check_ordering(&mut self, req: &Req, site_effect: Option<Id>) -> Result<bool> {
        let receiver = &req.args[0];
        if let Y::Var(id) = receiver {
            if self.rigid[id]
                .iter()
                .any(|r| matches!(r.kind, Check::Ord(_)))
            {
                // A comparison in the body needs its concrete witness effects at instantiation.
                return Ok(site_effect.is_none());
            }
            if let Some(signature) = self.rigid[id].iter().find_map(|r| {
                matches!(&r.kind, Check::Required(op) if op.name == "before" && op.labels.as_slice() == [None])
                    .then(|| r.args[1].clone())
            }) {
                self.unify(req.span, &signature, &fun(vec![receiver.clone()], atom("Bool")))?;
                return Ok(site_effect.is_none());
            }
            return Err(self.error(req.span, "type", "the concept does not promise ordering"));
        }
        let op = Operation {
            name: "before".into(),
            labels: vec![None],
            fallback: None,
            operator: true,
        };
        let effect = site_effect.unwrap_or_else(|| self.witness_effect(&op.key()));
        let mut method = req.clone();
        method.args.push(fun(vec![receiver.clone()], atom("Bool")));
        self.resolve_at_effect(&method, &op, effect)
    }

    pub(super) fn check_collection_operation(&mut self, req: &Req) -> Result<bool> {
        let (name, effect, signature) = match req.kind {
            Check::Fallback(effect) => ("len", effect, fun(vec![], atom("Int"))),
            Check::Contains(effect) => (
                "contains",
                effect,
                fun(vec![req.args[1].clone()], atom("Bool")),
            ),
            Check::Index(false, effect, _) => (
                "at",
                effect,
                fun(vec![req.args[1].clone()], req.args[2].clone()),
            ),
            Check::Index(true, effect, _) => {
                let option = self.option_type(req.span, None, "defaulted lookup")?;
                (
                    "lookup",
                    effect,
                    fun(
                        vec![req.args[1].clone()],
                        app(&option, vec![req.args[2].clone()]),
                    ),
                )
            }
            Check::WritableIndex(effect) => (
                "updated",
                effect,
                fun(
                    vec![req.args[1].clone(), req.args[2].clone()],
                    req.args[0].clone(),
                ),
            ),
            _ => unreachable!(),
        };
        let Y::Fn(args, _, _) = &signature else {
            unreachable!()
        };
        let arity = args.len();
        if let Y::Var(id) = &req.args[0] {
            let declared = self.rigid[id].iter().find(|r| matches!(&r.kind, Check::Required(op) if op.name == name && op.labels == vec![None; arity]))
                .ok_or_else(|| self.error(req.span, "type", format!("the concept does not promise {name}")))?;
            self.unify(req.span, &declared.args[1].clone(), &signature)?;
            return Ok(false);
        }
        let op = Operation {
            name: name.into(),
            labels: vec![None; arity],
            fallback: None,
            operator: true,
        };
        let mut method = req.clone();
        method.args = vec![req.args[0].clone(), signature];
        self.resolve_at_effect(&method, &op, effect)
    }

    pub(super) fn operation_effect(&mut self, arguments: Vec<Option<Id>>, span: Range) -> Id {
        let id = self.effect();
        self.call_effect(Some(id), arguments, span);
        id
    }

    pub(super) fn check_user_iteration(&mut self, req: &Req, effect: Id) -> Result<bool> {
        if let Y::Var(id) = &req.args[0] {
            let declared = self.rigid[id].iter().find(|r| matches!(&r.kind, Check::Required(op) if op.name == "iter" && op.labels.is_empty()))
                .ok_or_else(|| self.error(req.span, "type", "iteration requires an iter() operation"))?;
            let signature = self.cursor_signature(req, Some(&declared.args[1]))?;
            self.unify(req.span, &declared.args[1].clone(), &signature)?;
            // Keep the loop obligation until instantiation records its witness.
            return Ok(false);
        }
        let op = Operation {
            name: "iter".into(),
            labels: vec![],
            fallback: None,
            operator: true,
        };
        let mut method = req.clone();
        method.args[1] = self.cursor_signature(req, None)?;
        let checked = self.resolve_requirement(&method, &op)?;
        // A user cursor is a closure with potentially captured mutable state.
        self.mark_cursor_effect(effect);
        Ok(checked)
    }

    pub(super) fn resolve_requirement(&mut self, req: &Req, op: &Operation) -> Result<bool> {
        let effect = self.witness_effect(&op.key());
        self.resolve_at_effect(req, op, effect)
    }

    fn resolve_at_effect(&mut self, req: &Req, op: &Operation, effect: Id) -> Result<bool> {
        let receiver = &req.args[0];
        let required = &req.args[1];
        let key = op.key();
        if let Y::Var(id) = receiver {
            let Some(bounds) = self.rigid.get(id) else {
                return Ok(false);
            };
            let witness = bounds.iter().find(|r| matches!(&r.kind, Check::Required(known) if known.key() == key && known.labels == op.labels))
                .ok_or_else(|| self.error(req.span, "type", format!("the concept does not promise {}", op.name)))?;
            let same_access = witness.access == req.access;
            self.unify(req.span, &witness.args[1].clone(), required)?;
            // The signature is promised here, but the original use may see
            // a different representation. Keep that use until we know the
            // concrete receiver and can check it with its own visibility.
            return Ok(same_access);
        }
        if receiver == &Y::Never {
            return Ok(true);
        }
        let owner = match receiver {
            Y::Named(n, _) if self.decls.contains_key(n) => n.as_str(),
            _ => "",
        };
        if let Some(field) = self
            .fields_from(receiver, &req.access)
            .and_then(|fs| fs.get(&op.name).cloned())
        {
            if op.labels.iter().any(Option::is_some) {
                return Err(self.error(
                    req.span,
                    "type",
                    "callable fields take positional arguments",
                ));
            }
            self.link_witness_effect(effect, None, op.labels.len() + 1, None, req.span);
            self.unify(req.span, &field, required)?;
            let owner = if matches!(receiver, Y::Record(_)) { crate::ANONYMOUS_FIELD_WITNESS } else { owner };
            self.witnesses.entry(key).or_default().entry(req.access.clone()).or_default()
                .insert(owner.into(), crate::MethodWitness::Field);
            return Ok(true);
        }
        let owned = owner.rsplit_once("::").and_then(|(path, _)| {
            let qualified = (path.to_owned(), crate::overloads::owned_name(&op.name, owner));
            self.implementations.contains_key(&qualified).then_some(qualified)
        });
        if let Some((path, name)) = &owned {
            if *path != self.path
                && !self
                    .exports
                    .get(path)
                    .is_some_and(|s| s.methods.contains_key(name))
            {
                return Err(self.error(
                    req.span,
                    "type",
                    format!("{} is private on {receiver}", op.name),
                ));
            }
        }
        let mut target = owned.or_else(|| op.fallback.clone()).ok_or_else(|| {
            self.error(
                req.span,
                "type",
                format!("{receiver} does not supply {}()", op.name),
            )
        })?;
        if let Some(parameters) = self
            .implementations
            .get(&target)
            .and_then(|b| b.params.as_deref())
        {
            if let Some(name) = crate::overloads::reduced_selector(
                &target.1,
                parameters.iter().map(|p| p.label.as_deref()),
                op.labels.iter().map(Option::as_deref),
            ) {
                let reduced = (target.0.clone(), name);
                if self.implementations.contains_key(&reduced) {
                    target = reduced;
                }
            }
        }
        let b = self.implementations.get(&target).cloned().ok_or_else(|| {
            self.error(
                req.span,
                "type",
                format!("missing implementation of {}", op.name),
            )
        })?;
        if b.mutator {
            return Err(self.error(
                req.span,
                "type",
                "a writable method cannot satisfy a value-receiver requirement",
            ));
        }
        self.ready(b.effect)?;
        let b = self.implementations[&target].clone();
        let Y::Fn(source, out, required_contract) = required else {
            unreachable!()
        };
        let supplied = op
            .labels
            .iter()
            .cloned()
            .map(|label| label.map_or(ArgumentKind::Positional, ArgumentKind::Named))
            .collect::<Vec<_>>();
        let (arguments, inputs_in_declaration_order) = self
            .bind_arguments(
                b.params.as_deref(),
                supplied.iter().map(|kind| (kind, req.span)),
                source,
                req.span,
            )?
            .map_or_else(
                || (None, source.clone()),
                |(plan, inputs)| (Some(plan), inputs),
            );
        if req
            .evidence
            .iter()
            .rev()
            .find(|(previous, _)| previous == &target)
            .is_some_and(|(_, outer)| !self.norm(outer).contains_type_argument(receiver))
        {
            return Err(self.error(
                req.span,
                "type",
                format!("circular evidence for {}", op.name),
            ));
        }
        let before = self.pending.len();
        let Y::Fn(mut inputs, result, contract) = self.instance(&b, req.span) else {
            unreachable!()
        };
        for child in &mut self.pending[before..] {
            child.evidence = req.evidence.clone();
            child.evidence.push((target.clone(), receiver.clone()));
        }
        self.unify(req.span, receiver, &inputs.remove(0))?;
        self.unify(
            req.span,
            &Y::Fn(
                inputs_in_declaration_order,
                out.clone(),
                required_contract.clone(),
            ),
            &Y::Fn(inputs, result, contract.bound()),
        )?;
        self.link_witness_effect(
            effect,
            Some(&b),
            op.labels.len() + 1,
            arguments.as_deref(),
            req.span,
        );
        let slot = self.extension(&target);
        self.witnesses
            .entry(key)
            .or_default()
            .entry(req.access.clone())
            .or_default()
            .insert(
                owner.into(),
                crate::MethodWitness::Extension {
                    slot,
                    arguments: arguments.map(Into::into),
                },
            );
        Ok(true)
    }
}
