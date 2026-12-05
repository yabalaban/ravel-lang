use super::lowering::{lower_query, Query};
use super::*;

fn precedence(op: &str) -> u8 {
    match op {
        "|>" => 1,
        "or" => 2,
        "and" => 3,
        "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" => 4,
        "??" => 5,
        ".." => 6,
        "+" | "-" => 7,
        "*" | "div" | "mod" | "%" => 8,
        _ => 0,
    }
}

impl Parser {
    pub(super) fn expr(&mut self) -> Result<Expr> {
        self.expression(false)
    }
    pub(super) fn expression(&mut self, header: bool) -> Result<Expr> {
        self.infix(1, header)
    }
    fn infix(&mut self, min: u8, header: bool) -> Result<Expr> {
        let start = self.start();
        let mut lhs = self.prefix(header)?;
        let mut comparison = false;
        let mut range = false;
        loop {
            if min == 1 && self.token().kind == Kind::Newline {
                let next = self.nonline(self.at);
                if matches!(self.word_at(next), "|>" | "??") {
                    self.at = next;
                }
            }
            let p = precedence(self.word());
            if p < min {
                break;
            }
            if p == 4 && comparison || p == 6 && range {
                return Err(self.error("use parentheses to combine comparisons or ranges"));
            }
            comparison |= p == 4;
            range |= p == 6;
            let site = self.token().span;
            let op = self.word().to_string();
            self.at += 1;
            self.lines();
            let next_min = if op == "??" { p } else { p + 1 };
            let rhs = self.infix(next_min, header)?;
            lhs = Node::new(
                start,
                self.end(),
                super::lowering::infix(site, op, lhs, rhs),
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
                if !matches!(self.word_at(next), "." | "|>" | "??") {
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
                    if self
                        .forms
                        .rules
                        .get(&name)
                        .is_some_and(|form| form.receiver)
                        && self.syntax_brace(header)
                    {
                        self.syntax_call(&name, start, Some(expr))?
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
                    let end = self.end();
                    let method = Node::new(start, end, E::Field(Box::new(expr), "unwrap".into()));
                    expr = Node {
                        generated: true,
                        span: [start, end],
                        kind: E::Call(Box::new(method), vec![]),
                    };
                    continue;
                }
                "{" if !header => {
                    let Some(lambda) = self.trailing_closure()? else { break };
                    match expr {
                        Node {
                            generated: false,
                            kind: E::Call(func, mut args),
                            ..
                        } if !matches!(&func.kind, E::Name(name) if name.starts_with("@syntax/")) => {
                            args.push((ArgumentKind::Positional, lambda));
                            E::Call(func, args)
                        }
                        _ => E::Call(Box::new(expr), vec![(ArgumentKind::Positional, lambda)]),
                    }
                }
                _ => break,
            };
            expr = Node::new(start, self.end(), kind);
        }
        Ok(expr)
    }
    fn closure_parameters(&mut self) -> Option<Vec<Param>> {
        let saved = self.at;
        let params = if self.eat("(") {
            self.many_csv(")", Self::param).ok()
        } else if matches!(self.token().kind, Kind::Name(_)) {
            self.param().ok().map(|param| vec![param])
        } else {
            None
        };
        if params.is_some() && self.eat("=>") {
            params
        } else {
            self.at = saved;
            None
        }
    }

    pub(super) fn explicit_closure_ahead(&mut self) -> bool {
        let saved = self.at;
        self.at += 1;
        self.lines();
        let explicit = self.closure_parameters().is_some();
        self.at = saved;
        explicit
    }

    fn trailing_closure(&mut self) -> Result<Option<Expr>> {
        if self.explicit_closure_ahead() {
            return self.closure().map(Some);
        }
        let Some(end) = self.after_group(self.at) else { return Ok(None) };
        if !self.tokens[self.at + 1..end].iter().any(|token| matches!(token.kind, Kind::Argument(_))) {
            return Ok(None);
        }
        // The actual parser knows which nested braces create a new closure.
        // A shorthand owned by a nested closure does not mark this suffix.
        let saved = self.at;
        let candidate = self.closure();
        if matches!(&candidate, Ok(expr) if matches!(&expr.kind, E::Lambda(params, _) if !params.is_empty())) {
            return candidate.map(Some);
        }
        self.at = saved;
        Ok(None)
    }

    fn closure(&mut self) -> Result<Expr> {
        let start = self.start();
        self.need("{")?;
        self.lines();
        let params = self.closure_parameters();
        self.shorthand.push(params.is_none().then_some(0));
        let body = self.block_contents();
        let arity = self.shorthand.pop().unwrap();
        let body = body?;
        self.need("}")?;
        let params = params.unwrap_or_else(|| {
            (0..arity.unwrap())
                .map(|i| Param {
                    pattern: Node::new(start, start + 1, P::Name(format!("@argument/{i}"))),
                    annotation: None,
                    default: None,
                    mutable: false,
                    readonly: false,
                })
                .collect()
        });
        Ok(Node::new(start, self.end(), E::Lambda(params, body)))
    }

    fn arg(&mut self) -> Result<Arg> {
        let kind = if self.eat("..") {
            ArgumentKind::Unpack
        } else if self.word_at(self.at + 1) == ":" {
            let label = self.ident()?;
            self.need(":")?;
            ArgumentKind::Named(label)
        } else {
            ArgumentKind::Positional
        };
        Ok((kind, self.expr()?))
    }
    fn atom(&mut self, header: bool) -> Result<Expr> {
        let start = self.start();
        let kind = if let Kind::Argument(index) = self.token().kind {
            let Some(Some(arity)) = self.shorthand.last_mut() else {
                return Err(
                    self.error("shorthand arguments require a closure without explicit parameters")
                );
            };
            *arity = (*arity).max(index + 1);
            self.at += 1;
            E::Name(format!("@argument/{index}"))
        } else if matches!(self.token().kind, Kind::Segment(_)) {
            let mut parts = Vec::new();
            while let Kind::Segment(prefix) = self.token().kind.clone() {
                self.at += 1;
                self.need("(")?;
                let mode = if self.word() == "debug" && self.word_at(self.at + 1) == ":" {
                    self.at += 2;
                    Output::Debug
                } else {
                    Output::Display
                };
                let expr = self.expr()?;
                self.need(")")?;
                parts.push((prefix, mode, expr));
            }
            E::Interpolate(parts, self.string()?)
        } else if let Some(lit) = self.literal() {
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
                "{" if self.record_fields_ahead()
                    || self.word_at(self.nonline(self.at + 1)) == "}" =>
                {
                    self.at += 1;
                    E::Record(None, self.many_csv("}", Self::record_field)?)
                }
                "{" => return self.closure(),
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
                    let body = self.block()?;
                    super::lowering::collect(start, self.end(), body)
                }
                _ => {
                    let name = self.ident()?;
                    if let Some(expansion) = self.head_form(&name, start, header)? {
                        expansion
                    } else if name.starts_with(|c: char| c.is_ascii_uppercase())
                        && self.word() == "{"
                        && self.record_fields_ahead()
                    {
                        self.at += 1;
                        E::Record(Some(name), self.nonempty_csv("}", Self::record_field)?)
                    } else {
                        self.name_or_query(name, header, start)?
                    }
                }
            }
        };
        Ok(Node::new(start, self.end(), kind))
    }
    /// A form declared with [expr] accepts an optional expression before the
    /// opening brace. Applying a literal arm table at the invocation site
    /// keeps its control transfers in the enclosing function and loop.
    fn head_form(&mut self, name: &str, start: usize, header: bool) -> Result<Option<E>> {
        let Some(form) = self.forms.rules.get(name) else {
            return Ok(None);
        };
        if form.receiver {
            return Ok(None);
        }
        if !form.optional_head {
            return if self.syntax_brace(header) {
                self.syntax_call(name, start, None).map(Some)
            } else {
                Ok(None)
            };
        }
        if self.word() == "{" && !self.record_fields_ahead() && !self.empty_map_subject() {
            return if self.syntax_brace(header) {
                self.syntax_call(name, start, None).map(Some)
            } else {
                Ok(None)
            };
        }
        if !self.prefix_body_ahead() {
            return Ok(None);
        }
        let saved = self.at;
        let subject = match self.expression(true) {
            Ok(subject) if self.syntax_brace(header) => subject,
            _ => {
                self.at = saved;
                return if self.syntax_brace(header) {
                    self.syntax_call(name, start, None).map(Some)
                } else {
                    Ok(None)
                };
            }
        };
        let shorthand = self.shorthand.clone();
        let projection = match self.syntax_call(name, start, None) {
            Ok(projection) => projection,
            Err(error) if self.word_at(saved) == "(" && self.tokens[saved].span[0] == start + name.len() => {
                self.at = saved;
                self.shorthand = shorthand;
                if self.after_group(saved).is_some_and(|after| self.word_at(after) == "{") {
                    return Ok(None);
                }
                return Err(error);
            }
            Err(error) => return Err(error),
        };
        Ok(Some(match projection {
            E::Match(None, arms) => E::Match(Some(Box::new(subject)), arms),
            other => {
                // The prefix appears first in source and may have effects. It
                // is evaluated exactly once, before any brace captures.
                let slot = format!("@prefix/{start}");
                let span = subject.span;
                let pattern = Node::new(span[0], span[1], P::Name(slot.clone()));
                let value = Node::new(span[0], span[1], E::Name(slot));
                let result = Node::new(start, self.end(), other);
                let apply = Node::new(
                    start,
                    self.end(),
                    E::Call(Box::new(result), vec![(ArgumentKind::Positional, value)]),
                );
                E::Block(vec![
                    super::lowering::statement(span, S::Let(pattern, None, subject)),
                    super::lowering::statement(apply.span, S::Expr(apply)),
                ])
            }
        }))
    }
    // Avoid speculative recursive parsing of nested ordinary calls to a
    // binding sharing the form's name (e.g. choose(choose(choose(x)))).
    fn prefix_body_ahead(&self) -> bool {
        let mut pos = self.at;
        while let Some(token) = self.tokens.get(pos) {
            match self.word_at(pos) {
                "{" => return true,
                "(" | "[" => {
                    let Some(next) = self.after_group(pos) else {
                        return false;
                    };
                    pos = next;
                }
                "," | ";" | "}" | ")" | "]" => return false,
                _ if token.kind == Kind::End => return false,
                _ if token.kind == Kind::Newline => {
                    let previous = self.word_at(pos.saturating_sub(1));
                    let next = self.nonline(pos);
                    if precedence(previous) == 0
                        && !matches!(previous, "not" | "=>")
                        && !matches!(self.word_at(next), "." | "|>" | "??")
                    {
                        return false;
                    }
                    pos = next;
                }
                _ => pos += 1,
            }
        }
        false
    }
    fn syntax_brace(&self, header: bool) -> bool {
        if self.word() != "{" {
            return false;
        }
        if !header {
            return true;
        }
        // In a control header the last brace opens the body, even when the
        // value before it has the same name as a visible syntax declaration.
        self.after_group(self.at).is_some_and(|after| {
            let word = self.word_at(after);
            matches!(word, "{" | "(" | "[" | "." | "!")
                || precedence(word) > 0
                || matches!(self.word_at(self.nonline(after)), "." | "|>" | "??")
        })
    }
    pub(super) fn condition(&mut self) -> Result<(Option<Pat>, Expr)> {
        let pattern = if self.eat("case") {
            let pattern = self.pattern()?;
            self.need("=")?;
            self.lines();
            Some(pattern)
        } else {
            None
        };
        Ok((pattern, self.expression(true)?))
    }
    fn if_expr(&mut self) -> Result<E> {
        let (pattern, condition) = self.condition()?;
        let mut yes = self.block()?;
        let next = self.nonline(self.at);
        let no = if self.word_at(next) == "else" {
            self.at = next + 1;
            self.lines();
            if self.word() == "if" {
                let start = self.start();
                self.at += 1;
                let kind = self.if_expr()?;
                let expr = Node::new(start, self.end(), kind);
                Some(vec![Stmt::new(start, self.end(), S::Expr(expr))])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        if let Some(pat) = pattern {
            let [start, end] = pat.span;
            // A conditional without else discards the selected branch value.
            if no.is_none() {
                yes.push(super::lowering::statement(
                    pat.span,
                    S::Expr(Node::new(start, end, E::Lit(Lit::Unit))),
                ));
            }
            let otherwise = Node::new(start, end, P::Wildcard);
            Ok(E::Match(
                Some(Box::new(condition)),
                vec![
                    Arm(pat, yes, None),
                    Arm(otherwise, no.unwrap_or_default(), None),
                ],
            ))
        } else {
            Ok(E::If(Box::new(condition), yes, no))
        }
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
    pub(super) fn arm_head(&mut self) -> Result<(Pat, Option<Expr>)> {
        let pat = self.pattern()?;
        let guard = if self.eat("where") {
            self.lines();
            // The top-level arrow belongs to the arm, including after a bare
            // boolean name. Parenthesized expressions use the full parser.
            Some(self.infix(1, false)?)
        } else {
            None
        };
        self.need("=>")?;
        self.lines();
        Ok((pat, guard))
    }
    pub(super) fn capture_arm_list(&mut self) -> Result<Expr> {
        let start = self.start();
        let mut arms = vec![];
        if self.word() == "}" {
            return Err(self.error("expected at least one match arm"));
        }
        while self.word() != "}" {
            let (pat, guard) = self.arm_head()?;
            let body = self.body()?;
            self.lines();
            self.need(";")?;
            self.lines();
            arms.push(Arm(pat, body, guard));
        }
        Ok(Node::new(start, self.end(), E::Match(None, arms)))
    }
    fn name_or_query(&mut self, name: String, header: bool, start: usize) -> Result<E> {
        let saved = self.at;
        if matches!(name.as_str(), "any" | "all" | "count") {
            if let Ok(pat) = self.pattern() {
                if self.eat("in") {
                    self.lines();
                    let domain = self.expr()?;
                    self.need("where")?;
                    let filter = self.expression(header)?;
                    let op = match name.as_str() {
                        "any" => Query::Any,
                        "all" => Query::All,
                        _ => Query::Count,
                    };
                    return Ok(lower_query(
                        start,
                        self.end(),
                        op,
                        pat,
                        domain,
                        Some(filter),
                    ));
                }
            }
        } else if let Some(delimiter) = (name == "sum").then(|| self.sum_query_ahead()).flatten() {
            let term = self.expr_before(delimiter)?;
            self.need("for")?;
            let pat = self.pattern()?;
            self.need("in")?;
            self.lines();
            let domain = self.expression(header)?;
            let filter = if self.eat("where") {
                Some(self.expression(header)?)
            } else {
                None
            };
            return Ok(lower_query(
                start,
                self.end(),
                Query::Sum(term),
                pat,
                domain,
                filter,
            ));
        }
        self.at = saved;
        Ok(E::Name(name))
    }
    fn sum_query_ahead(&self) -> Option<usize> {
        // The query introducer is contextual: sum(xs), .map(sum), and an
        // ordinary binding named sum must survive without a special token.
        let mut nesting = 0;
        for i in self.at..self.tokens.len() {
            let token = &self.tokens[i];
            match &token.kind {
                Kind::Name(s) if nesting == 0 && s == "for" => return Some(i),
                Kind::Symbol("(" | "[" | "{") => nesting += 1,
                Kind::Symbol(")" | "]" | "}") if nesting > 0 => nesting -= 1,
                Kind::Newline if nesting == 0 => {
                    let prev = self.tokens[..i]
                        .iter()
                        .rposition(|t| t.kind != Kind::Newline);
                    if prev.is_some_and(|i| precedence(self.word_at(i)) > 0)
                        || matches!(self.word_at(self.nonline(i)), "." | "|>" | "??")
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
        None
    }
}
