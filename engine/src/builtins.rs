//! The storage primitives used by the bundled Ravel standard library.
//! Higher-order functions, traversal and priority queue logic live in the source standard library.
use crate::ast::Range;
use crate::eval::{Context, EvalResult, Value};
use num_bigint::BigInt;
use std::rc::Rc;

pub(crate) fn writable_method(name: &str) -> bool {
    let spelling = match name.split_once('#') {
        Some((spelling, owner)) if owner.starts_with("std/") => spelling,
        Some(_) => return false,
        None => name,
    };
    matches!(spelling, "push" | "pop_last" | "add" | "remove")
}

pub fn contains(collection: &Value, needle: &Value) -> Option<bool> {
    Some(match collection {
        Value::Array(items) => items.contains(needle),
        Value::OrderedMap(entries) => entries.contains_key(needle),
        v => {
            let Value::Char(c) = needle else { return None };
            v.as_text()?.0.contains(*c)
        }
    })
}

pub fn invoke(
    ctx: &mut Context<'_>,
    name: &str,
    args: Vec<Value>,
    site: Range,
) -> EvalResult<Value> {
    use Value as V;
    match (name, args.as_slice()) {
        ("__recognize", [subject, driver, V::Int(pos), V::Bool(whole), some, none]) => {
            let (text, origin) = subject
                .as_text()
                .ok_or_else(|| ctx.error(site, "type", "recognition requires Text"))?;
            let (next, item) =
                crate::grammar::attempt(ctx, driver, text, origin, pos, *whole, site)?;
            let wrapped = match item {
                Some(value) => ctx.call(some.clone(), vec![value], site)?,
                None => none.clone(),
            };
            Ok(V::Tuple(vec![V::Int(next.into()), wrapped]))
        }
        ("__cursor", [domain, some, none]) => {
            ctx.storage_cursor(domain.clone(), some.clone(), none.clone(), site)
        }
        ("__slice_text", [value, V::Int(start), V::Int(end)]) => {
            let text = value
                .packed_text()
                .ok_or_else(|| ctx.error(site, "type", "slice requires Text"))?;
            let bounds = || {
                ctx.error(
                    site,
                    "bounds",
                    format!(
                        "invalid scalar slice {start}..{end} for text of length {}",
                        text.len()
                    ),
                )
            };
            if start > end {
                return Err(bounds().into());
            }
            let offset = |index: &BigInt| {
                usize::try_from(index)
                    .ok()
                    .and_then(|i| text.offset(i))
                    .ok_or_else(bounds)
            };
            let (lo, hi) = (offset(start)?, offset(end)?);
            Ok(V::text(
                Rc::from(&text.bytes[lo..hi]),
                text.origin.as_ref().map(|o| o.shift(lo)),
            ))
        }
        ("__fail", [value]) => {
            let (msg, _) = value
                .as_text()
                .ok_or_else(|| ctx.error(site, "type", "fail requires Text"))?;
            Err(ctx.error(site, "requirement", msg.as_ref()).into())
        }
        ("__len" | "__dense_len", [v]) => {
            let n = match (v, v.packed_sequence()) {
                (_, Some(text)) => text.len(),
                (V::Array(items), _) => items.len(),
                (V::OrderedMap(entries), _) => entries.len(),
                _ => {
                    return Err(ctx
                        .error(site, "type", format!("invalid arguments to {name}"))
                        .into())
                }
            };
            Ok(V::Int(n.into()))
        }
        (_, [V::PatternInput(_), ..]) => crate::grammar::cursor_operation(ctx, name, &args, site),
        _ => Err(ctx
            .error(site, "type", format!("invalid arguments to {name}"))
            .into()),
    }
}

pub fn mutate(
    ctx: &mut Context<'_>,
    name: &str,
    receiver: &mut Value,
    mut args: Vec<Value>,
    site: Range,
) -> EvalResult<Value> {
    // Sets and maps share ordered deletion. Do not detach on a miss.
    let set = matches!(receiver, Value::Record(Some(id), _) if id == crate::SET_TYPE);
    let storage = match receiver {
        Value::Record(_, fields) if set && matches!(name, "add" | "remove") => {
            let Some(entries @ Value::OrderedMap(_)) = fields.get_mut("entries") else {
                return Err(ctx
                    .error(site, "type", "invalid Set backing storage")
                    .into());
            };
            entries
        }
        _ => receiver,
    };
    match (name, storage, args.len()) {
        ("push", Value::Array(items), 1) => {
            Rc::make_mut(items).push(args.pop().unwrap());
            Ok(Value::Unit)
        }
        ("pop_last", Value::Array(items), 0) => Rc::make_mut(items).pop().ok_or_else(|| {
            ctx.error(site, "bounds", "cannot pop the last item of an empty list")
                .into()
        }),
        ("remove", Value::OrderedMap(items), 1) => {
            let index = items.get_index_of(&args[0]);
            Ok(Value::Bool(index.is_some_and(|i| {
                Rc::make_mut(items).shift_remove_index(i).is_some()
            })))
        }
        ("add", Value::OrderedMap(items), 1) if set => {
            let key = args.pop().unwrap();
            if !items.contains_key(&key) {
                Rc::make_mut(items).insert(key, Value::Unit);
            }
            Ok(Value::Unit)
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
