use super::*;

fn precedence(op: &str) -> u8 {
    match op {
        "or" => 1,
        "and" => 2,
        "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" => 3,
        ".." => 4,
        "+" | "-" => 5,
        "*" | "div" | "%" => 6,
        _ => 0,
    }
}

impl Parser {
    pub(super) fn expr(&mut self) -> Result<Expr> {
        self.expression(false)
    }
    pub(super) fn expression(&mut self, header: bool) -> Result<Expr> {
        let start = self.start();
        // A parenthesized parameter list and a grouped expression share a prefix.
        // Test the parameter form without committing unless its arrow follows.
        let params =
            if matches!(self.token().kind, Kind::Name(_)) && self.word_at(self.at + 1) == "=>" {
                Some(vec![(self.pattern()?, None)])
            } else if self.word() == "(" {
                let saved = self.at;
                self.at += 1;
                match self.many_csv(")", Self::param) {
                    Ok(ps) if self.word() == "=>" => Some(ps),
                    _ => {
                        self.at = saved;
                        None
                    }
                }
            } else {
                None
            };
        if let Some(params) = params {
            self.need("=>")?;
            self.lines();
            let body = if self.word() == "{" && !self.record_fields_ahead() {
                self.block()?
            } else {
                let e = self.expression(header)?;
                vec![Node::new(e.span[0], e.span[1], S::Expr(e))]
            };
            return Ok(Node::new(start, self.end(), E::Lambda(params, body)));
        }
        self.infix(1, header)
    }
    fn infix(&mut self, min: u8, header: bool) -> Result<Expr> {
        let mut lhs = self.prefix(header)?;
        let mut comparison = false;
        let mut range = false;
        loop {
            let p = precedence(self.word());
            if p < min {
                break;
            }
            if p == 3 && comparison || p == 4 && range {
                return Err(self.error("use parentheses to combine comparisons or ranges"));
            }
            comparison |= p == 3;
            range |= p == 4;
            let op = self.word().to_string();
            self.at += 1;
            self.lines();
            let rhs = self.infix(p + 1, header)?;
            lhs = Node::new(
                lhs.span[0],
                rhs.span[1],
                E::Binary(op, Box::new(lhs), Box::new(rhs)),
            );
        }
        Ok(lhs)
    }
    fn prefix(&mut self, header: bool) -> Result<Expr> {
        let start = self.start();
        if matches!(self.word(), "not" | "-") {
            let op = self.word().to_string();
            self.at += 1;
            self.lines();
            let e = self.prefix(header)?;
            return Ok(Node::new(start, self.end(), E::Unary(op, Box::new(e))));
        }
        let mut expr = self.atom(header)?;
        loop {
            if self.token().kind == Kind::Newline {
                let next = self.nonline(self.at);
                if self.word_at(next) != "." {
                    break;
                }
                self.at = next;
            }
            let kind = match self.word() {
                "(" => {
                    self.at += 1;
                    let args = self.many_csv(")", Self::arg)?;
                    E::Call(Box::new(expr), args)
                }
                "." => {
                    self.at += 1;
                    self.lines();
                    let name = self.ident()?;
                    if matches!(name.as_str(), "parse" | "scan") && self.eat("{") {
                        let seq = self.seq()?;
                        self.need("}")?;
                        E::Parse {
                            scan: name == "scan",
                            text: Box::new(expr),
                            seq,
                        }
                    } else {
                        E::Field(Box::new(expr), name)
                    }
                }
                "[" => {
                    self.at += 1;
                    let index = self.expr()?;
                    let default = if self.eat(",") {
                        self.need("default")?;
                        self.need(":")?;
                        Some(Box::new(self.expr()?))
                    } else {
                        None
                    };
                    self.need("]")?;
                    E::Index(Box::new(expr), Box::new(index), default)
                }
                "!" => {
                    self.at += 1;
                    E::Unwrap(Box::new(expr))
                }
                "{" if !header => {
                    let saved = self.at;
                    let open = self.start();
                    self.at += 1;
                    self.lines();
                    let param = match self.param() {
                        Ok(p) if self.eat("=>") => p,
                        _ => {
                            self.at = saved;
                            break;
                        }
                    };
                    self.lines();
                    let body = self.expr()?;
                    let stmt = Node::new(body.span[0], body.span[1], S::Expr(body));
                    self.lines();
                    self.need("}")?;
                    let lambda = Node::new(open, self.end(), E::Lambda(vec![param], vec![stmt]));
                    match expr {
                        Node {
                            kind: E::Call(func, mut args),
                            ..
                        } => {
                            args.push((None, lambda));
                            E::Call(func, args)
                        }
                        _ => E::Call(Box::new(expr), vec![(None, lambda)]),
                    }
                }
                _ => break,
            };
            expr = Node::new(start, self.end(), kind);
        }
        Ok(expr)
    }
    fn arg(&mut self) -> Result<Arg> {
        let label = if self.word_at(self.at + 1) == ":" {
            let s = self.ident()?;
            self.need(":")?;
            Some(s)
        } else {
            None
        };
        Ok((label, self.expr()?))
    }
    fn atom(&mut self, header: bool) -> Result<Expr> {
        let start = self.start();
        let kind = if let Some(lit) = self.literal() {
            E::Lit(lit)
        } else {
            match self.word() {
                "(" => {
                    self.at += 1;
                    if self.eat(")") {
                        E::Lit(Lit::Unit)
                    } else {
                        let first = self.expr()?;
                        if self.eat(",") {
                            let mut xs = vec![first];
                            xs.extend(self.nonempty_csv(")", Self::expr)?);
                            E::Tuple(xs)
                        } else {
                            self.need(")")?;
                            return Ok(first);
                        }
                    }
                }
                "[" => {
                    self.at += 1;
                    E::List(self.many_csv("]", Self::expr)?)
                }
                "{" => {
                    self.at += 1;
                    E::Record(None, self.many_csv("}", Self::record_field)?)
                }
                "#" => {
                    self.at += 1;
                    if self.end() != self.start() {
                        return Err(self.error("expected #resource"));
                    }
                    self.need("resource")?;
                    self.need("(")?;
                    let path = self.string()?;
                    self.need(")")?;
                    E::Resource(path)
                }
                "if" => {
                    self.at += 1;
                    self.if_expr()?
                }
                "collect" => {
                    self.at += 1;
                    E::Collect(self.block()?)
                }
                "match" => {
                    self.at += 1;
                    self.match_expr()?
                }
                "grammar" => {
                    self.at += 1;
                    self.grammar()?
                }
                "graph" | "digraph" if self.word_at(self.at + 1) == "{" => {
                    let directed = self.word() == "digraph";
                    self.at += 1;
                    self.graph(directed)?
                }
                _ => {
                    let name = self.ident()?;
                    if name.starts_with(|c: char| c.is_ascii_uppercase())
                        && self.word() == "{"
                        && self.record_fields_ahead()
                    {
                        self.at += 1;
                        E::Record(Some(name), self.nonempty_csv("}", Self::record_field)?)
                    } else {
                        self.name_or_query(name, header)?
                    }
                }
            }
        };
        Ok(Node::new(start, self.end(), kind))
    }
    fn if_expr(&mut self) -> Result<E> {
        let condition = self.expression(true)?;
        let yes = self.block()?;
        let next = self.nonline(self.at);
        let no = if self.word_at(next) == "else" {
            self.at = next + 1;
            self.lines();
            if self.word() == "if" {
                let start = self.start();
                self.at += 1;
                let kind = self.if_expr()?;
                let expr = Node::new(start, self.end(), kind);
                Some(vec![Node::new(start, self.end(), S::Expr(expr))])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        Ok(E::If(Box::new(condition), yes, no))
    }
    fn record_field(&mut self) -> Result<(String, Expr)> {
        let name = self.ident()?;
        self.need(":")?;
        self.lines();
        Ok((name, self.expr()?))
    }
    fn empty_map_subject(&self) -> bool {
        let close = self.nonline(self.at + 1);
        self.word_at(close) == "}" && self.word_at(close + 1) == "{"
    }
    fn match_expr(&mut self) -> Result<E> {
        let subject =
            if self.word() == "{" && !self.record_fields_ahead() && !self.empty_map_subject() {
                None
            } else {
                Some(Box::new(self.expression(true)?))
            };
        self.need("{")?;
        self.lines();
        let mut arms = vec![];
        if self.word() == "}" {
            return Err(self.error("expected at least one match arm"));
        }
        while !self.eat("}") {
            let pat = self.pattern()?;
            self.need("=>")?;
            self.lines();
            let body = self.body()?;
            self.lines();
            self.need(";")?;
            self.lines();
            arms.push((pat, body));
        }
        Ok(E::Match(subject, arms))
    }
    fn graph(&mut self, directed: bool) -> Result<E> {
        self.need("{")?;
        self.lines();
        let mut edges = vec![];
        while !self.eat("}") {
            let from = self.expr()?;
            let to = if self.eat(if directed { "->" } else { "--" }) {
                self.lines();
                Some(self.expr()?)
            } else {
                None
            };
            self.lines();
            self.need(";")?;
            self.lines();
            edges.push((from, to));
        }
        Ok(E::Graph { directed, edges })
    }
    fn name_or_query(&mut self, name: String, header: bool) -> Result<E> {
        let saved = self.at;
        if matches!(name.as_str(), "any" | "all" | "count") {
            if let Ok(pat) = self.pattern() {
                if self.eat("in") {
                    self.lines();
                    let domain = self.expr()?;
                    self.need("where")?;
                    let filter = self.expression(header)?;
                    return Ok(E::Query {
                        op: name,
                        pat,
                        domain: Box::new(domain),
                        filter: Some(Box::new(filter)),
                        term: None,
                    });
                }
            }
        } else if name == "sum" && self.sum_query_ahead() {
            let term = self.expr()?;
            self.need("for")?;
            let pat = self.pattern()?;
            self.need("in")?;
            self.lines();
            let domain = self.expression(header)?;
            let filter = if self.eat("where") {
                Some(Box::new(self.expression(header)?))
            } else {
                None
            };
            return Ok(E::Query {
                op: name,
                pat,
                domain: Box::new(domain),
                filter,
                term: Some(Box::new(term)),
            });
        }
        self.at = saved;
        Ok(E::Name(name))
    }
    fn sum_query_ahead(&self) -> bool {
        // The query introducer is contextual: sum(xs), .map(sum), and an
        // ordinary binding named sum must survive without a special token.
        let mut nesting = 0;
        for i in self.at..self.tokens.len() {
            let token = &self.tokens[i];
            match &token.kind {
                Kind::Name(s) if nesting == 0 && s == "for" => return true,
                Kind::Symbol("(" | "[" | "{") => nesting += 1,
                Kind::Symbol(")" | "]" | "}") if nesting > 0 => nesting -= 1,
                Kind::Newline if nesting == 0 => {
                    let prev = self.tokens[..i]
                        .iter()
                        .rposition(|t| t.kind != Kind::Newline);
                    if prev.is_some_and(|i| precedence(self.word_at(i)) > 0)
                        || self.word_at(self.nonline(i)) == "."
                    {
                        continue;
                    }
                    break;
                }
                Kind::End | Kind::Symbol(")" | "]" | "}" | "," | ";" | "=>") if nesting == 0 => {
                    break
                }
                _ => {}
            }
        }
        false
    }
}
