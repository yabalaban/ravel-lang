//! Output derives over visible data. Only the nominal owner can replace the
//! representation. A projection's result must itself satisfy the contract.
use super::*;

impl Cx<'_> {
    pub(super) fn register_output(&mut self, name: &str, span: Range) -> Result<()> {
        let Some((method, owner)) = name.split_once('#') else {
            return Ok(());
        };
        let Some(mode) = Output::for_method(method) else {
            return Ok(());
        };
        let binding = self.method(name).unwrap();
        if binding.mutator || binding.params.as_ref().is_none_or(|p| !p.is_empty()) {
            return Err(self.error(span, "type", "output methods require only a value receiver"));
        }
        self.callsafe
            .push((binding.effect.unwrap(), self.path.clone(), span));
        if mode != Output::Encode {
            let Y::Fn(_, result, _) = &binding.ty else {
                unreachable!()
            };
            self.unify(span, result, &self.text_type(span)?)?;
        }
        let slot = self.layouts[&self.path].extensions[name];
        self.output
            .entry(mode)
            .or_default()
            .insert(owner.into(), slot);
        Ok(())
    }

    pub(super) fn check_output(
        &mut self,
        ty: &Y,
        mode: Output,
        span: Range,
        stack: &mut Vec<(Y, bool)>,
    ) -> Result<()> {
        let Y::Named(id, args) = ty else {
            match ty {
                Y::Var(_) => self.require(span, Check::Output(mode), vec![ty.clone()]),
                Y::Fn(..) if mode != Output::Debug => {
                    return Err(self.error(
                        span,
                        "type",
                        format!("functions do not support {mode:?}"),
                    ));
                }
                Y::Record(_) | Y::Tuple(_) => {
                    for t in ty.children() {
                        self.check_output(t, mode, span, stack)?;
                    }
                }
                _ => {}
            }
            return Ok(());
        };
        if id == TEXT_TYPE {
            return Ok(());
        }
        let Some(decl) = self.decls.get(id) else {
            for t in args {
                self.check_output(t, mode, span, stack)?;
            }
            return Ok(());
        };
        if !decl.host_visible && mode == Output::Encode {
            return Err(self.error(span, "type", format!("cannot encode private type {ty}")));
        }
        let (path, _) = id.rsplit_once("::").unwrap();
        let target = (
            path.to_owned(),
            crate::overloads::owned_name(mode.method(), id),
        );
        let hook = self
            .output
            .get(&mode)
            .and_then(|owners| owners.get(id))
            .map(|_| self.implementations[&target].clone());
        // Recursive data can be derived coinductively. Re-entering an encoder
        // through its own projection would instead produce unbounded output.
        if let Some(i) = stack.iter().rposition(|(ancestor, _)| {
            matches!(ancestor, Y::Named(n, _) if n == id) && !ancestor.contains_type_argument(ty)
        }) {
            if stack[i..].iter().any(|(_, projected)| *projected) || &stack[i].0 != ty {
                return Err(self.error(
                    span,
                    "type",
                    format!("cyclic {mode:?} projection for {ty}"),
                ));
            }
            return Ok(());
        }
        stack.push((ty.clone(), hook.is_some()));
        if let Some(binding) = hook {
            self.ready(binding.effect)?;
            let binding = self.implementations[&target].clone();
            let Y::Fn(inputs, result, _) = self.instance(&binding, span) else {
                unreachable!()
            };
            self.unify(span, &inputs[0], ty)?;
            if mode == Output::Encode {
                self.check_output(&self.norm(&result), mode, span, stack)?;
            }
        } else if decl.field_owner.is_some() || (decl.fields.is_none() && decl.variants.is_empty())
        {
            if mode != Output::Debug {
                return Err(self.error(
                    span,
                    "type",
                    format!("opaque type {ty} needs a public {}() method", mode.method()),
                ));
            }
        } else {
            let sub = decl
                .vars
                .iter()
                .copied()
                .zip(args.iter().cloned())
                .collect();
            let fields = decl.members().map(|t| t.replace(&sub)).collect::<Vec<_>>();
            for t in fields {
                self.check_output(&t, mode, span, stack)?;
            }
        }
        stack.pop();
        Ok(())
    }
}
