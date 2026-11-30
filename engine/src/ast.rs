use serde::{Deserialize, Serialize};
pub type Range = [usize; 2];
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node<T> {
    pub span: Range,
    pub kind: T,
}
impl<T> Node<T> {
    pub fn new(start: usize, end: usize, kind: T) -> Self {
        Self {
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
pub type Param = (Pat, Option<Ty>);
pub type Arg = (Option<String>, Expr);
pub type Arm = (Pat, Block);
pub type Rule = (Seq, Option<Expr>);
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Module {
    pub imports: Vec<Node<Import>>,
    pub body: Block,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Import {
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
    Record(Vec<(String, Ty)>),
    Variant(Vec<(String, Vec<Ty>)>),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum S {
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
    While(Expr, Block),
    For {
        skip: bool,
        pat: Pat,
        domain: Expr,
        body: Block,
    },
    Return(Expr),
    Break,
    Continue,
    Yield(Expr),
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
    Unwrap(Box<Expr>),
    Lambda(Vec<Param>, Block),
    If(Box<Expr>, Block, Option<Block>),
    Collect(Block),
    Match(Option<Box<Expr>>, Vec<Arm>),
    Grammar(Vec<Rule>),
    Parse {
        scan: bool,
        text: Box<Expr>,
        seq: Seq,
    },
    Query {
        op: String,
        pat: Pat,
        domain: Box<Expr>,
        filter: Option<Box<Expr>>,
        term: Option<Box<Expr>>,
    },
    Graph {
        directed: bool,
        edges: Vec<(Expr, Option<Expr>)>,
    },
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
    Comb(String, Option<String>, Seq),
}
