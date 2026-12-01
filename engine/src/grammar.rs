//! Text recognition uses byte cursors at scalar boundaries. A mismatch may select
//! another rule. Evaluation errors and invalid grammars always abort recognition.
use crate::ast::{Range, Rule, Seq, Term, G};
use crate::eval::{Context, Env, EvalResult, Signal, TextOrigin, Value};
use crate::DataSpan;
use num_bigint::BigInt;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

#[derive(Debug)]
pub struct Mismatch {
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

struct Input {
    text: Rc<str>,
    origin: Option<TextOrigin>,
    active: RefCell<HashSet<(Value, usize, usize, bool)>>,
}

pub struct Cursor {
    input: Rc<Input>,
    bounds: Range,
    whole: bool,
    module: String,
    site: Range,
}

struct Machine<'a, 'program> {
    ctx: &'a mut Context<'program>,
    input: Rc<Input>,
}

impl Machine<'_, '_> {
    fn next(&self, start: usize, limit: usize) -> usize {
        start
            + self.input.text[start..limit]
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
        let mut input = self.input.text[start..limit].chars();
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
        driver: &Value,
        start: usize,
        limit: usize,
        whole: bool,
        site: Range,
    ) -> Recognition<(usize, Value)> {
        let key = (driver.clone(), start, limit, whole);
        if !self.input.active.borrow_mut().insert(key.clone()) {
            return Err(self.fault(site, "text pattern recursed without advancing the input"));
        }
        let cursor = Rc::new(Cursor {
            input: self.input.clone(),
            bounds: [start, limit],
            whole,
            module: self.ctx.path.clone(),
            site,
        });
        let result = self.ctx.call(
            driver.clone(),
            vec![
                Value::PatternInput(cursor.clone()),
                integer(start),
                integer(limit),
            ],
            site,
        );
        self.input.active.borrow_mut().remove(&key);
        let value = result.map_err(|signal| match signal {
            Signal::Mismatch(m) => Rejection::Mismatch(m),
            other => Rejection::Fatal(other),
        })?;
        let Value::Tuple(pair) = value else {
            return Err(self.fault(site, "expected a pattern result"));
        };
        let [Value::Int(end), item] = pair.as_slice() else {
            return Err(self.fault(site, "expected a cursor and item"));
        };
        let end = cursor.offset(self.ctx, end).map_err(Rejection::Fatal)?;
        if whole && end != limit {
            return Err(Rejection::Mismatch(Mismatch::new(
                end,
                limit,
                "end of input",
            )));
        }
        Ok((end, item.clone()))
    }

    fn rules(
        &mut self,
        rules: &[Rule],
        env: &Env,
        start: usize,
        limit: usize,
        whole: bool,
    ) -> Recognition<(usize, Value)> {
        let mut furthest: Option<Mismatch> = None;
        for (seq, projection) in rules {
            match self.sequence(env, seq, start, limit, whole) {
                Ok((end, captures)) => {
                    let value = if let Some(expr) = projection {
                        let env = env.child();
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
        let failure = furthest.unwrap_or_else(|| Mismatch::new(start, start, "text pattern rule"));
        Err(Rejection::Mismatch(failure))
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
            G::Expression(expr) => {
                let value = self.ctx.eval(expr, env).map_err(Rejection::Fatal)?;
                let Some(driver) = value.pattern_driver() else {
                    return Err(self.fault(term.span, "expected a text pattern"));
                };
                self.grammar(driver, start, limit, whole, term.span)
                    .map(|(end, item)| (end, Some(item)))
            }
            G::Name(name) => {
                if let Some(value) = env.get(name) {
                    let Some(driver) = value.pattern_driver() else {
                        return Err(self.fault(term.span, format!("{name} is not a text pattern")));
                    };
                    return self
                        .grammar(driver, start, limit, whole, term.span)
                        .map(|(end, v)| (end, Some(v)));
                }
                let text = &self.input.text[start..limit];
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
                            Some(Value::text(
                                Rc::from(&text[..n]),
                                self.input.origin.as_ref().map(|o| o.shift(start)),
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
                        Some(Value::text(
                            Rc::from(text),
                            self.input.origin.as_ref().map(|o| o.shift(start)),
                        )),
                    )),
                    "chars" => Ok((
                        limit,
                        Some(Value::array(text.chars().map(Value::Char).collect())),
                    )),
                    _ => Err(self.fault(term.span, format!("{name} is not a text pattern"))),
                }
            }
        }
    }
}

fn integer(offset: usize) -> Value {
    Value::Int(offset.into())
}

impl Cursor {
    fn offset(&self, ctx: &Context<'_>, value: &BigInt) -> EvalResult<usize> {
        usize::try_from(value)
            .ok()
            .filter(|p| {
                (self.bounds[0]..=self.bounds[1]).contains(p)
                    && self.input.text.is_char_boundary(*p)
            })
            .ok_or_else(|| {
                ctx.program
                    .error(
                        &self.module,
                        self.site,
                        "run",
                        "bounds",
                        "invalid bounded pattern cursor",
                    )
                    .into()
            })
    }
    fn region(&self, ctx: &Context<'_>, start: &BigInt, end: &BigInt) -> EvalResult<Range> {
        let range = [self.offset(ctx, start)?, self.offset(ctx, end)?];
        if range[0] > range[1] {
            return Err(ctx
                .program
                .error(
                    &self.module,
                    self.site,
                    "run",
                    "bounds",
                    "inverted pattern region",
                )
                .into());
        }
        Ok(range)
    }
}

/// A compiled clause list is a closure with the same calling convention as
/// a driver written in Ravel. Only mismatches participate in backtracking.
pub(crate) fn run_rules(
    ctx: &mut Context<'_>,
    env: &Env,
    rules: &[Rule],
    args: &[Value],
    site: Range,
) -> EvalResult<Value> {
    let [Value::PatternInput(cursor), Value::Int(start), Value::Int(end)] = args else {
        return Err(ctx
            .error(site, "grammar", "expected a bounded pattern cursor")
            .into());
    };
    let [start, end] = cursor.region(ctx, start, end)?;
    let mut machine = Machine {
        ctx,
        input: cursor.input.clone(),
    };
    match machine.rules(rules, env, start, end, cursor.whole) {
        Ok((next, item)) => Ok(Value::Tuple(vec![integer(next), item])),
        Err(Rejection::Mismatch(m)) => Err(Signal::Mismatch(m)),
        Err(Rejection::Fatal(error)) => Err(error),
    }
}

pub(crate) fn cursor_operation(
    ctx: &mut Context<'_>,
    name: &str,
    args: &[Value],
    site: Range,
) -> EvalResult<Value> {
    use Value as V;
    let bounds = |a, b| V::Tuple(vec![integer(a), integer(b)]);
    match (name, args) {
        (
            "__match_region" | "__match_step",
            [V::PatternInput(cursor), rule, V::Int(start), V::Int(end), tail @ ..],
        ) => {
            let [start, end] = cursor.region(ctx, start, end)?;
            let whole = name == "__match_region";
            let caller = std::mem::replace(&mut ctx.path, cursor.module.clone());
            let result = Machine {
                ctx,
                input: cursor.input.clone(),
            }
            .grammar(rule, start, end, whole, cursor.site);
            ctx.path = caller;
            match (result, tail) {
                (Ok((_, item)), []) if whole => Ok(item),
                (Ok((next, item)), [V::Bool(_), some, _]) if next > start => {
                    let value = ctx.call(some.clone(), vec![item], site)?;
                    Ok(V::Tuple(vec![integer(next), value]))
                }
                (Ok(_), [V::Bool(_), _, _]) => Err(ctx
                    .program
                    .error(
                        &cursor.module,
                        cursor.site,
                        "run",
                        "grammar",
                        "a repeated item consumed no input",
                    )
                    .into()),
                (Err(Rejection::Mismatch(_)), [V::Bool(false), _, none]) => {
                    Ok(V::Tuple(vec![integer(start), none.clone()]))
                }
                (Err(Rejection::Mismatch(m)), _) => Err(Signal::Mismatch(m)),
                (Err(Rejection::Fatal(e)), _) => Err(e),
                _ => Err(ctx
                    .error(site, "grammar", "invalid bounded match arguments")
                    .into()),
            }
        }
        (
            "__line_bounds" | "__word_bounds",
            [V::PatternInput(cursor), V::Int(start), V::Int(end)],
        ) => {
            let [start, end] = cursor.region(ctx, start, end)?;
            let text = &cursor.input.text;
            if name == "__line_bounds" {
                return Ok(line_at(text, start, end)
                    .map_or_else(|| bounds(end, end), |r| bounds(r.body_end, r.next)));
            }
            let region = &text[start..end];
            let word = region.trim_start_matches([' ', '\t']);
            let at = end - word.len();
            Ok(bounds(
                at,
                at + word.find([' ', '\t']).unwrap_or(word.len()),
            ))
        }
        ("__after_literal", [V::PatternInput(cursor), V::Int(start), V::Int(end), literal]) => {
            let [start, end] = cursor.region(ctx, start, end)?;
            let (lit, _) = literal
                .as_text()
                .ok_or_else(|| ctx.error(site, "type", "expected literal Text"))?;
            Ok(integer(
                if cursor.input.text[start..end].starts_with(lit.as_ref()) {
                    start + lit.len()
                } else {
                    start
                },
            ))
        }
        ("__reject_region", [V::PatternInput(cursor), V::Int(pos), expectation]) => {
            let (expected, _) = expectation
                .as_text()
                .ok_or_else(|| ctx.error(site, "type", "expected diagnostic Text"))?;
            let pos = cursor.offset(ctx, pos)?;
            let next = Machine {
                ctx,
                input: cursor.input.clone(),
            }
            .next(pos, cursor.bounds[1]);
            Err(Signal::Mismatch(Mismatch::new(
                pos,
                next,
                expected.to_string(),
            )))
        }
        _ => Err(ctx
            .error(site, "grammar", "invalid pattern cursor operation")
            .into()),
    }
}

/// One bounded attempt for the source parse and scan policies. Positions are
/// byte offsets at scalar boundaries. Each failure carries its original site.
pub fn attempt(
    ctx: &mut Context<'_>,
    driver: &Value,
    text: &Rc<str>,
    origin: Option<&TextOrigin>,
    offset: &num_bigint::BigInt,
    whole: bool,
    callsite: Range,
) -> EvalResult<(usize, Option<Value>)> {
    let (module, site) = driver.pattern_site().unwrap_or((&ctx.path, callsite));
    let module = module.to_owned();
    let caller = std::mem::replace(&mut ctx.path, module);
    let result = (|| {
        let start = usize::try_from(offset)
            .ok()
            .filter(|p| text.is_char_boundary(*p))
            .ok_or_else(|| ctx.error(site, "bounds", "invalid text cursor offset"))?;
        let mut machine = Machine {
            ctx,
            input: Rc::new(Input {
                text: text.clone(),
                origin: origin.cloned(),
                active: RefCell::default(),
            }),
        };
        match machine.grammar(driver, start, text.len(), whole, site) {
            Ok((end, _)) if !whole && start == end => Err(machine
                .ctx
                .error(site, "grammar", "a scanned match consumed no input")
                .into()),
            Ok((end, item)) => Ok((end, Some(item))),
            Err(Rejection::Fatal(err)) => Err(err),
            Err(Rejection::Mismatch(_)) if !whole => Ok((machine.next(start, text.len()), None)),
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
    })();
    ctx.path = caller;
    result
}

/// A grammar pattern treats an ordinary mismatch as a failed arm. A fatal
/// projection or invalid rule still terminates the enclosing evaluation.
pub fn recognize(
    ctx: &mut Context<'_>,
    driver: &Value,
    text: &Rc<str>,
    origin: Option<&TextOrigin>,
    site: Range,
) -> EvalResult<Option<Value>> {
    let mut machine = Machine {
        ctx,
        input: Rc::new(Input {
            text: text.clone(),
            origin: origin.cloned(),
            active: RefCell::default(),
        }),
    };
    match machine.grammar(driver, 0, text.len(), true, site) {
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
