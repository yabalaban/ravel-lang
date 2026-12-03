use super::*;
impl Cx<'_> {
    pub(super) fn pattern(&mut self, p: &Pat, subject: &Y) -> Result<()> {
        match &p.kind {
            P::Wildcard => {}
            P::Name(n) => self.define(n, Binding::new(subject.clone()), p.span)?,
            P::Lit(l) => self.unify(p.span, &self.literal_type(l, p.span)?, subject)?,
            P::Tuple(ps) => {
                let ts = ps.iter().map(|_| self.fresh()).collect::<Vec<_>>();
                self.unify(p.span, &Y::Tuple(ts.clone()), subject)?;
                for (q, t) in ps.iter().zip(ts) {
                    self.pattern(q, &t)?;
                }
            }
            P::Record(ns) => {
                for n in ns {
                    let t = self.fresh();
                    self.require(
                        p.span,
                        Check::Field(n.clone()),
                        vec![subject.clone(), t.clone()],
                    );
                    self.define(n, Binding::new(t), p.span)?;
                }
            }
            P::List(ps, tail) => {
                let elem = self.fresh();
                self.unify(p.span, &list(elem.clone()), subject)?;
                for q in ps {
                    self.pattern(q, &elem)?;
                }
                if let Some(q) = tail {
                    self.pattern(q, subject)?;
                }
            }
            P::Apply(n, ps) => {
                let b = self
                    .find(n)
                    .cloned()
                    .ok_or_else(|| self.error(p.span, "type", format!("unknown pattern {n}")))?;
                let t = self.instance(&b, p.span);
                if n.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
                    let (payloads, result) = match &t {
                        Y::Fn(args, result, _) => (args.as_slice(), result.as_ref()),
                        _ => (&[][..], &t),
                    };
                    if ps.len() != payloads.len() {
                        return Err(self.error(
                            p.span,
                            "type",
                            format!(
                                "constructor {n} expects {} pattern arguments, found {}",
                                payloads.len(),
                                ps.len()
                            ),
                        ));
                    }
                    self.unify(p.span, result, subject)?;
                    for (q, a) in ps.iter().zip(payloads) {
                        self.pattern(q, a)?;
                    }
                } else {
                    let captured = self.fresh();
                    let is_grammar =
                        matches!(self.norm(&t), Y::Named(name, _) if name == crate::PATTERN_TYPE);
                    if is_grammar {
                        self.unify(p.span, subject, &self.text_type(p.span)?)?;
                        self.unify(
                            p.span,
                            &t,
                            &app(crate::PATTERN_TYPE, vec![captured.clone()]),
                        )?;
                    } else {
                        if !b.matcher {
                            return Err(self.error(
                                p.span,
                                "type",
                                format!("{n} must be a text pattern or a named match"),
                            ));
                        }
                        self.unify(p.span, &t, &fun(vec![subject.clone()], captured.clone()))?;
                        let id = b.effect.ok_or_else(|| {
                            self.error(
                                p.span,
                                "effect",
                                "cannot establish read-only pattern helper",
                            )
                        })?;
                        self.callsafe.push((id, self.path.clone(), p.span));
                        self.note_effect(Some(id));
                    }
                    match ps.as_slice() {
                        [] if is_grammar => self.unify(p.span, &captured, &atom("Unit"))?,
                        [q] => self.pattern(q, &captured)?,
                        _ => return Err(self.error(p.span, "type", "expected one result pattern")),
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn arms(&mut self, arms: &[Arm], subject: &Y) -> Result<Y> {
        let mut out = None;
        for Arm(p, body, guard) in arms {
            self.scopes.push(Scope::default());
            self.pattern(p, subject)?;
            if let Some(test) = guard {
                let t = self.expr(test)?;
                self.unify(test.span, &atom("Bool"), &t)?;
            }
            let a = self.stmts(body)?;
            if self.norm(&a) != Y::Never {
                if let Some(previous) = &out {
                    out = Some(self.join_branches(p.span, previous, &a)?);
                } else {
                    out = Some(a);
                }
            }
            self.scopes.pop();
        }
        Ok(out.unwrap_or(Y::Never))
    }
    pub(super) fn sequence(&mut self, seq: &Seq) -> Result<(Option<Y>, Map<String, Y>)> {
        let mut positional = vec![];
        let mut named = Map::new();
        for term in seq {
            if let G::Bind(n, inner) = &term.kind {
                self.record_fields.insert(n.clone());
                let t = self.gterm(inner)?.ok_or_else(|| {
                    self.error(term.span, "type", "cannot bind a noncapturing pattern term")
                })?;
                if named.insert(n.clone(), t).is_some() {
                    return Err(self.error(term.span, "type", format!("duplicate capture {n}")));
                }
            } else if let Some(v) = self.gterm(term)? {
                positional.push(v);
            }
        }
        let ty = if !named.is_empty() {
            if !positional.is_empty() {
                return Err(self.error(
                    seq[0].span,
                    "type",
                    "cannot mix named and positional captures",
                ));
            }
            Some(Y::Record(named.clone()))
        } else if positional.len() > 1 {
            Some(Y::Tuple(positional))
        } else {
            positional.pop()
        };
        Ok((ty, named))
    }
    fn gterm(&mut self, t: &Term) -> Result<Option<Y>> {
        Ok(match &t.kind {
            G::Literal(_) => None,
            G::Name(n) => {
                if self.find(n).is_some() {
                    let actual = self.read(n, t.span)?;
                    let output = self.fresh();
                    self.unify(
                        t.span,
                        &app(crate::PATTERN_TYPE, vec![output.clone()]),
                        &actual,
                    )?;
                    Some(output)
                } else {
                    match n.as_str() {
                        "int" => Some(atom("Int")),
                        "ident" | "rest" => Some(self.text_type(t.span)?),
                        "hspace" => None,
                        "chars" => Some(list(atom("Char"))),
                        _ => {
                            return Err(self.error(
                                t.span,
                                "type",
                                format!("unknown text pattern {n}"),
                            ))
                        }
                    }
                }
            }
            G::Group(seq) => self.sequence(seq)?.0,
            G::Bind(_, inner) => self.gterm(inner)?,
            G::Expression(expr) => {
                let id = self.effect();
                let outer = self.current.replace(id);
                let grammar = self.expr(expr)?;
                self.current = outer;
                self.callsafe.push((id, self.path.clone(), expr.span));
                let result = self.fresh();
                self.unify(
                    expr.span,
                    &app(crate::PATTERN_TYPE, vec![result.clone()]),
                    &grammar,
                )?;
                Some(result)
            }
        })
    }
}
