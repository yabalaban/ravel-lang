use super::*;

impl Cx<'_> {
    /// Resolve local aliases before reading nominal fields or function signatures.
    /// A nominal type terminates expansion, allowing recursive record/variant
    /// definitions; a cycle through aliases alone has no finite representation.
    pub(super) fn resolve_aliases(&mut self, module: &Module) -> Result<()> {
        let mut aliases = Map::new();
        for statement in &module.body {
            let mut st = statement;
            if let S::Export(inner) = &st.kind {
                st = inner;
            }
            if let S::Type(name, params, TypeDef::Alias(rhs)) = &st.kind {
                aliases.insert(name.as_str(), (params.as_slice(), rhs));
            }
        }
        fn visit<'a>(
            cx: &mut Cx<'_>,
            name: &'a str,
            aliases: &Map<&'a str, (&[String], &Ty)>,
            active: &mut Set<&'a str>,
        ) -> Result<()> {
            let id = cx.typename(name).unwrap();
            if cx.decls[&id].alias.is_some() {
                return Ok(());
            }
            let (params, rhs) = aliases[name];
            if !active.insert(name) {
                return Err(cx.error(rhs.span, "type", format!("cyclic type alias {name}")));
            }
            let mut pending = vec![rhs];
            while let Some(ty) = pending.pop() {
                match &ty.kind {
                    T::Named(n, args) => {
                        if !params.contains(n) {
                            if let Some((other, _)) = aliases.get_key_value(n.as_str()) {
                                visit(cx, other, aliases, active)?;
                            }
                        }
                        pending.extend(args);
                    }
                    T::Record(fs) => pending.extend(fs.iter().map(|(_, t)| t)),
                    T::Tuple(ts) => pending.extend(ts),
                    T::Fn(args, ret) => {
                        pending.extend(args);
                        pending.push(ret);
                    }
                }
            }
            active.remove(name);
            let substitutions = params
                .iter()
                .cloned()
                .zip(cx.decls[&id].vars.iter().copied().map(Y::Var))
                .collect();
            let resolved = cx.translate(rhs, Some(&substitutions))?;
            cx.decls.get_mut(&id).unwrap().alias = Some(resolved);
            Ok(())
        }
        for name in aliases.keys() {
            visit(self, name, &aliases, &mut Set::new())?;
        }
        Ok(())
    }

    pub(super) fn apply_type(&self, name: &str, args: Vec<Y>) -> Y {
        if let Some(decl) = self.decls.get(name) {
            if let Some(target) = &decl.alias {
                let bindings = decl.vars.iter().copied().zip(args).collect();
                return target.replace(&bindings);
            }
        }
        app(name, args)
    }
}
