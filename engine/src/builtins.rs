//! The storage primitives used by the bundled Ravel standard library.
//! Higher-order functions, traversal and priority queue logic live in the source standard library.
use crate::ast::Range;
use crate::eval::{Context, EvalResult, Value};
use indexmap::{IndexMap, IndexSet};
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
            | "__grid"
            | "__grid_shape"
            | "__graph_storage"
            | "__adjacency"
            | "__recognize"
            | "__pattern"
            | "__match_region"
            | "__match_step"
            | "__line_bounds"
            | "__word_bounds"
            | "__after_literal"
            | "__reject_region"
            | "__cursor"
            | "__empty_set"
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
        Value::List(items) => items.len(),
        Value::Set(items) => items.len(),
        Value::Map(entries) => entries.len(),
        Value::Text(text, _) => text.chars().count(),
        Value::Grid(rows) => {
            return Some(BigInt::from(rows.len()) * rows.first().map_or(0, Vec::len))
        }
        Value::Range(start, end) => return Some((end - start).max(BigInt::from(0))),
        _ => return None,
    };
    Some(length.into())
}

pub fn contains(collection: &Value, needle: &Value) -> Option<bool> {
    Some(match collection {
        Value::List(items) => items.contains(needle),
        Value::Set(items) => items.contains(needle),
        Value::Map(entries) => entries.contains_key(needle),
        Value::Text(text, _) => match needle {
            Value::Char(c) => text.contains(*c),
            _ => return None,
        },
        Value::Range(start, end) => match needle {
            Value::Int(n) => n >= start && n < end,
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
        ("__pack_chars", [V::List(chars)]) => {
            let mut text = String::with_capacity(chars.len());
            for ch in chars.iter() {
                let V::Char(ch) = ch else {
                    return Err(ctx.error(site, "type", "expected characters").into());
                };
                text.push(*ch);
            }
            return Ok(V::Text(text.into(), None));
        }
        ("__join_text", [V::List(parts), V::Text(separator, _)]) => {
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
        ("__slice_text", [V::Text(text, origin), V::Range(start, end)]) => {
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
        ("__empty_map", []) => return Ok(V::Map(Rc::new(IndexMap::new()))),
        ("__fail", [V::Text(message, _)]) => {
            return Err(ctx.error(site, "requirement", message.as_ref()).into())
        }
        ("__len" | "__dense_len", [v]) => {
            if let Some(n) = size(v) {
                return Ok(V::Int(n));
            }
        }
        ("__empty_set", []) => return Ok(V::Set(Rc::new(IndexSet::new()))),
        ("__grid", [V::List(rows)]) => {
            let mut output = Vec::with_capacity(rows.len());
            let mut width = None;
            for (y, row) in rows.iter().enumerate() {
                let V::List(cells) = row else {
                    return Err(ctx
                        .error(site, "type", "grid requires a list of lists")
                        .into());
                };
                if let Some(expected) = width {
                    if cells.len() != expected {
                        return Err(ctx
                            .error(
                                site,
                                "requirement",
                                format!(
                                    "grid row {y} has width {}, expected {expected}",
                                    cells.len()
                                ),
                            )
                            .into());
                    }
                }
                width = Some(cells.len());
                output.push((**cells).clone());
            }
            return Ok(V::Grid(Rc::new(output)));
        }
        ("__grid_shape", [V::Grid(rows)]) => {
            let width = rows.first().map_or(0, Vec::len);
            return Ok(V::Tuple(vec![
                V::Int(width.into()),
                V::Int(rows.len().into()),
            ]));
        }
        ("__graph_storage", [V::Map(adjacency)]) => return Ok(V::Graph(adjacency.clone())),
        ("__adjacency", [V::Graph(adjacency)]) => return Ok(V::Map(adjacency.clone())),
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
        ("push" | "__push", Value::List(items), [value]) => {
            Rc::make_mut(items).push(value.clone());
            Ok(Value::Unit)
        }
        ("pop_last" | "__pop_last", Value::List(items), []) => {
            Rc::make_mut(items).pop().ok_or_else(|| {
                ctx.error(site, "bounds", "cannot pop the last item of an empty list")
                    .into()
            })
        }
        ("remove" | "__remove", Value::Map(items), [key]) => {
            let index = items.get_index_of(key);
            Ok(Value::Bool(
                index
                    .and_then(|i| Rc::make_mut(items).shift_remove_index(i))
                    .is_some(),
            ))
        }
        ("remove" | "__remove", Value::Set(items), [key]) => {
            let index = items.get_index_of(key);
            Ok(Value::Bool(
                index
                    .and_then(|i| Rc::make_mut(items).shift_remove_index(i))
                    .is_some(),
            ))
        }
        ("add" | "__add", Value::Set(items), [value]) => {
            Rc::make_mut(items).insert(value.clone());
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
