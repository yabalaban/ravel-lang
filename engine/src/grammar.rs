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

// Punctuation has no capture, distinct from a grammar that returns Unit.
struct Captures {
    positional: Vec<Value>,
    named: BTreeMap<String, Value>,
}

impl Captures {
    fn value(self) -> Option<Value> {
        if !self.named.is_empty() {
            return Some(Value::Record(None, Rc::new(self.named)));
        }
        let mut values = self.positional;
        match values.len() {
            0 => None,
            1 => values.pop(),
            _ => Some(Value::Tuple(values)),
        }
    }
}

// Split one bounded field. The caller chooses leading scalars to skip,
// delimiter scalars and an optional prefix to strip only at a delimiter.
// Return UTF-8 byte offsets of the field and the next scan position.
fn split_region(region: &str, skip: &str, delimiters: &str, prefix: &str) -> [usize; 3] {
    let rest = region.trim_start_matches(|c| skip.contains(c));
    let first = region.len() - rest.len();
    let Some((at, delim)) = rest.match_indices(|c| delimiters.contains(c)).next() else {
        return [first, region.len(), region.len()];
    };
    let field = &rest[..at];
    let last = first + field.strip_suffix(prefix).unwrap_or(field).len();
    [first, last, first + at + delim.len()]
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

impl<'program> Machine<'_, 'program> {
    fn next(&self, start: usize, limit: usize) -> usize {
        start
            + self.input.text[start..limit]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }

    fn mismatch(&self, start: usize, limit: usize, expected: impl Into<String>) -> Signal {
        Signal::Mismatch(Mismatch::new(start, self.next(start, limit), expected))
    }

    fn fault(&self, site: Range, message: impl Into<String>) -> Signal {
        self.ctx.error(site, "grammar", message).into()
    }

    fn literal(&self, literal: &str, start: usize, limit: usize) -> EvalResult<usize> {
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
    ) -> EvalResult<(usize, Value)> {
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
        let parent = self.ctx.pattern_input.replace(cursor.clone());
        let result = self.ctx.call(
            driver.clone(),
            vec![
                Value::PatternInput(cursor.clone()),
                integer(start),
                integer(limit),
            ],
            site,
        );
        self.ctx.pattern_input = parent;
        self.input.active.borrow_mut().remove(&key);
        let value = result?;
        let Value::Tuple(pair) = value else {
            return Err(self.fault(site, "expected a pattern result"));
        };
        let [Value::Int(end), item] = pair.as_slice() else {
            return Err(self.fault(site, "expected a cursor and item"));
        };
        let end = cursor.offset(self.ctx, end)?;
        if whole && end != limit {
            return Err(Signal::Mismatch(Mismatch::new(end, limit, "end of input")));
        }
        Ok((end, item.clone()))
    }

    fn rules(
        &mut self,
        rules: &'program [Rule],
        env: &Env,
        start: usize,
        limit: usize,
        whole: bool,
    ) -> EvalResult<(usize, Value)> {
        let mut furthest: Option<Mismatch> = None;
        for (seq, projection) in rules {
            match self.sequence(env, seq, start, limit, whole) {
                Ok((end, captures)) => {
                    let value = if let Some(expr) = projection {
                        let env = env.child();
                        for (name, value) in captures.named {
                            env.bind(&name, value, false);
                        }
                        self.ctx.eval(expr, &env)?
                    } else {
                        captures.value().unwrap_or(Value::Unit)
                    };
                    return Ok((end, value));
                }
                Err(Signal::Mismatch(m)) => match &mut furthest {
                    None => furthest = Some(m),
                    Some(previous) => previous.merge(m),
                },
                Err(fatal) => return Err(fatal),
            }
        }
        let failure = furthest.unwrap_or_else(|| Mismatch::new(start, start, "text pattern rule"));
        Err(Signal::Mismatch(failure))
    }

    fn sequence(
        &mut self,
        env: &Env,
        seq: &'program Seq,
        start: usize,
        limit: usize,
        whole: bool,
    ) -> EvalResult<(usize, Captures)> {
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
            return Err(Signal::Mismatch(Mismatch::new(pos, limit, "end of input")));
        }
        Ok((pos, captures))
    }

    fn term(
        &mut self,
        env: &Env,
        term: &'program Term,
        start: usize,
        limit: usize,
        whole: bool,
    ) -> EvalResult<(usize, Option<Value>)> {
        match &term.kind {
            G::Literal(lit) => Ok((self.literal(lit, start, limit)?, None)),
            G::Group(seq) => self
                .sequence(env, seq, start, limit, whole)
                .map(|(end, captures)| (end, captures.value())),
            G::Bind(_, _) => Err(self.fault(term.span, "unexpected nested capture binding")),
            G::Expression(expr) => {
                let value = self.ctx.eval(expr, env)?;
                let Some(driver) = value.pattern_driver() else {
                    return Err(self.fault(term.span, "expected a text pattern"));
                };
                self.grammar(driver, start, limit, whole, term.span)
                    .map(|(end, item)| (end, Some(item)))
            }
            G::Name(name) => {
                if let Some(value) = self.ctx.lexical(name, env, term.span)? {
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
                            Some(self.ctx.text(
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
                    "rest" => {
                        let bytes = if text.len() == self.input.text.len() {
                            self.input.text.clone()
                        } else {
                            Rc::from(text)
                        };
                        let value = self
                            .ctx
                            .text(bytes, self.input.origin.as_ref().map(|o| o.shift(start)));
                        Ok((limit, Some(value)))
                    }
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
pub(crate) fn run_rules<'program>(
    ctx: &mut Context<'program>,
    env: &Env,
    rules: &'program [Rule],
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
    let (next, item) = machine.rules(rules, env, start, end, cursor.whole)?;
    Ok(Value::Tuple(vec![integer(next), item]))
}

pub(crate) fn cursor_operation(
    ctx: &mut Context<'_>,
    name: crate::Intrinsic,
    args: &[Value],
    site: Range,
) -> EvalResult<Value> {
    use crate::Intrinsic as I;
    use Value as V;
    // Mismatch offsets belong to the current driver. A captured input from
    // a different invocation must never supply offsets for this region.
    if let Some(V::PatternInput(cursor)) = args.first() {
        if !ctx
            .pattern_input
            .as_ref()
            .is_some_and(|active| Rc::ptr_eq(active, cursor))
        {
            return Err(ctx
                .error(site, "grammar", "pattern input outside its recognition callback")
                .into());
        }
    }
    match (name, args) {
        (
            I::MatchRegion | I::MatchStep,
            [V::PatternInput(cursor), rule, V::Int(start), V::Int(end), tail @ ..],
        ) => {
            let [start, end] = cursor.region(ctx, start, end)?;
            let whole = name == I::MatchRegion;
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
                (Err(Signal::Mismatch(_)), [V::Bool(false), _, none]) => {
                    Ok(V::Tuple(vec![integer(start), none.clone()]))
                }
                (Err(e), _) => Err(e),
                _ => Err(ctx
                    .error(site, "grammar", "invalid bounded match arguments")
                    .into()),
            }
        }
        (
            I::SplitRegion,
            [V::PatternInput(cursor), V::Int(start), V::Int(end), skip, delimiters, prefix],
        ) => {
            let [start, end] = cursor.region(ctx, start, end)?;
            let [Some((skip, _)), Some((delimiters, _)), Some((prefix, _))] =
                [skip.as_text(), delimiters.as_text(), prefix.as_text()]
            else {
                return Err(ctx.error(site, "type", "expected Text delimiters").into());
            };
            let offsets = split_region(&cursor.input.text[start..end], skip, delimiters, prefix);
            Ok(V::Tuple(
                offsets.into_iter().map(|n| integer(start + n)).collect(),
            ))
        }
        (I::AfterLiteral, [V::PatternInput(cursor), V::Int(start), V::Int(end), literal]) => {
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
        (I::RejectRegion, [V::PatternInput(cursor), V::Int(pos), expectation]) => {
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
    let (module, site) = driver.pattern_site(ctx).unwrap_or((&ctx.path, callsite));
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
            Err(Signal::Mismatch(_)) if !whole => Ok((machine.next(start, text.len()), None)),
            Err(Signal::Mismatch(m)) => {
                let expected: Vec<_> = m.expected.into_iter().collect();
                let mut diag =
                    machine
                        .ctx
                        .error(site, "parse", format!("expected {}", expected.join(" or ")));
                if let Some(origin) = origin {
                    diag.data = Some(Box::new(DataSpan::new(
                        &origin.path,
                        &origin.source,
                        m.range.map(|byte| byte + origin.offset),
                        expected,
                    )));
                }
                Err(diag.into())
            }
            Err(err) => Err(err),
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
        Err(Signal::Mismatch(_)) => Ok(None),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_splits_preserve_scalar_boundaries_and_only_trim_at_a_delimiter() {
        for (s, skip, delimiters, prefix, field, tail) in [
            ("a\r\nb\rc\n", "", "\n", "\r", "a", "b\rc\n"),
            ("b\rc\n", "", "\n", "\r", "b\rc", ""),
            ("b\r", "", "\n", "\r", "b\r", ""),
            ("🦀🦀Δβλtail", "🦀", "λ|", "β", "Δ", "tail"),
            ("  \t", " \t", " \t", "", "", ""),
            ("", "", "\n", "\r", "", ""),
        ] {
            let [first, last, next] = split_region(s, skip, delimiters, prefix);
            assert_eq!((&s[first..last], &s[next..]), (field, tail));
            assert!(s.is_empty() || next > 0);
        }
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
