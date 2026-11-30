use super::*;
impl Cx<'_> {
    pub(super) fn pattern(&mut self, p: &Pat, subject: &Y) -> Result<()> {
        match &p.kind {
            P::Wildcard => {}
            P::Name(n) => self.define(n, Binding::new(subject.clone()), p.span)?,
            P::Lit(l) => self.unify(p.span, &super::expressions::literal(l), subject)?,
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
                    .ok_or_else(|| self.error(p.span, "type", format!("unknown pattern {n}")))?;
                let t = self.instance(&b, p.span);
                if n.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
                    let expected = ps.iter().map(|_| self.fresh()).collect::<Vec<_>>();
                    let ctor = if expected.is_empty() {
                        subject.clone()
                    } else {
                        fun(expected.clone(), subject.clone())
                    };
                    self.unify(p.span, &ctor, &t)?;
                    for (q, a) in ps.iter().zip(&expected) {
                        self.pattern(q, a)?;
                    }
                } else {
                    let captured = self.fresh();
                    let is_grammar = matches!(self.norm(&t),Y::Named(n,_) if n=="Grammar");
                    if is_grammar {
                        self.unify(p.span, subject, &atom("Text"))?;
                        self.unify(p.span, &t, &app("Grammar", vec![captured.clone()]))?;
                    } else {
                        if !b.matcher {
                            return Err(self.error(
                                p.span,
                                "type",
                                format!("{n} must be a grammar or a named match"),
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
        let out = self.fresh();
        for (p, body) in arms {
            self.scopes.push(Scope::default());
            self.pattern(p, subject)?;
            let a = self.stmts(body)?;
            self.unify(p.span, &out, &a)?;
            self.scopes.pop();
        }
        Ok(out)
    }
    pub(super) fn sequence(&mut self, seq: &Seq) -> Result<(Option<Y>, Map<String, Y>)> {
        let mut positional = vec![];
        let mut named = Map::new();
        for term in seq {
            if let G::Bind(n, inner) = &term.kind {
                self.record_fields.insert(n.clone());
                let t = self.gterm(inner)?.ok_or_else(|| {
                    self.error(term.span, "type", "cannot bind a noncapturing grammar term")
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
                    self.unify(t.span, &app("Grammar", vec![output.clone()]), &actual)?;
                    Some(output)
                } else {
                    match n.as_str() {
                        "int" => Some(atom("Int")),
                        "ident" | "rest" => Some(atom("Text")),
                        "hspace" => None,
                        "chars" => Some(list(atom("Char"))),
                        _ => {
                            return Err(self.error(t.span, "type", format!("unknown grammar {n}")))
                        }
                    }
                }
            }
            G::Group(seq) => self.sequence(seq)?.0,
            G::Bind(_, inner) => self.gterm(inner)?,
            G::Comb(n, sep, seq) => {
                if n == "sep" && sep.as_deref() == Some("") {
                    return Err(self.error(t.span, "type", "separator must be nonempty"));
                }
                let (v, _) = self.sequence(seq)?;
                let v = v.unwrap_or_else(|| atom("Unit"));
                if matches!(n.as_str(), "line" | "section") {
                    Some(v)
                } else {
                    Some(list(v))
                }
            }
        })
    }
}
