use serde::{Deserialize, Serialize};
pub type Range = [usize; 2];
pub(crate) const COLLECTOR: &str = "@collector";
pub(crate) const APPEND: &str = "@append";
pub(crate) const UPDATE: &str = "@update";
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node<T> {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub generated: bool,
    pub span: Range,
    pub kind: T,
}
impl<T> Node<T> {
    pub fn new(start: usize, end: usize, kind: T) -> Self {
        Self {
            generated: false,
            span: [start, end],
            kind,
        }
    }
}
pub type Expr = Node<E>;
pub type Pat = Node<P>;
// Deferred declarations are checked through a clone. Share the elaboration of
// each return site with the executable statement, including generated sites.
pub(crate) type SomeReturn = std::sync::Arc<std::sync::OnceLock<String>>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stmt {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub generated: bool,
    pub span: Range,
    pub kind: S,
    #[serde(
        default,
        skip_serializing_if = "some_return::absent",
        with = "some_return"
    )]
    pub(crate) some_return: SomeReturn,
}
mod some_return {
    use super::*;
    pub(super) fn absent(site: &SomeReturn) -> bool {
        site.get().is_none()
    }
    pub(super) fn serialize<S: serde::Serializer>(
        site: &SomeReturn,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        site.get().serialize(s)
    }
    pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<SomeReturn, D::Error> {
        Ok(std::sync::Arc::new(std::sync::OnceLock::from(
            String::deserialize(d)?,
        )))
    }
}
impl Stmt {
    pub fn new(start: usize, end: usize, kind: S) -> Self {
        Self {
            generated: false,
            span: [start, end],
            kind,
            some_return: Default::default(),
        }
    }
    pub(crate) fn unexported(&self) -> &Self {
        match &self.kind {
            S::Export(statement) => statement,
            _ => self,
        }
    }
}

impl Pat {
    // A named match or grammar computes a new value even when its subject is a
    // literal. Only bindings beneath that application inherit the value restriction.
    pub(crate) fn visit_bindings(&self, computed: bool, visit: &mut impl FnMut(&str, bool)) {
        let computed = computed
            || matches!(&self.kind, P::Apply(name, _) if !name.as_bytes().first().is_some_and(u8::is_ascii_uppercase));
        match &self.kind {
            P::Name(n) => visit(n, computed),
            P::Record(ns) => {
                for n in ns {
                    visit(n, computed);
                }
            }
            P::Tuple(ps) | P::Apply(_, ps) => {
                for p in ps {
                    p.visit_bindings(computed, visit);
                }
            }
            P::List(ps, tail) => {
                for p in ps {
                    p.visit_bindings(computed, visit);
                }
                if let Some(p) = tail {
                    p.visit_bindings(computed, visit);
                }
            }
            P::Wildcard | P::Lit(_) => {}
        }
    }
}
pub type Ty = Node<T>;
pub type Term = Node<G>;
pub type Seq = Vec<Term>;
pub type Block = Vec<Stmt>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Param {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mutable: bool,
    pub pattern: Pat,
    pub annotation: Option<Ty>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Expr>,
    #[serde(default)]
    pub readonly: bool,
}

impl Param {
    pub(crate) fn name(&self) -> Option<&str> {
        match &self.pattern.kind {
            P::Name(name) => Some(name),
            _ => None,
        }
    }
}

pub type Arg = (ArgumentKind, Expr);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ArgumentKind {
    Positional,
    Named(String),
    Unpack,
}

impl ArgumentKind {
    pub(crate) fn label(&self) -> Option<&str> {
        match self {
            Self::Named(name) => Some(name),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Arm(
    pub Pat,
    pub Block,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub Option<Expr>,
);
pub type Rule = (Seq, Option<Expr>);
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Module {
    // Parse-time exports for checking selective imports; absent from checked images.
    #[serde(skip)]
    pub(crate) fragments: std::collections::BTreeSet<String>,
    pub imports: Vec<Node<Import>>,
    pub body: Block,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Import {
    #[serde(default)]
    pub exported: bool,
    pub names: Vec<String>,
    pub path: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum T {
    Named(String, Vec<Ty>),
    Record(Vec<(String, Ty)>),
    Tuple(Vec<Ty>),
    Fn(Vec<Ty>, Box<Ty>),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TypeDef {
    Alias(Ty),
    Opaque,
    OpaqueRecord(Vec<(String, Ty)>),
    Record(Vec<(String, Ty)>),
    Variant(Vec<(String, Vec<Ty>)>),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Requirement {
    Compare(String),
    Storage(Ty),
    Method(String, Vec<(Option<String>, Ty)>, Ty),
    Include(Ty),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum S {
    Concept(String, Vec<String>, Vec<Node<Requirement>>),
    Export(Box<Stmt>),
    Type(String, Vec<String>, TypeDef),
    Fn {
        name: String,
        params: Vec<Param>,
        result: Option<Ty>,
        body: Block,
        extension: bool,
    },
    Let(Pat, Option<Ty>, Expr),
    Var(String, Option<Ty>, Expr),
    Expect(Pat, Expr),
    Part(String, Expr),
    Assign(Expr, String, Expr),
    Expr(Expr),
    Discard(Expr),
    While(
        Expr,
        Block,
        #[serde(default, skip_serializing_if = "Option::is_none")] Option<Pat>,
    ),
    For {
        #[serde(default)]
        target: Option<usize>,
        skip: bool,
        pat: Pat,
        domain: Expr,
        body: Block,
    },
    Return(Expr),
    Break,
    Continue,
    Leave(usize),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Lit {
    Unit,
    Bool(bool),
    Int(String),
    Char(char),
    Text(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Output {
    Encode,
    Display,
    Debug,
}
impl Output {
    pub(crate) fn for_method(name: &str) -> Option<Self> {
        [Self::Encode, Self::Display, Self::Debug]
            .into_iter()
            .find(|mode| mode.method() == name)
    }
    pub(crate) fn method(self) -> &'static str {
        match self {
            Self::Encode => "encode",
            Self::Display => "display",
            Self::Debug => "debug",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum E {
    Lit(Lit),
    Interpolate(Vec<(String, Output, Expr)>, String),
    Name(String),
    Tuple(Vec<Expr>),
    List(Vec<Expr>),
    Record(Option<String>, Vec<(String, Expr)>),
    Resource(String),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Arg>),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>, Option<Box<Expr>>),
    Lambda(Vec<Param>, Block),
    If(Box<Expr>, Block, Option<Block>),
    Block(Block),
    Match(Option<Box<Expr>>, Vec<Arm>),
    Grammar(Vec<Rule>),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum P {
    Wildcard,
    Name(String),
    Lit(Lit),
    Tuple(Vec<Pat>),
    Record(Vec<String>),
    List(Vec<Pat>, Option<Box<Pat>>),
    Apply(String, Vec<Pat>),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum G {
    Literal(String),
    Name(String),
    Group(Seq),
    Bind(String, Box<Term>),
    Expression(Box<Expr>),
}
