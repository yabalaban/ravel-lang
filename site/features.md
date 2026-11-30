# Language features

Ravel lets a description of the input do several jobs. A grammar can read a file, find tokens in noise, or select a match arm. Once it has produced values, ordinary functions and the standard library do the rest. For a first program you can change step by step, take [the tour](tour.html).

## Grammars

In **Paper folds**, the line `5,3` marks a dot. Name the captures to get a record whose fields you can read as `p.x` and `p.y`. With one unnamed capture, the result is that value itself.

```rl
let point = grammar { x=int "," y=int; }
let vertical = grammar { "fold x=" int; }
```

Choose an operation according to what you know about the input.

| What you know | Write | Result |
|---|---|---|
| The entire text is one point | `"01,2".parse { point }` | A record with `x = 1` and `y = 2` |
| Each line is one point | `input.parse { lines { point } }` | A list of point records in file order |
| A line contains comma-separated integers | `"7,2,9".parse { sep(",") { int } }` | `[7, 2, 9]` |
| Recognizable fragments appear in noise | `"x=-7; y=12".scan { int }` | `[-7, 12]` in encounter order |

A whole-text parse of `01,2oops` with `point` fails at the first `o`. When the text comes from a resource, the diagnostic includes its filename, line, and column. A grammar clause can also turn its captures into a domain value, as in `"pulse(" n=int ")" => Pulse(n);`.

[Run Beacon tape](index.html?example=beacon-tape#playground) · [Text recognition rules](spec.html#7-text-recognition)

## Match

A pattern can ask a grammar to recognize its subject. In this reader, `point(p)` accepts a whole coordinate line. `vertical(k)` accepts `fold x=3` and binds `k` to `3`. Defining `instruction` this way makes it a unary function you can call for every input line.

```rl
let instruction = match {
    point(p) => Mark(p.x, p.y);
    vertical(k) => FoldX(k);
    horizontal(k) => FoldY(k);
}
```

Arms run in order. The first successful pattern selects the body. Paper folds deliberately has no wildcard. Changing `fold x=3` to `fold z=3` produces a match error when execution reaches that line. For a deliberate fallback, write an arm such as `_ => 0;`, as the radio's numeric reader does.

Patterns also unpack values that are already structured. The [assembly interpreter](index.html?example=assembly#playground) combines a constructor pattern with a named match in `Add(dst, read(n))`. The enclosing pattern recognizes the instruction. `read` resolves a literal or register operand once and binds its numeric value to `n`.

Follow the dot at `5,3` in the sample sheet. Folding at `x=3` moves it to `1,3`. Folding at `y=2` moves it to `1,1`, where a mark already exists. Storing the coordinates in a set merges the two marks. The sample has **4** distinct marks after the first fold and **3** at the end.

[Run Paper folds](index.html?example=paper-folds#playground) · [Pattern selection rules](spec.html#6-pattern-selection)

## Standard library

Base types gain their collection operations from the source prelude. In **Signal marker**, `windows(width)` produces complete consecutive windows. A set collapses repeated characters. If a window's set still has `width` members, every character in that window was different.

```rl
let frames = signal.windows(width)
for i in frames.indices() {
    if frames[i].to_set().len() == width { return i + width }
}
```

With `aabccdefghij`, the first distinct four-character window is `cdef`. Its zero-based start is 4. The receiver has consumed **8** characters by its end. At width 7 the answer is **11**. The library builds the windows eagerly, and incomplete tails are omitted.

| To solve this problem | Reach for | Example |
|---|---|---|
| Compare neighboring readings | `adjacent_pairs()` and a `count … where` query | [Depth readings](index.html?example=depths#playground) |
| Transform values, keep order and total them | `map(f)` then `sum(xs)` | [Beacon tape](index.html?example=beacon-tape#playground) |
| Merge points that land on the same coordinate | `to_set()` on a sequence of integer pairs | [Paper folds](index.html?example=paper-folds#playground) |
| Count occurrences by key | `counts[key, default: 0] += 1` on a mutable map | [Map updates in the guide](guide.html#work-with-state) |
| Find the first complete window with distinct elements | `windows(k)`, `indices()` and `to_set()` | [Signal marker](index.html?example=signal-marker#playground) |

The prelude itself is Ravel source. In v0.1, the standard library owns `extension fn` declarations. Here is its `map` extension. In `events.map(reading)`, the receiver supplies `self`, and `reading` supplies `transform`. Each `yield` appends one transformed value to the list built by `collect`.

```rl
export extension fn map(self, transform) {
    collect { for item in self { yield transform(item) } }
}
```

[Run Signal marker](index.html?example=signal-marker#playground) · [Complete standard-library contract](spec.html#8-standard-library-contract) · [Prelude source](https://github.com/yabalaban/ravel-lang/blob/v0.1.0/std/prelude.rl)

## Graph search

Start by asking what a search state must remember. A station name is enough for [Fewest transfers](index.html?example=transfers#playground). In **Tidal causeway**, the same tile has different legal moves at different times. The state is `(position, tide phase)`. Waiting is a move that advances the phase while keeping the position.

```rl
let tree = bfs((0, 0), moves)
let arrivals = (0..3).map(phase => tree.distance_to((finish, phase)))
let times = collect { for case Some(t) in arrivals { yield t } }
```

Every move costs one tick, so BFS gives a minimum time. `distance_to` returns an option. The `for case` loop extracts the reachable arrival times, and `min()` selects the earliest. For `..~~.`, the walker can step onto the first pier in one tick and wait there through tick 3. The two tidal tiles are open on ticks 4 and 5. Arrival takes **6** ticks for **4** tiles of forward travel. Replace the second `~` with `.` and the crossing takes **4** ticks.

For unequal positive costs, use `dijkstra(start, moves, goal: predicate)`. The [turn-cost maze](index.html?example=maze#playground) charges more for a turn than a step. Its result retains tied cheapest routes, so the program can count the tiles on **any** optimal route.

[Run Tidal causeway](index.html?example=tide-crossing#playground) · [Worked examples and inputs](examples.html)
