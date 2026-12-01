# Features

Look up a language construct by name. Each section shows the syntax, what it returns, and a puzzle that uses it. For step-by-step tasks such as reading a grid or counting repeated values, open [How-to](guide.html).

## Text patterns

A `Pattern<T>` is a value that recognizes text and produces a capture of type `T`. The `pattern` form and `.parse` are defined together in the standard library. A named capture contributes a field to a record. A single unnamed capture returns its value directly.

```rl
let point = pattern { x=int "," y=int; }
let vertical = pattern { "fold x=" int; }
```

| Operation | Example | Result |
|---|---|---|
| Match the whole text | `"01,2".parse { point }` | A record with `x = 1` and `y = 2` |
| Match each line | `input.parse { lines { point } }` | A list of point records in file order |
| Recognize a delimited list | `"7,2,9".parse { sep(",") { int } }` | `[7, 2, 9]` |
| Read space-separated names | `"elm ash".parse { words { ident } }` | `["elm", "ash"]` |
| Split grouped readings | `input.parse { sections { lines { int } } }` | One list of integers per blank-line-separated section |
| Find fragments in noise | `"x=-7; y=12".scan { int }` | `[-7, 12]` in encounter order |

A repeated pattern must consume input on each successful iteration. A whole-text parse of `01,2oops` with `point` fails at the first `o`. Diagnostics for resource text include its filename, line, and column. A pattern clause can construct a value from its captures, as in `"pulse(" n=int ")" => Pulse(n);`.

[Pattern source](https://github.com/yabalaban/ravel-lang/blob/main/std/syntax/pattern.rl) · [Open Beacon tape in the playground](index.html?example=beacon-tape#playground) · [Specification · Text recognition](spec.html#7-text-recognition)

## Match

A match tries its arms in source order. A text pattern in a match arm must recognize the whole subject. In this excerpt from Paper folds, `point(p)` binds the coordinate record to `p`, while `vertical(k)` binds the integer from a crease instruction to `k`.

```rl
let instruction = match {
    point(p) => Mark(p.x, p.y);
    vertical(k) => FoldX(k);
    horizontal(k) => FoldY(k);
}
```

The result is a unary function. If an input such as `fold z=3` matches no arm, the call fails with the offending input. An explicit wildcard such as `_ => 0;` supplies a fallback in a match that returns numbers.

Patterns can also unpack structured values. [Assembly interpreter](examples.html#assembly) combines a constructor and a named match in `Add(dst, read(n))`. The outer pattern recognizes the instruction. The inner match resolves a literal or register operand and binds its numeric value to `n`.

[Match source](https://github.com/yabalaban/ravel-lang/blob/main/std/syntax/match.rl) · [Open Paper folds in the playground](index.html?example=paper-folds#playground) · [Specification · Pattern selection](spec.html#6-pattern-selection)

## Standard library

Collections have value semantics. Assigning one to another binding gives a logical copy. A closure that captures a mutable binding sees its value when called.

The prelude re-exports the collection, ordering, graph, text, and search modules. A function can require a structural concept such as `Iterable<T>`. An `Iterable<T>` supplies `iter()`, which returns a cursor yielding `Some(item)` until it returns `None`. A type with that operation can use `map` without declaring conformance. For example, `events.map(reading)` passes `events` as `self` and `reading` as `transform`. Each `yield` appends one value to the result of `collect`.

```rl
export extension fn map(self: Iterable<_>, _ transform) {
    collect { for item in self { yield transform(item) } }
}
```

A concept can combine requirements from different domains. `RankedKey` admits integers and other types that support both ordering and use as a map key.

```rl
import { Hashable } from "std/collections/concepts.rl"
import { Comparable } from "std/ordering/concepts.rl"

concept RankedKey { Comparable; Hashable }
fn lower(_ a: RankedKey, _ b) { if a < b { a } else { b } }
part 1 = lower(7, 3)
```

The example returns `3`. The default prelude includes both concepts. A module using a custom prelude can import them directly as shown above.

| Operation | Behavior | See it in use |
|---|---|---|
| `xs.adjacent_pairs()` | Pairs each element with its successor | [Depth readings](examples.html#depths) |
| `xs.fold(seed, step)` | Carries a state through the items in order. Empty input returns the seed. | [Dial rotations](examples.html#dial-rotations) |
| `xs.map(f)`, `sum(xs)` | Transforms a sequence in order, or sums its values | [Beacon tape](examples.html#beacon-tape) |
| `xs.to_set()` | Collapses equal elements | [Paper folds](examples.html#paper-folds) |
| `counter(xs)`, `c[key]` | Counts occurrences of hashable items. A missing key reads as zero. | [Signal ranking](examples.html#signal-ranking) |
| `c.items()`, `c.most_common(n)` | Lists distinct item/count pairs in first-seen order, or ranks them by decreasing frequency with stable ties. Omit `n` for all pairs. | [Rank signal IDs](guide.html#rank-signal-ids) |
| `xs.sort()`, `xs.sort(key: f, first: n)` | Returns an ascending stable list. The key and limit are optional; `sort(first: n)` selects the smallest items by their own values. | [Rank signal IDs](guide.html#rank-signal-ids) |
| `counts[key, default: 0] += 1` | Increments a count, inserting a missing key | [How-to · Count repeated values](guide.html#count-repeated-values) |
| `xs.windows(k)` | Produces complete consecutive windows eagerly | [Signal marker](examples.html#signal-marker) |

Use `select` to test a pattern, apply an optional guard, and project a value in one traversal. The example yields `[8, 14]`. Taking two results stops before the last reading. Traversing the selection again starts a fresh cursor.

```rl
let readings = [None, Some(-2), Some(4), Some(7), Some(11)]
part 1 = readings.select { Some(n) where n > 0 => n * 2 }.take(2)
```

For one optional value, use `if case Some(n) = value { … }`. To pull successive values until the first mismatch, use `while case Some(n) = next() { … }`. In both forms the binding belongs to the successful body.

[Open Signal marker in the playground](index.html?example=signal-marker#playground) · [Specification · Standard library](spec.html#8-standard-library-contract) · [Standard library source guide](https://github.com/yabalaban/ravel-lang/blob/main/std/README.md)

## Type declarations

Use `alias` when two names should identify the same type. Here a row of scores goes directly into a grid. The value at column 1, row 0 is 4.

```rl
type Scores = alias Array<Int>
let row: Scores = [2, 4]
let board: Grid<Int> = [row].grid()
part 1 = board[(1, 0)]
```

The standard library uses this same syntax for `List<T>` and `Map<K,V>`. A declaration such as `type Grid<T> = opaque { rows: List<List<T>> }` instead gives the type its own identity. Only the grid module can construct that record or access its rows directly. Its public constructor checks that every row has the same width.

[Array](https://github.com/yabalaban/ravel-lang/blob/main/std/collections/array.rl) · [Map](https://github.com/yabalaban/ravel-lang/blob/main/std/collections/map.rl) · [Set](https://github.com/yabalaban/ravel-lang/blob/main/std/collections/set.rl) · [Grid declaration](https://github.com/yabalaban/ravel-lang/blob/main/std/grid/grid.rl) · [Specification · Types and bindings](spec.html#4-types-and-bindings)

## Function arguments

A bare parameter name is the call-site label. Write `_ local` for a positional argument or `label local` for a different external name. This function takes the reading positionally and names the threshold at the call site.

```rl
fn exceeds(_ reading: Int, above threshold: Int) { reading > threshold }
part 1 = exceeds(12, above: 10)
```

## Graph search

Use `graph` for undirected edges and `digraph` for directed edges. `g.vertices()` includes isolated vertices. `g.arcs()` lists traversable `(from, to)` pairs in vertex order, then neighbor order. An undirected link contributes both directions and a self-loop contributes one pair. For a puzzle whose legal moves depend on the current state, supply a function that produces the neighbors as needed.

| Search | Edge costs | Result used by a puzzle |
|---|---|---|
| `bfs(start, neighbors)` | One step per move | `distance_to(goal)` and `path_to(goal)` return options because a goal can be unreachable. See [Fewest transfers](examples.html#transfers). |
| `dijkstra(start, moves, goal: predicate)` | Positive integer costs | `cost` gives the cheapest goal cost. `states_on_any_best_path()` includes states from tied routes. See [Shortest paths](examples.html#maze). |

In Tidal causeway a tile can be passable now and flooded a tick later. The search state is `(position, tide phase)`. This excerpt looks up the finish in each phase. The selection yields a time for each reachable phase when `min()` traverses it.

```rl
let tree = bfs((0, 0), moves)
let arrivals = (0..3).map(phase => tree.distance_to((finish, phase)))
let times = arrivals.select { Some(t) => t }
```

[Open Tidal causeway in the playground](index.html?example=tide-crossing#playground) · [How-to · Find every tile on a shortest path](guide.html#find-every-tile-on-a-shortest-path)
