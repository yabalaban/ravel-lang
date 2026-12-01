# RE-0015 · Library-defined ordering

| | |
|---|---|
| Status | Accepted |
| First tagged release | Pending |

A caller can build an order inline, bind it once, or supply a custom comparison.

```rl
let by_name = order { descending row => row.name }
let top = rows.rank(by_name, first: 3)
let grouped = rows.rank(order { row => row.name using before })
```

Three delimited clauses in the ordering module construct an ordinary record containing the key and comparison functions. Ascending and descending use the checked ordering operation, including [type-owned comparisons](0017-ordering-and-unwrap.md). A caller-supplied comparison must define a strict weak ordering. Two keys are equivalent when neither precedes the other. Encounter order breaks ties.

Existing sort overloads and rank share one heap implementation. It caches one key per visited item and retains at most the requested prefix. A zero limit skips traversal and key evaluation. Counter ranking uses this form for both directions. Cases Rank01–03 exercise text keys, bounded ties, user-defined equivalence and key evaluation counts.
