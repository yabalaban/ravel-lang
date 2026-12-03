//! UTF-8 byte ranges are retained on executable nodes and translated to scalar
//! coordinates only when rendering a diagnostic.
mod clauses;
mod expr;
mod lexer;
mod lowering;
mod pattern;
use crate::ast::*;
pub(crate) use clauses::{syntax_helper, Forms};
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
    Parser::new(source)?.finish_local()
}

pub(crate) struct Parser {
    tokens: Vec<Token>,
    at: usize,
    forms: Forms,
    published: Forms,
    shorthand: Vec<Option<usize>>,
    pub(crate) syntax_kernel: bool,
}
const RESERVED: &[&str] = &[
    "import",
    "from",
    "export",
    "local",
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
    "syntax",
    "concept",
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
    fn after_group(&self, open: usize) -> Option<usize> {
        let mut depth = 0;
        for i in open..self.tokens.len() {
            match self.word_at(i) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                _ => {}
            }
        }
        None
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
                if end == ">" && self.word() == ">=" {
                    // Only a type argument list can split this token. Leave the
                    // initializer at its original byte offset.
                    let [start, end] = self.token().span;
                    self.tokens[self.at] = Token {
                        kind: Kind::Symbol(">"),
                        span: [start, start + 1],
                    };
                    self.tokens.insert(
                        self.at + 1,
                        Token {
                            kind: Kind::Symbol("="),
                            span: [start + 1, end],
                        },
                    );
                }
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
    pub(crate) fn new(source: &str) -> Result<Self> {
        Ok(Self {
            tokens: lexer::lex(source)?,
            at: 0,
            forms: Forms::default(),
            published: Forms::default(),
            syntax_kernel: false,
            shorthand: Vec::new(),
        })
    }
    fn finish_local(mut self) -> Result<Module> {
        let imports = self.imports()?;
        // Resolve the shipped prelude through the same source import graph as a
        // bundle. Only this standalone entry point uses a cached dialect.
        thread_local! {
            static DIALECT: Result<Forms> = crate::shipped_syntax().map_err(|diagnostic| {
                Error::new([0, 0], format!(
                    "{}:{}: {}", diagnostic.source.path, diagnostic.source.start[0], diagnostic.message
                ))
            });
        }
        let vocabulary = DIALECT.with(Clone::clone)?;
        Ok(self.module(imports, vocabulary, Forms::default())?.0)
    }
    pub(crate) fn imports(&mut self) -> Result<Vec<Node<Import>>> {
        self.lines();
        let mut imports = vec![];
        while self.word() == "import"
            || (self.word() == "export" && self.word_at(self.at + 1) == "import")
        {
            let start = self.start();
            let exported = self.eat("export");
            self.need("import")?;
            self.need("{")?;
            let names = self.nonempty_csv("}", Self::ident)?;
            self.need("from")?;
            let path = self.string()?;
            imports.push(Node::new(
                start,
                self.end(),
                Import {
                    names,
                    path,
                    exported,
                },
            ));
            self.separator()?;
        }
        Ok(imports)
    }
    pub(crate) fn module(
        mut self,
        imports: Vec<Node<Import>>,
        forms: Forms,
        published: Forms,
    ) -> Result<(Module, Forms)> {
        self.forms = forms;
        self.published = published;
        let mut body = vec![];
        while !self.eof() {
            let start = self.start();
            let local = self.eat("local");
            let explicit = !local && self.eat("export");
            if self.word() == "syntax" {
                self.syntax_decl(!local, &mut body)?;
                self.separator()?;
                continue;
            }
            let declaration = matches!(
                self.word(),
                "let" | "var" | "type" | "concept" | "extension" | "fn"
            );
            if (local || explicit) && !declaration {
                return Err(self.error("expected a module declaration after visibility modifier"));
            }
            let mut stmt = self.statement(true)?;
            if declaration && !local {
                stmt = Node::new(start, self.end(), S::Export(Box::new(stmt)));
            }
            body.push(self.finish_statement(stmt)?);
        }
        // Some syntax forms expand directly to caller AST and have no
        // runtime helper. Their names must still count as valid imports.
        let fragments = self
            .published
            .fragments
            .keys()
            .chain(self.published.rules.keys())
            .cloned()
            .collect();
        Ok((
            Module {
                imports,
                body,
                fragments,
            },
            self.published,
        ))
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
            "concept" if top => {
                self.at += 1;
                self.concept_decl()?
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
                let mut receiver = extension;
                let mut labels = std::collections::BTreeSet::new();
                let params = self.many_csv(")", |parser| {
                    if std::mem::take(&mut receiver) {
                        let mutable = parser.eat("var");
                        let mut param = parser.param()?;
                        if mutable && !matches!(param.pattern.kind, P::Name(_)) {
                            return Err(Error::new(
                                param.pattern.span,
                                "a mutable receiver requires a name",
                            ));
                        }
                        param.mutable = mutable;
                        return Ok(param);
                    }
                    let span = parser.token().span;
                    let param = parser.decl_param()?;
                    if let Some(label) = &param.label {
                        if !labels.insert(label.clone()) {
                            return Err(Error::new(
                                span,
                                format!("duplicate argument label {label}"),
                            ));
                        }
                    }
                    Ok(param)
                })?;
                let result = if self.eat("->") {
                    Some(self.ty()?)
                } else {
                    None
                };
                self.shorthand.push(None);
                let body = self.block();
                self.shorthand.pop();
                let body = body?;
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
                let Param {
                    pattern: pat,
                    annotation: ann,
                    ..
                } = self.param()?;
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
                let (pattern, subject) = self.condition()?;
                S::While(subject, self.block()?, pattern)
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
                    target: None,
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
                let slot = Node::new(start, self.end(), E::Name(COLLECTOR.into()));
                S::Assign(slot, APPEND.into(), self.expr()?)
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
        let body = self.block_contents()?;
        self.need("}")?;
        Ok(body)
    }
    // The enclosing block or syntax invocation owns the closing brace.
    fn block_contents(&mut self) -> Result<Block> {
        self.lines();
        let mut block = vec![];
        while self.word() != "}" {
            if self.eof() {
                return Err(self.error("expected } to close block"));
            }
            let stmt = self.statement(false)?;
            block.push(self.finish_statement(stmt)?);
        }
        Ok(block)
    }
    fn body(&mut self) -> Result<Block> {
        if self.word() == "{" && !self.record_fields_ahead() && !self.explicit_closure_ahead() {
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
        Ok(Param {
            pattern: self.pattern()?,
            annotation: self.annotation()?,
            label: None,
            keyword_only: false,
            default: None,
            mutable: false,
            readonly: false,
        })
    }
    fn decl_param(&mut self) -> Result<Param> {
        if self.word() == "var" {
            return Err(self.error("var is only valid on an extension receiver"));
        }
        // A leading name followed by another name separates the label from the binding.
        let explicit = matches!(self.token().kind, Kind::Name(_))
            && matches!(
                self.tokens.get(self.at + 1).map(|t| &t.kind),
                Some(Kind::Name(_))
            );
        let label = if explicit && !self.eat("_") {
            Some(self.ident()?)
        } else {
            None
        };
        let pattern = self.pattern()?;
        let typed = self.eat(":");
        let readonly = typed && self.eat("readonly");
        let annotation = if typed { Some(self.ty()?) } else { None };
        if readonly && !matches!(annotation.as_ref().map(|t| &t.kind), Some(T::Fn(..))) {
            return Err(self.error("readonly requires a function type"));
        }
        let default = if self.eat("=") {
            Some(self.expr()?)
        } else {
            None
        };
        let mut param = Param {
            pattern,
            annotation,
            label: None,
            keyword_only: explicit && label.is_some(),
            default,
            mutable: false,
            readonly,
        };
        if explicit && !matches!(param.pattern.kind, P::Name(_)) {
            return Err(Error::new(
                param.pattern.span,
                "expected a local parameter name",
            ));
        }
        param.label = if explicit {
            label
        } else if let P::Name(name) = &param.pattern.kind {
            Some(name.clone())
        } else {
            None
        };
        Ok(param)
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
    fn concept_decl(&mut self) -> Result<S> {
        let name = self.typename()?;
        let params = if self.eat("<") {
            self.nonempty_csv(">", Self::typename)?
        } else {
            vec![]
        };
        self.need("{")?;
        self.lines();
        let mut requirements = vec![];
        while !self.eat("}") {
            let start = self.start();
            let requirement = if self.eat("type") {
                Requirement::Storage(self.ty()?)
            } else if self.word() == "self" && matches!(self.word_at(self.at + 1), "<" | "==") {
                self.at += 1;
                let operator = self.word().to_owned();
                self.at += 1;
                self.need("self")?;
                Requirement::Compare(operator)
            } else if self.word().starts_with(|c: char| c.is_ascii_uppercase()) {
                Requirement::Include(self.ty()?)
            } else {
                let method = self.value_name()?;
                self.need("(")?;
                let args = self.many_csv(")", |p| {
                    let label = if p.word_at(p.at + 1) == ":" {
                        let label = p.value_name()?;
                        p.need(":")?;
                        Some(label)
                    } else {
                        None
                    };
                    Ok((label, p.ty()?))
                })?;
                self.need("->")?;
                Requirement::Method(method, args, self.ty()?)
            };
            requirements.push(Node::new(start, self.end(), requirement));
            self.separator()?;
        }
        if requirements.is_empty() {
            return Err(self.error("a concept requires an operation"));
        }
        Ok(S::Concept(name, params, requirements))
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
        let def = if self.eat("opaque") {
            if self.eat("{") {
                TypeDef::OpaqueRecord(self.nonempty_csv("}", Self::type_field)?)
            } else {
                TypeDef::Opaque
            }
        } else if self.eat("{") {
            TypeDef::Record(self.nonempty_csv("}", Self::type_field)?)
        } else if self.eat("alias") {
            TypeDef::Alias(self.ty()?)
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
