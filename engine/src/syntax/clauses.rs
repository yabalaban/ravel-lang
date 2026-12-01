//! Delimited token grammars. Each projection becomes an ordinary lexical
//! function in its defining module. Captures retain their caller AST and spans.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

pub(crate) type Forms = BTreeMap<String, Rc<Form>>;
pub(crate) struct Form {
    pub(super) receiver: bool,
    clauses: Vec<Clause>,
}
pub(crate) struct Clause {
    terms: Vec<Terminal>,
    helper: String,
}
enum Terminal {
    Token(String),
    Expr,
    Ident,
    Arm,
    Block,
    Place,
    Pattern,
    Many(Vec<Clause>),
}

pub(crate) fn syntax_helper(key: &str, form: &str) -> bool {
    key.strip_prefix("@syntax/")
        .and_then(|s| s.split_once('/'))
        .is_some_and(|(name, _)| name == form)
}

fn positional(pattern: Pat) -> Param {
    Param {
        pattern,
        annotation: None,
        label: None,
        readonly: false,
    }
}

impl Parser {
    pub(super) fn syntax_decl(&mut self, exported: bool, body: &mut Block) -> Result<()> {
        self.need("syntax")?;
        let name = self.value_name()?;
        if self.forms.contains_key(&name) {
            return Err(self.error(format!("syntax {name} is already in scope")));
        }
        let receiver = if self.eat("(") {
            let start = self.start();
            let binding = self.value_name()?;
            let p = Node::new(start, self.end(), P::Name(binding));
            self.need(")")?;
            Some(p)
        } else {
            None
        };
        let clauses = self.clause_list(
            &format!("@syntax/{name}"),
            false,
            receiver.as_ref(),
            exported,
            body,
        )?;
        let form = Rc::new(Form {
            receiver: receiver.is_some(),
            clauses,
        });
        self.forms.insert(name.clone(), form.clone());
        if exported {
            self.published.insert(name, form);
        }
        Ok(())
    }

    fn clause_list(
        &mut self,
        owner: &str,
        repeated: bool,
        receiver: Option<&Pat>,
        exported: bool,
        body: &mut Block,
    ) -> Result<Vec<Clause>> {
        self.need("{")?;
        self.lines();
        let mut clauses = Vec::new();
        let mut prefixes = BTreeSet::new();
        while !self.eat("}") {
            let start = self.start();
            let mut terms = Vec::new();
            let mut params = Vec::new();
            let mut names = BTreeSet::new();
            if let Some(pattern) = receiver {
                let P::Name(binding) = &pattern.kind else {
                    unreachable!()
                };
                names.insert(binding.clone());
                params.push(positional(pattern.clone()));
            }
            while !self.eat("=>") {
                let term = if matches!(self.token().kind, Kind::Text(_)) {
                    let token = self.string()?;
                    let spelling =
                        lexer::lex(&token)
                            .ok()
                            .filter(|ts| ts.len() == 2)
                            .and_then(|ts| match &ts[0].kind {
                                Kind::Name(n) => Some(n.clone()),
                                Kind::Symbol(s) => Some(s.to_string()),
                                _ => None,
                            });
                    if spelling.as_deref() != Some(token.as_str()) || token == "}" {
                        return Err(Error::new(
                            [start, self.end()],
                            "expected a single identifier or punctuation token",
                        ));
                    }
                    Terminal::Token(token)
                } else {
                    let local = self.start();
                    let binding = self.value_name()?;
                    if !names.insert(binding.clone()) {
                        return Err(Error::new(
                            [local, self.end()],
                            format!("duplicate syntax capture {binding}"),
                        ));
                    }
                    let mut param = positional(Node::new(local, self.end(), P::Name(binding)));
                    self.need("=")?;
                    if self.word() == "pattern" {
                        let payload = Node::new(local, self.end(), T::Named("_".into(), vec![]));
                        param.annotation = Some(Node::new(
                            local,
                            self.end(),
                            T::Named("Grammar".into(), vec![payload]),
                        ));
                    }
                    params.push(param);
                    if self.eat("many") {
                        if repeated {
                            return Err(self.error(
                                "a repeated clause cannot itself consume the remaining rows",
                            ));
                        }
                        let nested = format!("{owner}/{}/rows", clauses.len());
                        Terminal::Many(self.clause_list(&nested, true, None, exported, body)?)
                    } else {
                        let category = match self.word() {
                            "expr" => Terminal::Expr,
                            "ident" => Terminal::Ident,
                            "arm" => Terminal::Arm,
                            "block" => Terminal::Block,
                            "place" => Terminal::Place,
                            "pattern" => Terminal::Pattern,
                            _ => return Err(self.error(
                                "expected expr, ident, arm, block, place, pattern or many capture",
                            )),
                        };
                        self.at += 1;
                        category
                    }
                };
                let consumes_rest = matches!(term, Terminal::Many(_) | Terminal::Pattern);
                terms.push(term);
                self.lines();
                if consumes_rest && self.word() != "=>" {
                    return Err(self.error("a pattern or many capture must end the clause"));
                }
            }
            let prefix =
                match terms.as_slice() {
                    [Terminal::Token(token), ..] => Some((false, token.clone())),
                    [Terminal::Expr, Terminal::Token(token), ..] if repeated => {
                        Some((true, token.clone()))
                    }
                    _ if repeated => return Err(self.error(
                        "a repeated clause needs a leading literal or expr followed by a literal",
                    )),
                    _ => None,
                };
            if !prefixes.insert(prefix) {
                return Err(Error::new(
                    [start, self.end()],
                    "syntax clauses must have distinct leading tokens",
                ));
            }
            self.lines();
            let projection = self.body()?;
            self.lines();
            self.need(";")?;
            let helper = format!("{owner}/{}", clauses.len());
            let decl = Node::new(
                start,
                self.end(),
                S::Fn {
                    name: helper.clone(),
                    params,
                    result: None,
                    body: projection,
                    extension: false,
                },
            );
            body.push(if exported {
                Node::new(start, self.end(), S::Export(Box::new(decl)))
            } else {
                decl
            });
            clauses.push(Clause { terms, helper });
            self.lines();
        }
        if clauses.is_empty() {
            return Err(self.error("expected a syntax clause"));
        }
        Ok(clauses)
    }

    pub(super) fn syntax_call(
        &mut self,
        name: &str,
        start: usize,
        receiver: Option<Expr>,
    ) -> Result<E> {
        let form = self.forms[name].clone();
        let clauses = &form.clauses;
        let head_end = self.end();
        self.need("{")?;
        self.lines();
        let clause = clauses
            .iter()
            .find(
                |c| matches!(c.terms.first(), Some(Terminal::Token(token)) if self.word() == token),
            )
            .or_else(|| {
                clauses
                    .iter()
                    .find(|c| !matches!(c.terms.first(), Some(Terminal::Token(_))))
            })
            .ok_or_else(|| self.error(format!("no matching clause for syntax {name}")))?;
        let call = self.clause_projection(clause, start, head_end, receiver)?;
        self.need("}")?;
        Ok(call)
    }

    fn clause_projection(
        &mut self,
        clause: &Clause,
        start: usize,
        head_end: usize,
        receiver: Option<Expr>,
    ) -> Result<E> {
        let mut args: Vec<_> = receiver.into_iter().map(|r| (None, r)).collect();
        for (i, term) in clause.terms.iter().enumerate() {
            let item = match term {
                Terminal::Token(t) => {
                    self.need(t)?;
                    self.lines();
                    continue;
                }
                Terminal::Expr => self.capture_expr(clause.terms.get(i + 1))?,
                Terminal::Ident => {
                    let start = self.start();
                    let name = self.ident()?;
                    Node::new(start, self.end(), E::Name(name))
                }
                Terminal::Arm => self.capture_arm()?,
                Terminal::Block => {
                    let start = self.start();
                    let body = self.block()?;
                    Node::new(start, self.end(), E::Lambda(vec![], body))
                }
                Terminal::Pattern => {
                    let seq = self.seq()?;
                    Node::new(start, self.token().span[1], E::Grammar(vec![(seq, None)]))
                }
                Terminal::Many(rows) => self.repeated_rows(rows)?,
                Terminal::Place => {
                    let place = self.capture_expr(clause.terms.get(i + 1))?;
                    Self::capture_place(place)?
                }
            };
            args.push((None, item));
            self.lines();
        }
        Ok(E::Call(
            Box::new(Node::new(start, head_end, E::Name(clause.helper.clone()))),
            args,
        ))
    }

    fn repeated_rows(&mut self, clauses: &[Clause]) -> Result<Expr> {
        let start = self.start();
        let mut items = vec![];
        while self.word() != "}" {
            let row = self.start();
            let leading = clauses.iter().find(|clause| {
                matches!(clause.terms.first(), Some(Terminal::Token(t)) if t == self.word())
            });
            let clause = leading
                .or_else(|| self.delimited_row(clauses))
                .ok_or_else(|| self.error("expected a matching repeated clause"))?;
            let projection = self.clause_projection(clause, row, row, None)?;
            items.push(Node::new(row, self.end(), projection));
        }
        Ok(Node {
            generated: true,
            span: [start, self.start()],
            kind: E::List(items),
        })
    }

    fn delimited_row<'c>(&self, clauses: &'c [Clause]) -> Option<&'c Clause> {
        let mut depth = 0;
        for i in self.at..self.tokens.len() {
            let word = self.word_at(i);
            if depth == 0 {
                if let Some(clause) = clauses.iter().find(|clause| {
                    matches!(clause.terms.as_slice(), [Terminal::Expr, Terminal::Token(t), ..] if t == word)
                }) { return Some(clause); }
            }
            match word {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" if depth == 0 => break,
                ")" | "]" | "}" => depth -= 1,
                _ => {}
            }
        }
        None
    }

    fn capture_expr(&mut self, next: Option<&Terminal>) -> Result<Expr> {
        let Some(Terminal::Token(stop)) = next else {
            return self.expr();
        };
        // A clause may use an infix operator as a separator. Mask the first
        // occurrence outside balanced delimiters while parsing the capture.
        let mut depth = 0;
        for i in self.at..self.tokens.len() {
            let word = self.word_at(i);
            if depth == 0 && word == stop {
                let boundary = self.tokens[i].span[0];
                let saved = std::mem::replace(&mut self.tokens[i].kind, Kind::End);
                let expr = self.expr();
                // A nested type initializer may split a >= token. The
                // delimiter's source offset stays stable across that split.
                let stop = self
                    .tokens
                    .partition_point(|token| token.span[0] < boundary);
                self.tokens[stop].kind = saved;
                return expr;
            }
            match word {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" if depth == 0 => break,
                ")" | "]" | "}" => depth -= 1,
                _ if self.tokens[i].kind == Kind::End => break,
                _ => {}
            }
        }
        self.expr()
    }

    // Freeze the subscript keys when capturing a place. Reading and replacing
    // the slot happen together each time the projection invokes the updater.
    fn capture_place(mut place: Expr) -> Result<Expr> {
        use super::lowering::statement;
        fn keys(place: &mut Expr, body: &mut Block) -> Result<()> {
            match &mut place.kind {
                E::Name(_) => Ok(()),
                E::Field(base, _) => keys(base, body),
                E::Index(base, key, _) => {
                    keys(base, body)?;
                    let [start, end] = key.span;
                    let name = format!("@place/key/{start}");
                    let reference = Node::new(start, end, E::Name(name.clone()));
                    let value = std::mem::replace(key.as_mut(), reference);
                    let binding = Node::new(start, end, P::Name(name));
                    body.push(statement([start, end], S::Let(binding, None, value)));
                    Ok(())
                }
                _ => Err(Error::new(place.span, "expected a writable place")),
            }
        }
        let [start, end] = place.span;
        let mut body = vec![];
        keys(&mut place, &mut body)?;
        let step = "@place/step";
        let callback = positional(Node::new(start, end, P::Name(step.into())));
        let update = S::Assign(
            place,
            UPDATE.into(),
            Node::new(start, end, E::Name(step.into())),
        );
        let function = Node::new(
            start,
            end,
            E::Lambda(vec![callback], vec![statement([start, end], update)]),
        );
        body.push(statement([start, end], S::Expr(function)));
        Ok(Node::new(start, end, E::Block(body)))
    }

    // An arm builds a unary matcher given success(value) and miss() branches.
    // Internal binders cannot be spelled by source. Both branches stay lazy.
    fn capture_arm(&mut self) -> Result<Expr> {
        let start = self.start();
        let (pat, guard) = self.arm_head()?;
        let mut body = self.body()?;
        let end = self.end();
        let expr = |kind| Node::new(start, end, kind);
        let stmt = |e| vec![Node::new(start, end, S::Expr(e))];
        let invoke = |name: &str, args| expr(E::Call(Box::new(expr(E::Name(name.into()))), args));
        let success = "@arm/success";
        let miss = "@arm/miss";
        let payload = if matches!(
            body.as_slice(),
            [Node {
                kind: S::Expr(_),
                ..
            }]
        ) {
            let S::Expr(value) = body.pop().unwrap().kind else {
                unreachable!()
            };
            value
        } else {
            // A statement body has its own return target.
            expr(E::Call(Box::new(expr(E::Lambda(vec![], body))), vec![]))
        };
        let matched = Arm(pat, stmt(invoke(success, vec![(None, payload)])), guard);
        let fallback = Arm(
            Node::new(start, end, P::Wildcard),
            stmt(invoke(miss, vec![])),
            None,
        );
        let params = [success, miss].map(|n| positional(Node::new(start, end, P::Name(n.into()))));
        Ok(expr(E::Lambda(
            params.into(),
            stmt(expr(E::Match(None, vec![matched, fallback]))),
        )))
    }
}
