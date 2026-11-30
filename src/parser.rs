use crate::{Diagnostic, Part, Span, Value};
use num_bigint::BigInt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Name,
    Int,
    Plus,
    Minus,
    Mul,
    Open,
    Close,
    Equal,
    Semi,
    Newline,
    Eof,
}
#[derive(Clone, Copy)]
struct Token<'a> {
    kind: Kind,
    text: &'a str,
    start: [usize; 2],
    end: [usize; 2],
}
fn diagnostic(path: &str, t: Token, code: &'static str, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        phase: "compile",
        code,
        source: Span {
            path: path.into(),
            start: t.start,
            end: t.end,
        },
        message: message.into(),
    }
}

fn tokens<'a>(path: &str, src: &'a str) -> Result<Vec<Token<'a>>, Diagnostic> {
    let mut rest = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut pos = [1, 1];
    let mut out = Vec::new();
    while let Some(ch) = rest.chars().next() {
        let start = pos;
        if rest.starts_with("//") {
            let n = rest.find(['\n', '\r']).unwrap_or(rest.len());
            pos[1] += rest[..n].chars().count();
            rest = &rest[n..];
            continue;
        }
        let (kind, n) = match ch {
            ' ' | '\t' => {
                pos[1] += 1;
                rest = &rest[1..];
                continue;
            }
            '\n' => (Kind::Newline, 1),
            '\r' if rest.starts_with("\r\n") => (Kind::Newline, 2),
            'a'..='z' | 'A'..='Z' | '_' => (
                Kind::Name,
                rest.bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count(),
            ),
            '0'..='9' => (
                Kind::Int,
                rest.bytes()
                    .take_while(|b| b.is_ascii_digit() || *b == b'_')
                    .count(),
            ),
            '+' => (Kind::Plus, 1),
            '-' => (Kind::Minus, 1),
            '*' => (Kind::Mul, 1),
            '(' => (Kind::Open, 1),
            ')' => (Kind::Close, 1),
            '=' => (Kind::Equal, 1),
            ';' => (Kind::Semi, 1),
            _ => {
                return Err(diagnostic(
                    path,
                    Token {
                        kind: Kind::Eof,
                        text: "",
                        start,
                        end: [start[0], start[1] + 1],
                    },
                    "syntax",
                    format!("unexpected character {ch:?}"),
                ))
            }
        };
        if kind == Kind::Newline {
            pos = [pos[0] + 1, 1]
        } else {
            pos[1] += n
        }
        out.push(Token {
            kind,
            text: &rest[..n],
            start,
            end: pos,
        });
        rest = &rest[n..];
    }
    out.push(Token {
        kind: Kind::Eof,
        text: "",
        start: pos,
        end: pos,
    });
    Ok(out)
}

struct Parser<'a> {
    path: &'a str,
    input: Vec<Token<'a>>,
    at: usize,
    parens: usize,
    names: BTreeMap<String, BigInt>,
}
impl<'a> Parser<'a> {
    fn peek(&self) -> Token<'a> {
        self.input[self.at]
    }
    fn error(&self, s: &str) -> Diagnostic {
        diagnostic(self.path, self.peek(), "syntax", s)
    }
    fn take(&mut self, k: Kind) -> bool {
        if self.peek().kind != k {
            return false;
        }
        self.at += 1;
        true
    }
    fn word(&mut self, s: &str) -> bool {
        if self.peek().text != s {
            return false;
        }
        self.at += 1;
        true
    }
    fn lines(&mut self) {
        while self.take(Kind::Newline) {}
    }
    fn integer(&mut self) -> Result<BigInt, Diagnostic> {
        let t = self.peek();
        if t.kind != Kind::Int || t.text.ends_with('_') || t.text.contains("__") {
            return Err(self.error("expected decimal digits with optional separators"));
        }
        self.at += 1;
        Ok(t.text
            .replace('_', "")
            .parse()
            .expect("validated decimal digits"))
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<BigInt, Diagnostic> {
        self.lines();
        if depth > 128 {
            return Err(self.error("bootstrap expression nesting limit reached"));
        }
        let t = self.peek();
        let mut value = match t.kind {
            Kind::Name => {
                self.at += 1;
                self.names.get(t.text).cloned().ok_or_else(|| {
                    diagnostic(self.path, t, "type", format!("unknown binding {}", t.text))
                })?
            }
            Kind::Int => self.integer()?,
            Kind::Minus => {
                self.at += 1;
                -self.expr(3, depth + 1)?
            }
            Kind::Open => {
                self.at += 1;
                self.parens += 1;
                let v = self.expr(0, depth + 1)?;
                if !self.take(Kind::Close) {
                    return Err(self.error("expected ')'"));
                }
                self.parens -= 1;
                v
            }
            _ => return Err(self.error("expected an integer expression")),
        };
        loop {
            if self.parens > 0 {
                self.lines()
            }
            let op = self.peek().kind;
            let priority = match op {
                Kind::Plus | Kind::Minus => 1,
                Kind::Mul => 2,
                _ => break,
            };
            if priority < min {
                break;
            }
            self.at += 1;
            let rhs = self.expr(priority + 1, depth + 1)?;
            match op {
                Kind::Plus => value += rhs,
                Kind::Minus => value -= rhs,
                _ => value *= rhs,
            }
        }
        Ok(value)
    }
}

pub(super) fn module(
    path: &str,
    src: &str,
    library: bool,
    exports: &mut BTreeMap<String, BigInt>,
) -> Result<Vec<Part>, Diagnostic> {
    let mut p = Parser {
        path,
        input: tokens(path, src)?,
        at: 0,
        parens: 0,
        names: exports.clone(),
    };
    let mut locals = BTreeSet::new();
    let mut labels = BTreeSet::new();
    let mut parts = Vec::new();
    loop {
        while p.take(Kind::Semi) || p.take(Kind::Newline) {}
        if p.peek().kind == Kind::Eof {
            break;
        }
        let export = library && p.word("export");
        if p.word("let") {
            let name = p.peek();
            let reserved="import from export type let var fn extension part return if else while for case in break continue yield collect match grammar expect true false and or not div where";
            if name.kind != Kind::Name
                || name.text.as_bytes()[0].is_ascii_uppercase()
                || name.text == "_"
                || reserved.split_whitespace().any(|w| w == name.text)
            {
                return Err(p.error("expected a value name"));
            }
            if !locals.insert(name.text) {
                return Err(p.error("duplicate binding"));
            }
            p.at += 1;
            if !p.take(Kind::Equal) {
                return Err(p.error("expected '='"));
            }
            let v = p.expr(0, 0)?;
            if export {
                exports.insert(name.text.into(), v.clone());
            }
            p.names.insert(name.text.into(), v);
        } else if !library && p.word("part") {
            let t = p.peek();
            let label = p.integer()?.to_string();
            if label == "0" || !labels.insert(label.clone()) {
                return Err(diagnostic(
                    path,
                    t,
                    "syntax",
                    "part label must be positive and unique",
                ));
            }
            if !p.take(Kind::Equal) {
                return Err(p.error("expected '='"));
            }
            parts.push(Part {
                label,
                value: Value::Int(p.expr(0, 0)?.to_string()),
            });
        } else {
            return Err(p.error("expected let or part declaration in bootstrap compiler"));
        }
        if !matches!(p.peek().kind, Kind::Newline | Kind::Semi | Kind::Eof) {
            return Err(p.error("expected end of declaration"));
        }
    }
    Ok(parts)
}
