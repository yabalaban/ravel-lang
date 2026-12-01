//! UTF-8 byte ranges are retained on executable nodes and translated to scalar
//! coordinates only when rendering a diagnostic.
mod expr;
mod lexer;
mod pattern;
use crate::ast::*;
use lexer::{Kind, Token};

#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub span: Range,
    pub message: String,
}
impl Error {
    fn new(span: Range, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
        }
    }
}
type Result<T> = std::result::Result<T, Error>;

pub fn parse(source: &str) -> Result<Module> {
    Parser {
        tokens: lexer::lex(source)?,
        at: 0,
    }
    .module()
}
struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

const RESERVED: &[&str] = &[
    "import",
    "from",
    "export",
    "type",
    "let",
    "var",
    "fn",
    "extension",
    "part",
    "return",
    "if",
    "else",
    "while",
    "for",
    "case",
    "in",
    "break",
    "continue",
    "yield",
    "collect",
    "match",
    "grammar",
    "expect",
    "true",
    "false",
    "and",
    "or",
    "not",
    "div",
    "where",
];

impl Parser {
    fn token(&self) -> &Token {
        &self.tokens[self.at]
    }
    fn word_at(&self, at: usize) -> &str {
        match self.tokens.get(at).map(|t| &t.kind) {
            Some(Kind::Name(s)) => s,
            Some(Kind::Symbol(s)) => s,
            _ => "",
        }
    }
    fn word(&self) -> &str {
        self.word_at(self.at)
    }
    fn start(&self) -> usize {
        self.token().span[0]
    }
    fn end(&self) -> usize {
        self.tokens[self.at.saturating_sub(1)].span[1]
    }
    fn error(&self, msg: impl Into<String>) -> Error {
        Error::new(self.token().span, msg)
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.word() == s {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self.error(format!("expected {s:?}")))
        }
    }
    fn lines(&mut self) {
        while self.token().kind == Kind::Newline {
            self.at += 1;
        }
    }
    fn nonline(&self, mut i: usize) -> usize {
        while self.tokens.get(i).is_some_and(|t| t.kind == Kind::Newline) {
            i += 1;
        }
        i
    }
    fn eof(&self) -> bool {
        self.token().kind == Kind::End
    }
    fn ident(&mut self) -> Result<String> {
        if let Kind::Name(name) = &self.token().kind {
            if name != "_" && !RESERVED.contains(&name.as_str()) {
                let name = name.clone();
                self.at += 1;
                return Ok(name);
            }
        }
        Err(self.error("expected an identifier"))
    }
    fn typename(&mut self) -> Result<String> {
        if !self.word().starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(self.error("expected an uppercase type or constructor name"));
        }
        self.ident()
    }
    fn value_name(&mut self) -> Result<String> {
        if self.word().starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(self.error("expected a lowercase value name"));
        }
        self.ident()
    }
    fn string(&mut self) -> Result<String> {
        match self.token().kind.clone() {
            Kind::Text(s) => {
                self.at += 1;
                Ok(s)
            }
            _ => Err(self.error("expected a text literal")),
        }
    }
    fn many_csv<U>(
        &mut self,
        end: &str,
        mut item: impl FnMut(&mut Self) -> Result<U>,
    ) -> Result<Vec<U>> {
        let mut items = vec![];
        self.lines();
        while !self.eat(end) {
            items.push(item(self)?);
            self.lines();
            if !self.eat(",") {
                self.need(end)?;
                break;
            }
            self.lines();
        }
        Ok(items)
    }
    fn nonempty_csv<U>(
        &mut self,
        end: &str,
        item: impl FnMut(&mut Self) -> Result<U>,
    ) -> Result<Vec<U>> {
        let span = self.token().span;
        let xs = self.many_csv(end, item)?;
        if xs.is_empty() {
            Err(Error::new(span, "expected at least one item"))
        } else {
            Ok(xs)
        }
    }
    fn module(mut self) -> Result<Module> {
        self.lines();
        let mut imports = vec![];
        while self.word() == "import" {
            let start = self.start();
            self.at += 1;
            self.need("{")?;
            let names = self.nonempty_csv("}", Self::ident)?;
            self.need("from")?;
            let path = self.string()?;
            imports.push(Node::new(start, self.end(), Import { names, path }));
            self.separator()?;
        }
        let mut body = vec![];
        while !self.eof() {
            let stmt = self.statement(true)?;
            body.push(self.finish_statement(stmt)?);
        }
        Ok(Module { imports, body })
    }
    fn separator(&mut self) -> Result<bool> {
        let semi = self.eat(";");
        if !semi && self.token().kind != Kind::Newline && !self.eof() && self.word() != "}" {
            return Err(self.error("expected a newline or semicolon between statements"));
        }
        self.lines();
        Ok(semi)
    }
    fn finish_statement(&mut self, mut stmt: Stmt) -> Result<Stmt> {
        if self.separator()? {
            if let S::Expr(e) = stmt.kind {
                stmt.kind = S::Discard(e);
            }
        }
        Ok(stmt)
    }
    fn statement(&mut self, top: bool) -> Result<Stmt> {
        let start = self.start();
        let kind = match self.word() {
            "import" => return Err(self.error("imports must precede all module declarations")),
            "export" if top => {
                self.at += 1;
                if !matches!(self.word(), "let" | "type" | "extension" | "fn") {
                    return Err(self.error("expected an exportable declaration"));
                }
                S::Export(Box::new(self.statement(true)?))
            }
            "type" if top => {
                self.at += 1;
                self.type_decl()?
            }
            "fn" | "extension" => {
                let extension = self.eat("extension");
                if extension && !top {
                    return Err(self.error("extensions must be declared at module scope"));
                }
                self.need("fn")?;
                let name = self.value_name()?;
                self.need("(")?;
                let params = self.many_csv(")", Self::param)?;
                let result = if self.eat("->") {
                    Some(self.ty()?)
                } else {
                    None
                };
                let body = self.block()?;
                S::Fn {
                    name,
                    params,
                    result,
                    body,
                    extension,
                }
            }
            "let" => {
                self.at += 1;
                let (pat, ann) = self.param()?;
                self.need("=")?;
                self.lines();
                S::Let(pat, ann, self.expr()?)
            }
            "var" => {
                self.at += 1;
                let name = self.value_name()?;
                let ann = self.annotation()?;
                self.need("=")?;
                self.lines();
                S::Var(name, ann, self.expr()?)
            }
            "expect" => {
                self.at += 1;
                let pat = self.pattern()?;
                self.need("=")?;
                self.lines();
                S::Expect(pat, self.expr()?)
            }
            "part" if top => {
                self.at += 1;
                let Kind::Int(label) = self.token().kind.clone() else {
                    return Err(self.error("expected a positive part label"));
                };
                self.at += 1;
                self.need("=")?;
                self.lines();
                S::Part(label, self.expr()?)
            }
            "while" => {
                self.at += 1;
                let condition = self.expression(true)?;
                S::While(condition, self.block()?)
            }
            "for" => {
                self.at += 1;
                let skip = self.eat("case");
                let pat = self.pattern()?;
                self.need("in")?;
                self.lines();
                let domain = self.expression(true)?;
                let body = self.block()?;
                S::For {
                    skip,
                    pat,
                    domain,
                    body,
                }
            }
            "break" => {
                self.at += 1;
                S::Break
            }
            "continue" => {
                self.at += 1;
                S::Continue
            }
            "return" => {
                self.at += 1;
                S::Return(self.expr()?)
            }
            "yield" => {
                self.at += 1;
                S::Yield(self.expr()?)
            }
            _ => return self.arm_statement(),
        };
        Ok(Node::new(start, self.end(), kind))
    }
    fn arm_statement(&mut self) -> Result<Stmt> {
        let start = self.start();
        let e = self.expr()?;
        let kind = if matches!(self.word(), "=" | "+=" | "-=") {
            if !is_place(&e) {
                return Err(Error::new(
                    e.span,
                    "expected an assignable name, field or subscript",
                ));
            }
            let op = self.word().to_string();
            self.at += 1;
            self.lines();
            S::Assign(e, op, self.expr()?)
        } else {
            S::Expr(e)
        };
        Ok(Node::new(start, self.end(), kind))
    }
    fn block(&mut self) -> Result<Block> {
        self.need("{")?;
        self.lines();
        let mut block = vec![];
        while !self.eat("}") {
            if self.eof() {
                return Err(self.error("expected } to close block"));
            }
            let stmt = self.statement(false)?;
            block.push(self.finish_statement(stmt)?);
        }
        Ok(block)
    }
    fn body(&mut self) -> Result<Block> {
        if self.word() == "{" && !self.record_fields_ahead() {
            self.block()
        } else {
            Ok(vec![self.arm_statement()?])
        }
    }
    fn record_fields_ahead(&self) -> bool {
        let i = self.nonline(self.at + 1);
        matches!(self.tokens.get(i).map(|t| &t.kind), Some(Kind::Name(_)))
            && self.word_at(i + 1) == ":"
    }
    fn annotation(&mut self) -> Result<Option<Ty>> {
        if self.eat(":") {
            Ok(Some(self.ty()?))
        } else {
            Ok(None)
        }
    }
    fn param(&mut self) -> Result<Param> {
        Ok((self.pattern()?, self.annotation()?))
    }
    fn type_field(&mut self) -> Result<(String, Ty)> {
        let name = self.ident()?;
        self.need(":")?;
        Ok((name, self.ty()?))
    }
    fn ty(&mut self) -> Result<Ty> {
        self.lines();
        let start = self.start();
        let kind = if self.eat("_") {
            T::Named("_".into(), vec![])
        } else if self.eat("fn") {
            self.need("(")?;
            let args = self.many_csv(")", Self::ty)?;
            self.need("->")?;
            T::Fn(args, Box::new(self.ty()?))
        } else if self.eat("{") {
            T::Record(self.nonempty_csv("}", Self::type_field)?)
        } else if self.eat("(") {
            let first = self.ty()?;
            self.need(",")?;
            let mut fields = vec![first];
            fields.extend(self.nonempty_csv(")", Self::ty)?);
            T::Tuple(fields)
        } else {
            let name = self.typename()?;
            let args = if self.eat("<") {
                self.nonempty_csv(">", Self::ty)?
            } else {
                vec![]
            };
            T::Named(name, args)
        };
        Ok(Node::new(start, self.end(), kind))
    }
    fn type_decl(&mut self) -> Result<S> {
        let name = self.typename()?;
        let params = if self.eat("<") {
            self.nonempty_csv(">", Self::typename)?
        } else {
            vec![]
        };
        self.need("=")?;
        self.lines();
        let def = if self.eat("{") {
            TypeDef::Record(self.nonempty_csv("}", Self::type_field)?)
        } else {
            let mut ctors = vec![];
            loop {
                self.lines();
                let ctor = self.typename()?;
                let payloads = if self.eat("(") {
                    self.nonempty_csv(")", Self::ty)?
                } else {
                    vec![]
                };
                ctors.push((ctor, payloads));
                let next = self.nonline(self.at);
                if self.word_at(next) != "|" {
                    break;
                }
                self.at = next + 1;
            }
            TypeDef::Variant(ctors)
        };
        Ok(S::Type(name, params, def))
    }
}

fn is_place(expr: &Expr) -> bool {
    match &expr.kind {
        E::Name(_) => true,
        E::Field(e, _) | E::Index(e, _, _) => is_place(e),
        _ => false,
    }
}
