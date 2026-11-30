//! Text recognition uses byte cursors at scalar boundaries. A mismatch may select
//! another rule. Evaluation errors and invalid grammars always abort recognition.
use crate::ast::{Range, Seq, Term, G};
use crate::eval::{Context, Env, EvalResult, FrozenGrammar, Signal, TextOrigin, Value};
use crate::DataSpan;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

#[derive(Debug)]
struct Mismatch {
    range: Range,
    expected: BTreeSet<String>,
}

impl Mismatch {
    fn new(start: usize, end: usize, expected: impl Into<String>) -> Self {
        Self {
            range: [start, end],
            expected: [expected.into()].into(),
        }
    }

    fn merge(&mut self, other: Self) {
        match other.range[0].cmp(&self.range[0]) {
            std::cmp::Ordering::Greater => *self = other,
            std::cmp::Ordering::Equal => {
                self.range[1] = self.range[1].max(other.range[1]);
                self.expected.extend(other.expected);
            }
            std::cmp::Ordering::Less => {}
        }
    }
}

enum Rejection {
    Mismatch(Mismatch),
    Fatal(Signal),
}

type Recognition<T> = Result<T, Rejection>;

// Punctuation has no capture, distinct from a grammar that returns Unit.
struct Captures {
    positional: Vec<Value>,
    named: BTreeMap<String, Value>,
}

impl Captures {
    fn value(self) -> Option<Value> {
        if !self.named.is_empty() {
            return Some(Value::Record(None, self.named));
        }
        let mut values = self.positional;
        match values.len() {
            0 => None,
            1 => values.pop(),
            _ => Some(Value::Tuple(values)),
        }
    }
}

struct Region {
    body_end: usize,
    next: usize,
}

// All line-based combinators share one definition of LF, CRLF and bare CR.
fn line_at(text: &str, start: usize, limit: usize) -> Option<Region> {
    if start == limit {
        return None;
    }
    let line = &text[start..limit];
    if let Some(n) = line.find('\n') {
        let end = start + n;
        let crlf = line[..n].ends_with('\r');
        Some(Region {
            body_end: end - usize::from(crlf),
            next: end + 1,
        })
    } else {
        Some(Region {
            body_end: limit,
            next: limit,
        })
    }
}

fn section_at(text: &str, mut pos: usize, limit: usize) -> (usize, Option<Region>) {
    while let Some(line) = line_at(text, pos, limit) {
        if line.body_end == pos {
            pos = line.next;
            continue;
        }

        let start = pos;
        let mut body_end = line.body_end;
        pos = line.next;
        while let Some(line) = line_at(text, pos, limit) {
            if line.body_end == pos {
                break;
            }
            body_end = line.body_end;
            pos = line.next;
        }
        while let Some(line) = line_at(text, pos, limit) {
            if line.body_end != pos {
                break;
            }
            pos = line.next;
        }
        return (
            start,
            Some(Region {
                body_end,
                next: pos,
            }),
        );
    }
    (pos, None)
}

struct Machine<'a, 'program> {
    ctx: &'a mut Context<'program>,
    text: &'a str,
    origin: Option<&'a TextOrigin>,
    active: HashSet<(usize, usize, usize, bool)>,
}

impl Machine<'_, '_> {
    fn next(&self, start: usize, limit: usize) -> usize {
        start
            + self.text[start..limit]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }

    fn mismatch(&self, start: usize, limit: usize, expected: impl Into<String>) -> Rejection {
        Rejection::Mismatch(Mismatch::new(start, self.next(start, limit), expected))
    }

    fn fault(&self, site: Range, message: impl Into<String>) -> Rejection {
        Rejection::Fatal(self.ctx.error(site, "grammar", message).into())
    }

    fn literal(&self, literal: &str, start: usize, limit: usize) -> Recognition<usize> {
        let mut input = self.text[start..limit].chars();
        let mut pos = start;
        for ch in literal.chars() {
            if input.next() != Some(ch) {
                return Err(self.mismatch(pos, limit, format!("{literal:?}")));
            }
            pos += ch.len_utf8();
        }
        Ok(pos)
    }

    fn grammar(
        &mut self,
        grammar: &FrozenGrammar,
        start: usize,
        limit: usize,
        whole: bool,
        site: Range,
    ) -> Recognition<(usize, Value)> {
        let key = (
            grammar as *const FrozenGrammar as usize,
            start,
            limit,
            whole,
        );
        if !self.active.insert(key) {
            return Err(self.fault(site, "grammar recursed without advancing the input"));
        }
        let caller = std::mem::replace(&mut self.ctx.path, grammar.module.clone());
        let result = (|| {
            let mut furthest: Option<Mismatch> = None;
            for (seq, projection) in &grammar.rules {
                match self.sequence(&grammar.env, seq, start, limit, whole) {
                    Ok((end, captures)) => {
                        let value = if let Some(expr) = projection {
                            let env = grammar.env.child();
                            for (name, value) in captures.named {
                                env.bind(&name, value, false);
                            }
                            self.ctx.eval(expr, &env).map_err(Rejection::Fatal)?
                        } else {
                            captures.value().unwrap_or(Value::Unit)
                        };
                        return Ok((end, value));
                    }
                    Err(Rejection::Mismatch(m)) => match &mut furthest {
                        None => furthest = Some(m),
                        Some(previous) => previous.merge(m),
                    },
                    Err(fatal) => return Err(fatal),
                }
            }
            let failure = furthest.unwrap_or_else(|| Mismatch::new(start, start, "grammar rule"));
            Err(Rejection::Mismatch(failure))
        })();
        self.ctx.path = caller;
        self.active.remove(&key);
        result
    }

    fn sequence(
        &mut self,
        env: &Env,
        seq: &Seq,
        start: usize,
        limit: usize,
        whole: bool,
    ) -> Recognition<(usize, Captures)> {
        let mut pos = start;
        let mut captures = Captures {
            positional: Vec::new(),
            named: BTreeMap::new(),
        };
        for term in seq {
            let (name, body) = match &term.kind {
                G::Bind(n, body) => (Some(n), &**body),
                _ => (None, term),
            };
            let (end, value) = self.term(env, body, pos, limit, whole && seq.len() == 1)?;
            pos = end;
            match (name, value) {
                (Some(n), Some(v)) => {
                    if !captures.positional.is_empty() {
                        return Err(
                            self.fault(term.span, "cannot mix named and positional captures")
                        );
                    }
                    if captures.named.insert(n.clone(), v).is_some() {
                        return Err(self.fault(term.span, format!("duplicate capture {n}")));
                    }
                }
                (Some(n), None) => {
                    return Err(self.fault(term.span, format!("{n} binds a noncapturing term")))
                }
                (None, Some(v)) => {
                    if !captures.named.is_empty() {
                        return Err(
                            self.fault(term.span, "cannot mix named and positional captures")
                        );
                    }
                    captures.positional.push(v);
                }
                (None, None) => {}
            }
        }
        if whole && pos != limit {
            return Err(Rejection::Mismatch(Mismatch::new(
                pos,
                limit,
                "end of input",
            )));
        }
        Ok((pos, captures))
    }

    fn item(
        &mut self,
        env: &Env,
        seq: &Seq,
        start: usize,
        limit: usize,
        whole: bool,
    ) -> Recognition<(usize, Value)> {
        self.sequence(env, seq, start, limit, whole)
            .map(|(end, captures)| (end, captures.value().unwrap_or(Value::Unit)))
    }

    fn term(
        &mut self,
        env: &Env,
        term: &Term,
        start: usize,
        limit: usize,
        whole: bool,
    ) -> Recognition<(usize, Option<Value>)> {
        match &term.kind {
            G::Literal(lit) => Ok((self.literal(lit, start, limit)?, None)),
            G::Group(seq) => self
                .sequence(env, seq, start, limit, whole)
                .map(|(end, captures)| (end, captures.value())),
            G::Bind(_, _) => Err(self.fault(term.span, "unexpected nested capture binding")),
            G::Comb(name, separator, seq) => self
                .combinator(
                    env,
                    term.span,
                    name,
                    separator.as_deref(),
                    seq,
                    start,
                    limit,
                )
                .map(|(end, v)| (end, Some(v))),
            G::Name(name) => {
                if let Some(value) = env.get(name) {
                    let Value::Grammar(g) = value else {
                        return Err(self.fault(term.span, format!("{name} is not a grammar")));
                    };
                    return self
                        .grammar(&g, start, limit, whole, term.span)
                        .map(|(end, v)| (end, Some(v)));
                }
                let text = &self.text[start..limit];
                let bytes = text.as_bytes();
                match name.as_str() {
                    "int" => {
                        let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
                        let digits = bytes[sign..]
                            .iter()
                            .take_while(|c| c.is_ascii_digit())
                            .count();
                        if digits == 0 {
                            return Err(self.mismatch(start + sign, limit, "decimal digit"));
                        }
                        let n = sign + digits;
                        let v = text[..n].parse().expect("validated decimal integer");
                        Ok((start + n, Some(Value::Int(v))))
                    }
                    "ident" => {
                        if !bytes
                            .first()
                            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                        {
                            return Err(self.mismatch(start, limit, "identifier"));
                        }
                        let n = bytes
                            .iter()
                            .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
                            .count();
                        Ok((
                            start + n,
                            Some(Value::Text(
                                text[..n].to_owned(),
                                self.origin.map(|o| o.shift(start)),
                            )),
                        ))
                    }
                    "hspace" => {
                        let n = bytes
                            .iter()
                            .take_while(|c| matches!(c, b' ' | b'\t'))
                            .count();
                        if n == 0 {
                            return Err(self.mismatch(start, limit, "space or tab"));
                        }
                        Ok((start + n, None))
                    }
                    "rest" => Ok((
                        limit,
                        Some(Value::Text(
                            text.to_owned(),
                            self.origin.map(|o| o.shift(start)),
                        )),
                    )),
                    "chars" => Ok((
                        limit,
                        Some(Value::List(Rc::new(
                            text.chars().map(Value::Char).collect(),
                        ))),
                    )),
                    _ => Err(self.fault(term.span, format!("{name} is not a grammar"))),
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn combinator(
        &mut self,
        env: &Env,
        site: Range,
        name: &str,
        separator: Option<&str>,
        seq: &Seq,
        start: usize,
        limit: usize,
    ) -> Recognition<(usize, Value)> {
        let mut pos = start;
        let mut out = Vec::new();
        match name {
            "many" | "sep" => {
                if separator == Some("") {
                    return Err(self.fault(site, "a separator must consume at least one scalar"));
                }
                let mut required = false;
                loop {
                    match self.item(env, seq, pos, limit, false) {
                        Ok((end, item)) => {
                            if end == pos {
                                return Err(self.fault(site, "a repeated item consumed no input"));
                            }
                            pos = end;
                            out.push(item);
                        }
                        Err(Rejection::Mismatch(_)) if !required => break,
                        Err(err) => return Err(err),
                    }
                    if let Some(sep) = separator {
                        if !self.text[pos..limit].starts_with(sep) {
                            break;
                        }
                        pos += sep.len();
                        required = true;
                    }
                }
            }
            "line" | "lines" => {
                while let Some(line) = line_at(self.text, pos, limit) {
                    let (_, item) = self.item(env, seq, pos, line.body_end, true)?;
                    pos = line.next;
                    if name == "line" {
                        return Ok((pos, item));
                    }
                    out.push(item);
                }
                if name == "line" {
                    return Err(self.mismatch(pos, limit, "line"));
                }
            }
            "section" | "sections" => {
                loop {
                    let (body_start, section) = section_at(self.text, pos, limit);
                    let Some(section) = section else {
                        pos = body_start;
                        break;
                    };
                    let (_, item) = self.item(env, seq, body_start, section.body_end, true)?;
                    pos = section.next;
                    if name == "section" {
                        return Ok((pos, item));
                    }
                    out.push(item);
                }
                if name == "section" {
                    return Err(self.mismatch(pos, limit, "nonempty section"));
                }
            }
            "words" => {
                if let Some(line) = line_at(self.text, pos, limit) {
                    let text = &self.text[pos..line.body_end];
                    let mut token = pos;
                    for word in text.split([' ', '\t']) {
                        if !word.is_empty() {
                            let (_, item) = self.item(env, seq, token, token + word.len(), true)?;
                            out.push(item);
                        }
                        token += word.len() + 1;
                    }
                    pos = line.next;
                }
            }
            _ => return Err(self.fault(site, format!("unknown grammar combinator {name}"))),
        }
        Ok((pos, Value::List(Rc::new(out))))
    }
}

pub fn parse(
    ctx: &mut Context<'_>,
    env: &Env,
    seq: &Seq,
    text: &str,
    origin: Option<&TextOrigin>,
    scan: bool,
    site: Range,
) -> EvalResult<Value> {
    let mut machine = Machine {
        ctx,
        text,
        origin,
        active: HashSet::new(),
    };
    if scan {
        let mut pos = 0;
        let mut out = Vec::new();
        loop {
            match machine.item(env, seq, pos, text.len(), false) {
                Ok((end, v)) => {
                    if end == pos {
                        return Err(machine
                            .ctx
                            .error(site, "grammar", "a scanned match consumed no input")
                            .into());
                    }
                    pos = end;
                    out.push(v);
                }
                Err(Rejection::Mismatch(_)) if pos == text.len() => break,
                Err(Rejection::Mismatch(_)) => pos = machine.next(pos, text.len()),
                Err(Rejection::Fatal(err)) => return Err(err),
            }
        }
        return Ok(Value::List(Rc::new(out)));
    }
    match machine.item(env, seq, 0, text.len(), true) {
        Ok((_, v)) => Ok(v),
        Err(Rejection::Fatal(err)) => Err(err),
        Err(Rejection::Mismatch(m)) => {
            let expected: Vec<_> = m.expected.into_iter().collect();
            let mut diag =
                machine
                    .ctx
                    .error(site, "parse", format!("expected {}", expected.join(" or ")));
            if let Some(origin) = origin {
                diag.data = Some(DataSpan::new(
                    &origin.path,
                    &origin.source,
                    m.range.map(|byte| byte + origin.offset),
                    expected,
                ));
            }
            Err(diag.into())
        }
    }
}

/// A grammar pattern treats an ordinary mismatch as a failed arm. A fatal
/// projection or invalid rule still terminates the enclosing evaluation.
pub fn recognize(
    ctx: &mut Context<'_>,
    grammar: &FrozenGrammar,
    text: &str,
    origin: Option<&TextOrigin>,
    site: Range,
) -> EvalResult<Option<Value>> {
    let mut machine = Machine {
        ctx,
        text,
        origin,
        active: HashSet::new(),
    };
    match machine.grammar(grammar, 0, text.len(), true, site) {
        Ok((_, v)) => Ok(Some(v)),
        Err(Rejection::Mismatch(_)) => Ok(None),
        Err(Rejection::Fatal(err)) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_boundaries_preserve_bare_cr_and_skip_final_phantom() {
        let s = "a\r\nb\rc\n";
        let a = line_at(s, 0, s.len()).unwrap();
        let b = line_at(s, a.next, s.len()).unwrap();
        assert_eq!(&s[..a.body_end], "a");
        assert_eq!(&s[a.next..b.body_end], "b\rc");
        assert!(line_at(s, b.next, s.len()).is_none());
    }

    #[test]
    fn sections_preserve_internal_endings_and_spaces() {
        let s = "\r\n\n α\r\n \n\n\nβ\r\n\r\n";
        let (at, first) = section_at(s, 0, s.len());
        let first = first.unwrap();
        assert_eq!(&s[at..first.body_end], " α\r\n ");
        let (at, second) = section_at(s, first.next, s.len());
        let second = second.unwrap();
        assert_eq!(&s[at..second.body_end], "β");
        assert_eq!(second.next, s.len());
    }

    #[test]
    fn furthest_mismatch_unifies_expectations_and_underlines_whole_suffix() {
        let mut best = Mismatch::new(0, 1, "first");
        best.merge(Mismatch::new(2, 3, "second"));
        best.merge(Mismatch::new(2, 4, "end of input"));
        best.merge(Mismatch::new(1, 2, "earlier"));
        assert_eq!(best.range, [2, 4]);
        assert_eq!(
            best.expected.into_iter().collect::<Vec<_>>(),
            ["end of input", "second"]
        );
    }
}
