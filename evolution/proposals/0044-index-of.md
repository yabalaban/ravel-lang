# RE-0044 · Finding an item’s traversal index

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

Finding the first occurrence of a character in a barcode previously required a text-specific loop. Lists and user-defined iterables can answer the same query.

## Behavior

`barcode.index_of('r')` and `index_of(barcode, 'r')` return the zero-based traversal position of the first equal item, or `None` when the iterable ends. For example, `"🍐é🍐".index_of('é')` returns `Some(1)`. Text yields Unicode scalars, maps yield key/value pairs, and sets yield their members in insertion order.

The selection module walks the source once and stops on the first match. Using `enumerate().find(...)` would materialize every pair and require the source to be finite. Only an iterator and item equality are required.

## Verification

The standard-library tests cover duplicates, empty inputs, missing items, Unicode, map entries, sets, ranges, mismatched types and a custom iterable that fails if the search advances past its match.
