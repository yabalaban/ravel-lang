//! The storage primitives used by the bundled Ravel standard library.
//! Higher-order functions, traversal and priority queue logic live in prelude.rl.
use crate::ast::Range;
use crate::eval::{Context, EvalResult, Value};
use indexmap::{IndexMap, IndexSet};
use num_bigint::BigInt;
use std::rc::Rc;

pub fn primitive(name: &str) -> bool {
    matches!(
        name,
        "__len"
            | "__contains"
            | "__indices"
            | "__grid"
            | "__contains_pos"
            | "__only_position"
            | "__neighbors"
            | "__set"
            | "__empty_map"
            | "__fail"
            | "__push"
            | "__pop_last"
            | "__add"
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

fn inside(rows: &[Vec<Value>], position: &Value) -> Option<bool> {
    let Value::Tuple(pair) = position else {
        return None;
    };
    let [Value::Int(x), Value::Int(y)] = pair.as_slice() else {
        return None;
    };
    let Some(row) = usize::try_from(y).ok().and_then(|index| rows.get(index)) else {
        return Some(false);
    };
    Some(usize::try_from(x).is_ok_and(|index| index < row.len()))
}

pub fn invoke(
    ctx: &mut Context<'_>,
    name: &str,
    args: Vec<Value>,
    site: Range,
) -> EvalResult<Value> {
    use Value as V;
    match (name, args.as_slice()) {
        ("__empty_map", []) => return Ok(V::Map(Rc::new(IndexMap::new()))),
        ("__fail", [V::Text(message, _)]) => {
            return Err(ctx.error(site, "requirement", message.as_str()).into())
        }
        ("__len", [v]) => {
            if let Some(n) = size(v) {
                return Ok(V::Int(n));
            }
        }
        ("__indices", [v @ (V::List(_) | V::Text(_, _))]) => {
            return Ok(V::Range(0.into(), size(v).unwrap()));
        }
        ("__contains", [v, key]) => {
            if let Some(found) = contains(v, key) {
                return Ok(V::Bool(found));
            }
        }
        ("__set", [v]) => {
            let items: IndexSet<_> = ctx.iter(v, site)?.into_iter().collect();
            return Ok(V::Set(Rc::new(items)));
        }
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
        ("__contains_pos", [V::Grid(rows), position]) => {
            if let Some(found) = inside(rows, position) {
                return Ok(V::Bool(found));
            }
        }
        ("__only_position", [V::Grid(rows), target]) => {
            let mut found = None;
            for (y, row) in rows.iter().enumerate() {
                for (x, cell) in row.iter().enumerate() {
                    if cell == target {
                        if let Some((px, py)) = found {
                            return Err(ctx.error(site,"requirement",format!("only_position found {target:?} at both ({px},{py}) and ({x},{y})")).into());
                        }
                        found = Some((x, y));
                    }
                }
            }
            let (x, y) = found.ok_or_else(|| {
                ctx.error(
                    site,
                    "requirement",
                    format!("only_position found no cell equal to {target:?}"),
                )
            })?;
            return Ok(V::Tuple(vec![V::Int(x.into()), V::Int(y.into())]));
        }
        ("__neighbors", [V::Graph(adjacency), vertex]) => {
            let adjacent = adjacency.get(vertex).ok_or_else(|| {
                ctx.error(site, "key", format!("unknown graph vertex {vertex:?}"))
            })?;
            return Ok(V::List(Rc::new(adjacent.iter().cloned().collect())));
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
