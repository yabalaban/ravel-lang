//! The storage primitives used by the bundled Ravel standard library.
//! Higher-order functions, traversal and priority queue logic live in the source standard library.
use crate::ast::Range;
use crate::eval::{Context, EvalResult, Value};
use indexmap::IndexMap;
use num_bigint::BigInt;
use std::rc::Rc;

pub(crate) fn writable_method(name: &str) -> bool {
    matches!(name, "push" | "pop_last" | "add" | "remove")
}

pub fn primitive(name: &str) -> bool {
    matches!(
        name,
        "__len"
            | "__dense_len"
            | "__recognize"
            | "__pattern"
            | "__match_region"
            | "__match_step"
            | "__line_bounds"
            | "__word_bounds"
            | "__after_literal"
            | "__reject_region"
            | "__cursor"
            | "__empty_map"
            | "__fail"
            | "__push"
            | "__pop_last"
            | "__add"
            | "__remove"
            | "__pack_chars"
            | "__slice_text"
            | "__join_text"
    )
}

fn size(value: &Value) -> Option<BigInt> {
    let length = match value {
        Value::Array(items) => items.len(),
        Value::OrderedMap(entries) => entries.len(),
        Value::Text(text, _) => text.chars().count(),
        _ => return None,
    };
    Some(length.into())
}

pub fn contains(collection: &Value, needle: &Value) -> Option<bool> {
    Some(match collection {
        Value::Array(items) => items.contains(needle),
        Value::OrderedMap(entries) => entries.contains_key(needle),
        Value::Text(text, _) => match needle {
            Value::Char(c) => text.contains(*c),
            _ => return None,
        },
        _ => return None,
    })
}

pub fn invoke(
    ctx: &mut Context<'_>,
    name: &str,
    args: Vec<Value>,
    site: Range,
) -> EvalResult<Value> {
    use Value as V;
    if matches!(
        name,
        "__pattern"
            | "__match_region"
            | "__match_step"
            | "__line_bounds"
            | "__word_bounds"
            | "__after_literal"
            | "__reject_region"
    ) {
        return crate::grammar::cursor_operation(ctx, name, &args, site);
    }
    match (name, args.as_slice()) {
        (
            "__recognize",
            [V::Text(text, origin), V::Grammar(pattern), V::Int(pos), V::Bool(whole), some, none],
        ) => {
            let (next, item) =
                crate::grammar::attempt(ctx, pattern, text, origin.as_ref(), pos, *whole)?;
            let wrapped = match item {
                Some(value) => ctx.call(some.clone(), vec![value], site)?,
                None => none.clone(),
            };
            return Ok(V::Tuple(vec![V::Int(next.into()), wrapped]));
        }
        ("__cursor", [domain, some, none]) => {
            return ctx.storage_cursor(domain.clone(), some.clone(), none.clone(), site)
        }
        ("__pack_chars", [V::Array(chars)]) => {
            let mut text = String::with_capacity(chars.len());
            for ch in chars.iter() {
                let V::Char(ch) = ch else {
                    return Err(ctx.error(site, "type", "expected characters").into());
                };
                text.push(*ch);
            }
            return Ok(V::Text(text.into(), None));
        }
        ("__join_text", [V::Array(parts), V::Text(separator, _)]) => {
            let mut text = String::new();
            for (i, part) in parts.iter().enumerate() {
                let V::Text(part, _) = part else {
                    return Err(ctx.error(site, "type", "expected text parts").into());
                };
                if i > 0 {
                    text.push_str(separator);
                }
                text.push_str(part);
            }
            return Ok(V::Text(text.into(), None));
        }
        ("__slice_text", [V::Text(text, origin), V::Int(start), V::Int(end)]) => {
            let bounds = || {
                ctx.error(
                    site,
                    "bounds",
                    format!(
                        "invalid scalar slice {start}..{end} for text of length {}",
                        text.chars().count()
                    ),
                )
            };
            let first = usize::try_from(start).map_err(|_| bounds())?;
            let last = usize::try_from(end).map_err(|_| bounds())?;
            if last < first {
                return Err(bounds().into());
            }
            let mut offsets = text
                .char_indices()
                .map(|(i, _)| i)
                .chain(std::iter::once(text.len()));
            let lo = offsets.nth(first).ok_or_else(bounds)?;
            let hi = if first == last {
                lo
            } else {
                offsets.nth(last - first - 1).ok_or_else(bounds)?
            };
            return Ok(V::Text(
                Rc::from(&text[lo..hi]),
                origin.as_ref().map(|o| o.shift(lo)),
            ));
        }
        ("__empty_map", []) => return Ok(V::OrderedMap(Rc::new(IndexMap::new()))),
        ("__fail", [V::Text(message, _)]) => {
            return Err(ctx.error(site, "requirement", message.as_ref()).into())
        }
        ("__len" | "__dense_len", [v]) => {
            if let Some(n) = size(v) {
                return Ok(V::Int(n));
            }
        }
        _ => {}
    }
    Err(ctx
        .error(site, "type", format!("invalid arguments to {name}"))
        .into())
}

pub fn mutate(
    ctx: &mut Context<'_>,
    name: &str,
    receiver: &mut Value,
    args: Vec<Value>,
    site: Range,
) -> EvalResult<Value> {
    match (name, receiver, args.as_slice()) {
        ("push" | "__push", Value::Array(items), [value]) => {
            Rc::make_mut(items).push(value.clone());
            Ok(Value::Unit)
        }
        ("pop_last" | "__pop_last", Value::Array(items), []) => {
            Rc::make_mut(items).pop().ok_or_else(|| {
                ctx.error(site, "bounds", "cannot pop the last item of an empty list")
                    .into()
            })
        }
        ("remove" | "__remove", Value::OrderedMap(items), [key]) => {
            let index = items.get_index_of(key);
            Ok(Value::Bool(
                index
                    .and_then(|i| Rc::make_mut(items).shift_remove_index(i))
                    .is_some(),
            ))
        }
        ("add" | "__add" | "remove" | "__remove", Value::Record(Some(id), fields), [key])
            if id == crate::SET_TYPE =>
        {
            let Some(Value::OrderedMap(entries)) = fields.get_mut("entries") else {
                return Err(ctx
                    .error(site, "type", "invalid Set backing storage")
                    .into());
            };
            if matches!(name, "add" | "__add") {
                if !entries.contains_key(key) {
                    Rc::make_mut(entries).insert(key.clone(), Value::Unit);
                }
                Ok(Value::Unit)
            } else {
                let index = entries.get_index_of(key);
                Ok(Value::Bool(index.is_some_and(|i| {
                    Rc::make_mut(entries).shift_remove_index(i).is_some()
                })))
            }
        }
        _ => Err(ctx
            .error(
                site,
                "type",
                format!("invalid mutable receiver or arguments to {name}"),
            )
            .into()),
    }
}
