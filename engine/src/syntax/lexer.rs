use super::{Error, Result};
use crate::ast::Range;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    Name(String),
    Int(String),
    Argument(usize),
    Text(String),
    Segment(String),
    Char(char),
    Symbol(&'static str),
    Newline,
    End,
}

#[derive(Clone, Debug)]
pub(super) struct Token {
    pub kind: Kind,
    pub span: Range,
}

const SYMBOLS: &[&str] = &[
    "|>", "??", "=>", "->", "--", "..", "+=", "-=", "==", "!=", "<=", ">=", "+", "-", "*", "%",
    "<", ">", "=", "(", ")", "{", "}", "[", "]", ".", ",", ":", ";", "!", "|", "#",
];

pub(super) fn lex(source: &str) -> Result<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut pos = if source.starts_with('\u{feff}') { 3 } else { 0 };
    let mut delimiters = Vec::new();
    let mut resume_text = false;
    while pos < source.len() {
        let start = pos;
        let c = if std::mem::take(&mut resume_text) {
            '"'
        } else {
            next(source, &mut pos).unwrap()
        };
        let kind = match c {
            ' ' | '\t' => continue,
            '\r' | '\n' => {
                if c == '\r' {
                    if !source[pos..].starts_with('\n') {
                        return Err(Error::new([start, pos], "expected CRLF or LF"));
                    }
                    pos += 1;
                }
                if matches!(delimiters.last(), Some('(' | '[' | '\\')) {
                    continue;
                }
                Kind::Newline
            }
            '/' if source[pos..].starts_with('/') => {
                pos += source[pos..]
                    .find(['\r', '\n'])
                    .unwrap_or(source.len() - pos);
                continue;
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                while let Some(b) = source.as_bytes().get(pos) {
                    if !b.is_ascii_alphanumeric() && *b != b'_' {
                        break;
                    }
                    pos += 1;
                }
                Kind::Name(source[start..pos].to_owned())
            }
            '$' => {
                while source.as_bytes().get(pos).is_some_and(u8::is_ascii_digit) {
                    pos += 1;
                }
                let digits = &source[start + 1..pos];
                if digits.len() > 1 && digits.starts_with('0') {
                    return Err(Error::new(
                        [start, pos],
                        "closure argument must use canonical digits",
                    ));
                }
                let index: u16 = digits.parse().map_err(|_| {
                    Error::new(
                        [start, pos],
                        "expected a closure argument index from 0 to 65535",
                    )
                })?;
                Kind::Argument(usize::from(index))
            }
            '0'..='9' => {
                while let Some(b) = source.as_bytes().get(pos) {
                    if !b.is_ascii_digit() && *b != b'_' {
                        break;
                    }
                    pos += 1;
                }
                let raw = &source[start..pos];
                if raw.ends_with('_') || raw.contains("__") {
                    return Err(Error::new(
                        [start, pos],
                        "underscores must separate decimal digits",
                    ));
                }
                let digits = raw.replace('_', "");
                let digits = digits.trim_start_matches('0');
                Kind::Int(if digits.is_empty() {
                    "0".into()
                } else {
                    digits.into()
                })
            }
            '\'' | '"' => {
                let (value, segment) = quoted(source, &mut pos, start, c)?;
                if segment {
                    tokens.push(Token {
                        kind: Kind::Segment(value),
                        span: [start, pos - 2],
                    });
                    // Use a distinct opening delimiter so nested calls, strings
                    // and closures use the normal expression lexer and spans.
                    delimiters.push('\\');
                    tokens.push(Token {
                        kind: Kind::Symbol("("),
                        span: [pos - 2, pos],
                    });
                    continue;
                } else if c == '"' {
                    Kind::Text(value)
                } else {
                    let mut scalars = value.chars();
                    match (scalars.next(), scalars.next()) {
                        (Some(ch), None) => Kind::Char(ch),
                        _ => return Err(Error::new([start, pos], "expected one Unicode scalar")),
                    }
                }
            }
            _ => {
                let op = SYMBOLS
                    .iter()
                    .find(|op| source[start..].starts_with(**op))
                    .ok_or_else(|| {
                        Error::new([start, pos], format!("unexpected character {c:?}"))
                    })?;
                pos = start + op.len();
                match *op {
                    "(" | "[" | "{" => delimiters.push(c),
                    ")" | "]" | "}" => {
                        if delimiters.pop() == Some('\\') {
                            if c != ')' {
                                return Err(Error::new(
                                    [start, pos],
                                    "expected ')' in interpolation",
                                ));
                            }
                            resume_text = true;
                        }
                    }
                    _ => {}
                }
                Kind::Symbol(op)
            }
        };
        tokens.push(Token {
            kind,
            span: [start, pos],
        });
    }
    if resume_text || delimiters.contains(&'\\') {
        return Err(Error::new(
            [pos, pos],
            "unterminated interpolation or string",
        ));
    }
    tokens.push(Token {
        kind: Kind::End,
        span: [pos, pos],
    });
    Ok(tokens)
}

fn quoted(source: &str, pos: &mut usize, start: usize, quote: char) -> Result<(String, bool)> {
    let mut value = String::new();
    while *pos < source.len() {
        let current = *pos;
        let c = next(source, pos).unwrap();
        if c == quote {
            return Ok((value, false));
        }
        if matches!(c, '\r' | '\n') {
            return Err(Error::new([current, *pos], "newline in literal"));
        }
        if c != '\\' {
            value.push(c);
            continue;
        }
        let escaped = match next(source, pos) {
            Some('(') if quote == '"' => return Ok((value, true)),
            Some(c) if c == quote => quote,
            Some('\\') => '\\',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some('u') if source[*pos..].starts_with('{') => {
                *pos += 1;
                let digits = *pos;
                while source
                    .as_bytes()
                    .get(*pos)
                    .is_some_and(u8::is_ascii_hexdigit)
                {
                    *pos += 1;
                }
                let hex = &source[digits..*pos];
                if hex.is_empty() || hex.len() > 6 || !source[*pos..].starts_with('}') {
                    return Err(Error::new([current, *pos], "invalid Unicode escape"));
                }
                *pos += 1;
                let n = u32::from_str_radix(hex, 16).unwrap();
                char::from_u32(n)
                    .ok_or_else(|| Error::new([current, *pos], "escape is not a Unicode scalar"))?
            }
            _ => return Err(Error::new([current, *pos], "invalid escape sequence")),
        };
        value.push(escaped);
    }
    Err(Error::new([start, *pos], "unterminated literal"))
}

fn next(source: &str, pos: &mut usize) -> Option<char> {
    let c = source[*pos..].chars().next()?;
    *pos += c.len_utf8();
    Some(c)
}
