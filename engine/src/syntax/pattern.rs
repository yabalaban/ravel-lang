use super::*;

impl Parser {
    pub(super) fn literal(&mut self) -> Option<Lit> {
        let lit = match &self.token().kind {
            Kind::Text(x) => Lit::Text(x.clone()),
            Kind::Char(c) => Lit::Char(*c),
            Kind::Int(x) => Lit::Int(x.clone()),
            Kind::Name(s) if s == "true" || s == "false" => Lit::Bool(s == "true"),
            _ => return None,
        };
        self.at += 1;
        Some(lit)
    }
    pub(super) fn pattern(&mut self) -> Result<Pat> {
        let start = self.start();
        let kind = if let Some(lit) = self.literal() {
            P::Lit(lit)
        } else if self.eat("_") {
            P::Wildcard
        } else if self.eat("-") {
            let Kind::Int(s) = self.token().kind.clone() else {
                return Err(self.error("expected an integer pattern"));
            };
            self.at += 1;
            P::Lit(Lit::Int(if s == "0" { s } else { format!("-{s}") }))
        } else if self.eat("(") {
            if self.eat(")") {
                P::Lit(Lit::Unit)
            } else {
                let first = self.pattern()?;
                self.need(",")?;
                let mut xs = vec![first];
                xs.extend(self.nonempty_csv(")", Self::pattern)?);
                P::Tuple(xs)
            }
        } else if self.eat("{") {
            P::Record(self.nonempty_csv("}", Self::value_name)?)
        } else if self.eat("[") {
            let mut prefix = vec![];
            let mut rest = None;
            while !self.eat("]") {
                if self.eat("..") {
                    rest = Some(Box::new(self.pattern()?));
                    self.need("]")?;
                    break;
                }
                prefix.push(self.pattern()?);
                if !self.eat(",") {
                    self.need("]")?;
                    break;
                }
                if self.word() == "]" {
                    return Err(self.error("expected a list pattern after comma"));
                }
            }
            P::List(prefix, rest)
        } else {
            let name = self.ident()?;
            if self.eat("(") {
                P::Apply(name, self.many_csv(")", Self::pattern)?)
            } else if name.starts_with(|c: char| c.is_ascii_uppercase()) {
                P::Apply(name, vec![])
            } else {
                P::Name(name)
            }
        };
        Ok(Node::new(start, self.end(), kind))
    }
    pub(super) fn seq(&mut self) -> Result<Seq> {
        self.lines();
        let mut terms = vec![];
        while !self.eof() && !matches!(self.word(), "}" | ")" | ";" | "=>") {
            terms.push(self.term(true)?);
            self.lines();
        }
        if terms.is_empty() {
            Err(self.error("expected a text pattern term"))
        } else {
            Ok(terms)
        }
    }
    fn term(&mut self, allow_bind: bool) -> Result<Term> {
        let start = self.start();
        let kind = if let Kind::Text(text) = self.token().kind.clone() {
            self.at += 1;
            G::Literal(text)
        } else if self.eat("(") {
            let seq = self.seq()?;
            self.need(")")?;
            G::Group(seq)
        } else {
            let name = self.ident()?;
            let next = self.nonline(self.at);
            let word = self.word_at(next);
            if allow_bind && word == "=" {
                self.at = next + 1;
                self.lines();
                G::Bind(name, Box::new(self.term(false)?))
            } else if self.forms.rules.get(&name).is_some_and(|form| {
                (!form.receiver && word == "{")
                    || (form.receiver
                        && word == "("
                        && self
                            .after_group(next)
                            .is_some_and(|after| self.word_at(self.nonline(after)) == "{"))
            }) {
                self.at = next;
                let receiver = if self.eat("(") {
                    self.lines();
                    let value = self.expr()?;
                    self.lines();
                    self.need(")")?;
                    self.lines();
                    Some(value)
                } else {
                    None
                };
                let form = self.syntax_call(&name, start, receiver)?;
                G::Expression(Box::new(Node {
                    span: [start, self.end()],
                    kind: form,
                    generated: true,
                }))
            } else {
                G::Name(name)
            }
        };
        Ok(Node::new(start, self.end(), kind))
    }
    /// Capture projected clauses inside a syntax form's existing braces.
    /// The form owns the closing delimiter; captures keep caller source spans.
    pub(super) fn capture_pattern_rules(&mut self) -> Result<Expr> {
        let start = self.start();
        self.lines();
        let mut rules = vec![];
        if self.word() == "}" {
            return Err(self.error("expected at least one text pattern rule"));
        }
        while self.word() != "}" {
            let seq = self.seq()?;
            let projection = if self.eat("=>") {
                self.lines();
                Some(self.expr()?)
            } else {
                None
            };
            self.lines();
            self.need(";")?;
            self.lines();
            rules.push((seq, projection));
        }
        Ok(Node::new(start, self.start(), E::Grammar(rules)))
    }
}
