//! Result expressions are the only implicit conversion sites. Keep each
//! branch separate until all explicit and implicit exits have been checked.
use super::*;
use std::cell::RefCell;

type Exit = (Range, Y, Option<SomeReturn>);
#[derive(Clone)]
pub(super) struct ReturnSites {
    expected: Y,
    sites: Rc<RefCell<Vec<Exit>>>,
}
impl ReturnSites {
    pub(super) fn new(expected: Y) -> Self {
        Self {
            expected,
            sites: Default::default(),
        }
    }
}

impl Cx<'_> {
    pub(super) fn return_site(&self, span: Range, ty: Y, wrap: Option<SomeReturn>) {
        self.ret
            .as_ref()
            .unwrap()
            .sites
            .borrow_mut()
            .push((span, ty, wrap));
    }

    pub(super) fn return_expr(&mut self, e: &Expr, st: &Stmt) -> Result<Y> {
        let expected = self.norm(&self.ret.as_ref().unwrap().expected);
        let ty = self.expr_hinted(e, true, Some(&expected))?;
        // These forms already recorded their individual result paths.
        if !matches!(
            e.kind,
            E::If(_, _, Some(_)) | E::Match(Some(_), _) | E::Block(_)
        ) {
            self.return_site(e.span, ty.clone(), Some(st.some_return.clone()));
        }
        Ok(ty)
    }

    pub(super) fn callback_result_hint(
        &mut self,
        hint: Option<&Y>,
        args: &[Y],
        span: Range,
    ) -> Result<Y> {
        if let Some(Y::Fn(inputs, result, _)) = hint {
            if inputs.len() == args.len() {
                for (p, a) in inputs.iter().zip(args) {
                    self.unify(span, p, a)?;
                }
                if self.optional_result(result, span).is_some() {
                    return Ok(*result.clone());
                }
            }
        }
        Ok(self.fresh())
    }
    pub(super) fn optional_result(&self, ty: &Y, span: Range) -> Option<(String, Y)> {
        let Y::Named(name, args) = self.norm(ty) else {
            return None;
        };
        let [payload] = args.as_slice() else {
            return None;
        };
        if !name.ends_with("::Option") {
            return None;
        }
        let option = self
            .option_type(span, Some(name.clone()), "optional return")
            .ok()?;
        (option == name).then(|| (name, payload.clone()))
    }

    pub(super) fn finish_returns(&mut self, span: Range, expected: &Y) -> Result<()> {
        let sites = std::mem::take(&mut *self.ret.as_ref().unwrap().sites.borrow_mut());
        if !self.pending.is_empty()
            && (sites.len() > 1 || self.optional_result(expected, span).is_some())
            && sites
                .iter()
                .any(|(_, ty, _)| matches!(self.norm(ty), Y::Var(_)))
        {
            self.solve()?;
        }
        let option = self.optional_result(expected, span).or_else(|| {
            sites
                .iter()
                .find_map(|(site, ty, _)| self.optional_result(ty, *site))
        });
        if let Some((name, payload)) = option {
            let target = app(&name, vec![payload.clone()]);
            self.unify(span, expected, &target)?;
            for (site, ty, marker) in sites {
                match self.norm(&ty) {
                    Y::Named(id, _) if id == name => self.unify(site, &ty, &target)?,
                    // Preserve existing optional flows for unresolved parameters.
                    Y::Never => continue,
                    Y::Var(id)
                        if !self.rigid.contains_key(&id)
                            && self.norm(&ty) != self.norm(&payload) =>
                    {
                        self.unify(site, &ty, &target)?
                    }
                    _ => match marker {
                        Some(marker) => {
                            self.unify(site, &ty, &payload)?;
                            let stored = marker.get_or_init(|| name.clone());
                            debug_assert_eq!(stored, &name);
                        }
                        None => self.unify(site, &ty, &target)?,
                    },
                }
            }
        } else {
            let mut result = Y::Never;
            for (site, ty, _) in sites {
                result = self.join_branches(site, &result, &ty)?;
            }
            self.unify(span, expected, &result)?;
        }
        Ok(())
    }
}
