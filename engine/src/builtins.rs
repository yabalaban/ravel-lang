//! The storage primitives used by the bundled Ravel standard library.
//! Higher-order functions, traversal and priority queue logic live in the source standard library.
use crate::ast::Range;
use crate::eval::{Context, EvalResult, Value};
use num_bigint::BigInt;
use num_traits::Zero;
use std::rc::Rc;

// Raw spellings never participate in method selection or runtime dispatch.
macro_rules! intrinsics {
    ($($id:ident => $raw:literal),+ $(,)?) => {
        #[derive(Debug, Copy, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        pub enum Intrinsic { $($id),+ }

        impl Intrinsic {
            pub(crate) fn resolve(raw: &str) -> Option<Self> {
                match raw {
                    $($raw => Some(Self::$id),)+
                    _ => None,
                }
            }
        }
    }
}
intrinsics! {
    Cursor => "__cursor",
    Len => "__len",
    Push => "__push",
    PopLast => "__pop_last",
    Remove => "__remove",
    Recognize => "__recognize",
    MatchRegion => "__match_region",
    MatchStep => "__match_step",
    SplitRegion => "__split_region",
    AfterLiteral => "__after_literal",
    RejectRegion => "__reject_region",
    PrintLine => "__print_line",
    Fail => "__fail",
    SliceText => "__slice_text",
    Condition => "__condition",
}
use Intrinsic as I;

impl Intrinsic {
    pub(crate) fn writes_receiver(self) -> bool {
        matches!(self, I::Push | I::PopLast | I::Remove)
    }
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

pub fn invoke(ctx: &mut Context<'_>, name: I, args: Vec<Value>, site: Range) -> EvalResult<Value> {
    use Value as V;
    match (name, args.as_slice()) {
        (I::Condition, [V::Bool(value)]) => Ok(V::Bool(*value)),
        (I::Condition, [V::Int(value)]) => Ok(V::Bool(!value.is_zero())),
        (I::Recognize, [subject, driver, V::Int(pos), V::Bool(whole), some, none]) => {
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
        (I::Cursor, [domain, some, none]) => {
            ctx.storage_cursor(domain.clone(), some.clone(), none.clone(), site)
        }
        (I::SliceText, [value, V::Int(start), V::Int(end)]) => {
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
            Ok(ctx.text(
                Rc::from(&text.bytes[lo..hi]),
                text.origin.as_ref().map(|o| o.shift(lo)),
            ))
        }
        (I::PrintLine, [value]) => {
            let (line, _) = value
                .as_text()
                .ok_or_else(|| ctx.error(site, "type", "print requires display text"))?;
            (ctx.print_line)(&line);
            Ok(V::Unit)
        }
        (I::Fail, [value]) => {
            let (msg, _) = value
                .as_text()
                .ok_or_else(|| ctx.error(site, "type", "fail requires Text"))?;
            Err(ctx.error(site, "requirement", msg.as_ref()).into())
        }
        (I::Len, [v]) => {
            let n = match (v, v.packed_sequence()) {
                (_, Some(text)) => text.len(),
                (V::Array(items), _) => items.len(),
                (V::OrderedMap(entries), _) => entries.len(),
                _ => {
                    return Err(ctx
                        .error(site, "type", format!("invalid arguments to {name:?}"))
                        .into())
                }
            };
            Ok(V::Int(n.into()))
        }
        (_, [V::PatternInput(_), ..]) => crate::grammar::cursor_operation(ctx, name, &args, site),
        _ => Err(ctx
            .error(site, "type", format!("invalid arguments to {name:?}"))
            .into()),
    }
}

pub fn mutate(
    ctx: &mut Context<'_>,
    name: I,
    receiver: &mut Value,
    mut args: Vec<Value>,
    site: Range,
) -> EvalResult<Value> {
    match (name, receiver, args.len()) {
        (I::Push, Value::Array(items), 1) => {
            Rc::make_mut(items).push(args.pop().unwrap());
            Ok(Value::Unit)
        }
        (I::PopLast, Value::Array(items), 0) => Rc::make_mut(items).pop().ok_or_else(|| {
            ctx.error(site, "bounds", "cannot pop the last item of an empty list")
                .into()
        }),
        (I::Remove, Value::OrderedMap(items), 1) => {
            let index = items.get_index_of(&args[0]);
            Ok(Value::Bool(index.is_some_and(|i| {
                Rc::make_mut(items).shift_remove_index(i).is_some()
            })))
        }
        _ => Err(ctx
            .error(
                site,
                "type",
                format!("invalid mutable receiver or arguments to {name:?}"),
            )
            .into()),
    }
}
