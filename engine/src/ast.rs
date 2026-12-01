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
pub type Stmt = Node<S>;
pub type Ty = Node<T>;
pub type Term = Node<G>;
pub type Seq = Vec<Term>;
pub type Block = Vec<Stmt>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Param {
    pub pattern: Pat,
    pub annotation: Option<Ty>,
    pub label: Option<String>,
    #[serde(default)]
    pub readonly: bool,
}
pub type Arg = (Option<String>, Expr);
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
    Constraint(String, Vec<String>, Vec<Node<Requirement>>),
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
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum E {
    Lit(Lit),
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
