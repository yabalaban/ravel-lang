//! Delimited token grammars. Each projection becomes an ordinary lexical
//! function in its defining module. Captures retain their caller AST and spans.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

#[derive(Clone, Default)]
pub(crate) struct Forms {
    pub(crate) rules: BTreeMap<String, Rc<Form>>,
    pub(crate) fragments: BTreeMap<String, Capture>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Capture {
    Expr,
    Ident,
    Arm,
    Block,
    Place,
    Pattern,
    PatternRules,
    ArmList,
    BlockContents,
    Rows,
}

impl Capture {
    fn kernel(name: &str) -> Option<Self> {
        Some(match name {
            "__expr" => Self::Expr,
            "__ident" => Self::Ident,
            "__arm" => Self::Arm,
            "__block" => Self::Block,
            "__place" => Self::Place,
            "__pattern" => Self::Pattern,
            "__rows" => Self::Rows,
            _ => return None,
        })
    }
}
pub(crate) struct Form {
    pub(super) receiver: bool,
    pub(super) optional_head: bool,
    clauses: Vec<Clause>,
}
pub(crate) struct Clause {
    terms: Vec<Terminal>,
    // Direct rule projections preserve the syntactic-value and binder
    // semantics of matches and recognizers in the caller.
    helper: Option<String>,
}
enum Terminal {
    Token(String),
    Capture(Capture),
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
        keyword_only: false,
        default: None,
        readonly: false,
    }
}

impl Parser {
    pub(super) fn syntax_decl(&mut self, exported: bool, body: &mut Block) -> Result<()> {
        self.need("syntax")?;
        // Contextual here so an existing form named `fragment` still parses.
        if self.word() == "fragment" && self.word_at(self.at + 2) == "=" {
            self.at += 1;
            return self.fragment_decl(exported);
        }
        let name = self.value_name()?;
        if self.forms.rules.contains_key(&name) {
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
        let optional_head = if self.eat("[") {
            if receiver.is_some() {
                return Err(self.error("a receiver form cannot also take a prefix argument"));
            }
            if self.fragment_kind()? != Capture::Expr {
                return Err(self.error("a prefix argument requires an expression fragment"));
            }
            self.need("]")?;
            true
        } else {
            false
        };
        let clauses = self.clause_list(
            &format!("@syntax/{name}"),
            false,
            receiver.as_ref(),
            &[],
            exported,
            body,
        )?;
        let form = Rc::new(Form {
            receiver: receiver.is_some(),
            optional_head,
            clauses,
        });
        self.forms.rules.insert(name.clone(), form.clone());
        if exported {
            self.published.rules.insert(name, form);
        }
        Ok(())
    }

    fn fragment_decl(&mut self, exported: bool) -> Result<()> {
        let start = self.start();
        let name = self.value_name()?;
        if name.starts_with("__") || self.forms.fragments.contains_key(&name) {
            return Err(Error::new(
                [start, self.end()],
                format!("duplicate syntax fragment {name}"),
            ));
        }
        self.need("=")?;
        let capture = if self.word() == "contents" && self.word_at(self.at + 1) == "(" {
            self.at += 1;
            self.need("(")?;
            if self.fragment_kind()? != Capture::Block {
                return Err(self.error("contents requires a block fragment"));
            }
            self.need(")")?;
            Capture::BlockContents
        } else if self.word() == "clauses" && self.word_at(self.at + 1) == "(" {
            self.at += 1;
            self.need("(")?;
            let capture = match self.fragment_kind()? {
                Capture::Pattern => Capture::PatternRules,
                Capture::Arm => Capture::ArmList,
                _ => {
                    return Err(self.error("clauses requires a text pattern or match arm fragment"))
                }
            };
            self.need(")")?;
            capture
        } else if self.syntax_kernel && self.word().starts_with("__") {
            let native = Capture::kernel(self.word())
                .ok_or_else(|| self.error("unknown native syntax fragment"))?;
            self.at += 1;
            native
        } else {
            self.fragment_kind()?
        };
        self.forms.fragments.insert(name.clone(), capture);
        if exported {
            self.published.fragments.insert(name, capture);
        }
        Ok(())
    }

    fn fragment_kind(&mut self) -> Result<Capture> {
        let name = self.word();
        let capture = self
            .forms
            .fragments
            .get(name)
            .copied()
            .ok_or_else(|| self.error(format!("unknown syntax fragment {name}")))?;
        self.at += 1;
        Ok(capture)
    }

    fn clause_list(
        &mut self,
        owner: &str,
        repeated: bool,
        receiver: Option<&Pat>,
        outer: &[Param],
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
            let mut delimiters = Vec::new();
            let mut params = outer.to_vec();
            let mut names = outer.iter().filter_map(|param| match &param.pattern.kind {
                P::Name(name) => Some(name.clone()),
                _ => None,
            }).collect::<BTreeSet<_>>();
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
                    match token.as_str() {
                        "(" => delimiters.push(")"),
                        "[" => delimiters.push("]"),
                        "{" => delimiters.push("}"),
                        ")" | "]" if delimiters.pop() != Some(token.as_str()) => {
                            return Err(Error::new([start, self.end()], "unbalanced syntax clause delimiter"));
                        }
                        _ => {}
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
                    let capture = self.fragment_kind()?;
                    let terminal = if capture == Capture::Rows {
                        if repeated {
                            return Err(self.error(
                                "a repeated clause cannot itself consume the remaining rows",
                            ));
                        }
                        let nested = format!("{owner}/{}/rows", clauses.len());
                        Terminal::Many(self.clause_list(&nested, true, None, &params, exported, body)?)
                    } else {
                        Terminal::Capture(capture)
                    };
                    if matches!(
                        terminal,
                        Terminal::Capture(Capture::Pattern | Capture::PatternRules)
                    ) {
                        let payload = Node::new(local, self.end(), T::Named("_".into(), vec![]));
                        param.annotation = Some(Node::new(
                            local,
                            self.end(),
                            T::Named(crate::PATTERN_TYPE.into(), vec![payload]),
                        ));
                    }
                    params.push(param);
                    terminal
                };
                let consumes_rest = matches!(
                    term,
                    Terminal::Many(_)
                        | Terminal::Capture(
                            Capture::Pattern
                                | Capture::PatternRules
                                | Capture::ArmList
                                | Capture::BlockContents
                        )
                );
                terms.push(term);
                self.lines();
                if consumes_rest && self.word() != "=>" {
                    return Err(
                        self.error("a capture consuming the remaining body must end the clause")
                    );
                }
            }
            if let Some(close) = delimiters.pop() {
                return Err(Error::new([start, self.end()], format!("unbalanced syntax clause delimiter; expected {close:?}")));
            }
            let prefix =
                match terms.as_slice() {
                    [Terminal::Token(token), ..] => Some((false, token.clone())),
                    [Terminal::Capture(Capture::Expr), Terminal::Token(token), ..] if repeated => {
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
            // A form that forwards its sole clause-list capture is syntax
            // sugar for that value at the call site, including its lexical
            // scope, polymorphism and source locations. Other forms call
            // their projection function in the declaration's lexical scope.
            // Literal tokens add no parameters. A receiver or another live
            // capture still needs the helper so its evaluation is preserved.
            let forwards_rules = match (terms.as_slice(), params.as_slice(), projection.as_slice())
            {
                (
                    [.., Terminal::Capture(Capture::PatternRules | Capture::ArmList)],
                    [param],
                    [Node {
                        kind: S::Expr(expr),
                        ..
                    }],
                ) => {
                    matches!((&param.pattern.kind, &expr.kind), (P::Name(a), E::Name(b)) if a == b)
                }
                _ => false,
            };
            let helper = if forwards_rules {
                None
            } else {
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
                Some(helper)
            };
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
        let form = self.forms.rules[name].clone();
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
        let arguments = receiver.into_iter().map(|expr| (ArgumentKind::Positional, expr)).collect();
        let call = self.clause_projection(clause, start, head_end, arguments)?;
        self.need("}")?;
        Ok(call)
    }

    fn clause_projection(
        &mut self,
        clause: &Clause,
        start: usize,
        head_end: usize,
        mut args: Vec<Arg>,
    ) -> Result<E> {
        let mut bindings = Vec::new();
        for (i, term) in clause.terms.iter().enumerate() {
            let item = match term {
                Terminal::Token(t) => {
                    self.need(t)?;
                    self.lines();
                    continue;
                }
                Terminal::Capture(Capture::Expr) => self.capture_expr(clause.terms.get(i + 1))?,
                Terminal::Capture(Capture::Ident) => {
                    let start = self.start();
                    let name = self.ident()?;
                    Node::new(start, self.end(), E::Name(name))
                }
                Terminal::Capture(Capture::Arm) => self.capture_arm()?,
                Terminal::Capture(Capture::Block) => {
                    let start = self.start();
                    let body = self.block()?;
                    Node::new(start, self.end(), E::Lambda(vec![], body))
                }
                Terminal::Capture(Capture::BlockContents) => {
                    let start = self.start();
                    let body = self.block_contents()?;
                    Node::new(start, self.start(), E::Lambda(vec![], body))
                }
                Terminal::Capture(Capture::Pattern) => {
                    let seq = self.seq()?;
                    Node::new(start, self.token().span[1], E::Grammar(vec![(seq, None)]))
                }
                Terminal::Capture(Capture::PatternRules) => self.capture_pattern_rules()?,
                Terminal::Capture(Capture::ArmList) => self.capture_arm_list()?,
                Terminal::Many(rows) => {
                    for (index, (_, expr)) in args.iter_mut().enumerate() {
                        let span = expr.span;
                        let name = format!("@capture/{start}/{index}");
                        let reference = Node::new(span[0], span[1], E::Name(name.clone()));
                        let value = std::mem::replace(expr, reference);
                        let pattern = Node::new(span[0], span[1], P::Name(name));
                        bindings.push(super::lowering::statement(span, S::Let(pattern, None, value)));
                    }
                    self.repeated_rows(rows, &args)?
                }
                Terminal::Capture(Capture::Rows) => unreachable!("row capture carries its clauses"),
                Terminal::Capture(Capture::Place) => {
                    let place = self.capture_expr(clause.terms.get(i + 1))?;
                    Self::capture_place(place)?
                }
            };
            args.push((ArgumentKind::Positional, item));
            self.lines();
        }
        match &clause.helper {
            Some(helper) => {
                let call = E::Call(
                    Box::new(Node::new(start, head_end, E::Name(helper.clone()))),
                    args,
                );
                if bindings.is_empty() {
                    Ok(call)
                } else {
                    let span = [start, self.end()];
                    bindings.push(super::lowering::statement(span, S::Expr(Node::new(span[0], span[1], call))));
                    Ok(E::Block(bindings))
                }
            }
            None => {
                let (_, rules) = args.pop().expect("direct form has a single rule list");
                Ok(rules.kind)
            }
        }
    }

    fn repeated_rows(&mut self, clauses: &[Clause], outer: &[Arg]) -> Result<Expr> {
        let start = self.start();
        let mut items = vec![];
        while self.word() != "}" {
            let row = self.start();
            let leading = clauses.iter().find(|clause| {
                matches!(clause.terms.first(), Some(Terminal::Token(t)) if t == self.word())
            });
            let clause = leading
                .or_else(|| self.delimited_row(clauses))
                .ok_or_else(|| {
                    let expected = clauses.iter().filter_map(|clause| match clause.terms.as_slice() {
                        [Terminal::Token(token), ..] => Some(format!("{token:?}")),
                        [Terminal::Capture(Capture::Expr), Terminal::Token(token), ..] => Some(format!("expression followed by {token:?}")),
                        _ => None,
                    }).collect::<Vec<_>>().join(" or ");
                    self.error(format!("expected repeated clause starting with {expected}"))
                })?;
            let projection = self.clause_projection(clause, row, row, outer.to_vec())?;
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
                    matches!(clause.terms.as_slice(), [Terminal::Capture(Capture::Expr), Terminal::Token(t), ..] if t == word)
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
        let matched = Arm(
            pat,
            stmt(invoke(success, vec![(ArgumentKind::Positional, payload)])),
            guard,
        );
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
