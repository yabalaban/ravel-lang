# Features

Ravel programs run on a Rust evaluator, locally and in WebAssembly. The standard library builds text, pattern matching, collections, grids, and graph search on that foundation. Each section links a language feature to the source that implements it. For a first program, start with the [Tour](tour.html).

## Base types and storage

The compiler recognizes six native type names. Four describe scalar values. Two give both the language and its standard library access to collection storage.

| Type | Ravel value or declaration | Semantics |
|---|---|---|
| `Unit` | `()` | One value. A statement such as a one-branch `if` can complete with Unit. |
| `Bool` | `true`, `false` | Conditions require Bool. `and` and `or` short-circuit from left to right. |
| `Int` | `9_223_372_036_854_775_808` | Arbitrary-precision signed arithmetic on both targets. `div` rounds down, so `-1 div 5` is −1 and `-1 % 5` is 4. |
| `Char` | `'λ'` | One Unicode scalar. Indexing `"a🙂"` at 1 returns `'🙂'`. |
| `Array<T>` | `[2, 3, 5]` | An indexed sequence with one element type. The library declares `List<T>` as its transparent alias. |
| `OrderedMap<K,V>` | `var counts: Map<Text,Int> = {}` | Keys must be hashable. Iteration visits entries in insertion order. `Map<K,V>` aliases this storage type. |

`Text` is a library-defined opaque record containing an array of scalars. The evaluator can retain a packed UTF-8 representation and materialize scalar values when needed. Indexing and slicing count scalars, so seeking a position in packed text can require walking the preceding scalars. A slice of a resource retains its origin for later parse diagnostics. The source-defined `Set<T>` stores its members as ordered-map keys with Unit values.

[Text declaration](library-core-text.html) · [Array storage in Rust](https://github.com/yabalaban/ravel-lang/blob/main/engine/src/eval/array.rs) · [Exact arithmetic example](examples.html#integers)

## Records, variants, and generics

A tuple names positions, and an anonymous record names fields. A named record carries the identity of its declaration. A variant adds a constructor tag that a match can inspect. Type parameters let the same declaration carry different payloads.

```rl
type Reading<T> = { sensor: Text, value: T }
type Sample<T> = Missing | Present(Reading<T>)
let sample = Present(Reading { sensor: "west", value: 12 })
part 1 = match sample { Present(r) => r.value; Missing => 0; }
```

Here the compiler infers `Sample<Int>` and the result is **12**. Comparing a `Reading<Int>` with an anonymous record of the same shape is a type error. Importing or re-exporting `Reading` preserves its identity. An `alias` shares the target type’s identity, while an `opaque` record limits access to its fields and constructor to its defining module. Generic applications can nest, including `Grid<Grid<Int>>`.

Two common library types illustrate the distinction. `Range` is a record with integer endpoints. The range `5..8` visits 5, 6, and 7. `Option<T>` is a variant with constructors `Some(T)` and `None`. On an option, postfix `!` calls `unwrap()` and fails if the value is `None`.

The checker unifies the types implied by constructors, operators, call sites, and annotations. It checks generic arity before execution. When context cannot settle the element type of an empty collection, supply an annotation such as `var samples: List<Int> = []`.

[Type and binding rules](spec.html#4-types-and-bindings) · [Type inference](https://github.com/yabalaban/ravel-lang/blob/main/engine/src/check/inference.rs)

## Bindings, functions, and effects

`let` fixes a binding. `var` permits assignment. Arrays and maps have value semantics at every nesting level. In the example below the runtime can share the initial storage, then detach the backing arrays along the updated path when the write occurs.

```rl
let original = [[2, 3]]
var edited = original
edited[0][1] = 9
part 1 = (original[0][1], edited[0][1])
```

The result is **(3, 9)**. A closure captures a binding, so it sees subsequent assignments to a captured variable. A closure written as `{ (a, b) => a + b }` takes two arguments. To unpack a tuple argument, write `{ ((a, b)) => a + b }`. The same syntax works in a trailing call such as `xs.map { ((a, b)) => a + b }`. A block returns its final expression. A trailing statement semicolon discards that value.

When a closure omits its parameter list, `$0`, `$1`, and later placeholders refer to its arguments. For instance, `{ $0[1] }` extracts the second entry from the tuple supplied as its first argument.

Each parameter name doubles as its call label. For example, `difference(5)` and `difference(a: 5)` pass the same value to `a`. Direct calls accept positional arguments followed by named arguments in any order. You can omit parameters with defaults. A wildcard or destructuring pattern takes a positional argument. Tuple unpacking supplies positionals and record unpacking binds by name. A record with extra fields can be unpacked when it covers every required parameter still unbound.

```rl
fn difference(a: Int, b: Int = 1) { a - b }

part 1 = difference(5)
part 2 = difference(b: 2, a: 5)
part 3 = difference(..{ a: 5, b: 2, note: "example" })
let subtract = difference
part 4 = subtract(..(5, 2))
```

Defaults evaluate when their declaration executes. A function value such as `subtract` takes its full positional argument list. Pattern recognition restricts effects inside grammar projections. Project callbacks can update captured variables in ordinary calls.

A method that updates its receiver declares `var self`. The caller must supply a writable place. Here the copy keeps its original value while the method updates the score in the list.

```rl
type Score = { points: Int }
extension fn add(var self: Score, by: Int) {
    self.points += by
}

var scores = [Score { points: 5 }]
let original = scores
scores[0].add(by: 3)
part 1 = (original[0].points, scores[0].points)
```

The answer is **(5, 8)**. The method belongs to `Score` and travels with the type. An extension on a type from another module is available where it is declared or explicitly imported by name.

[Writable places](https://github.com/yabalaban/ravel-lang/blob/main/engine/src/eval/places.rs) · [Effect checking](https://github.com/yabalaban/ravel-lang/blob/main/engine/src/check/effects.rs)

## Concepts and traversal

A `concept` gives a name to the operations a caller may rely on. A type satisfies it structurally. `Iterable<Item>` requires an `iter()` method that returns a zero-argument function yielding `Option<Item>`. Each pull returns `Some(item)` or signals exhaustion with `None`. Calling `iter()` again starts a fresh traversal.

```rl
concept Readings { Countable; Iterable<Int> }
fn summary(xs: Readings) { (xs.len(), sum(xs)) }
part 1 = summary(5..8)
```

The answer is **(3, 18)**. The checker verifies both requirements at the call site and records which methods supply them. A type can supply its own methods with `extension fn`. For native storage, the concepts in `std/core/concepts.rl` import their fallback methods from the access module. You can also extend an array, an imported type, or a concept in a project. Import that extension by name to use it in a different module. Operator and type-formation requirements also work. For example, `Hashable` requires that `OrderedMap<Self, Unit>` can be formed.

A `for` loop consumes a traversal. `collect` builds a list, and each `yield` appends to it. `map`, `filter`, and `windows` produce lists. `select` uses match arms to produce a lazy view, so `take(4)` can stop after four accepted items. `fold` carries state through the sequence. `any` and `all` stop as soon as the answer is known. Stable `sort(first: n)` computes a key once per visited item and bounds its heap by the requested prefix size. A zero limit skips traversal entirely.

For frequencies, `counter(xs).most_common(3)` counts hashable items in one pass, then ranks the distinct keys by frequency. Equal counts keep first-seen order. The counter uses the same bounded ranking algorithm as `rank(order { descending key }, first: 3)`.

[Counter](library-collections-counter.html) · [Collection concepts](library-core-concepts.html) · [Stable ordering](library-ordering-sort.html) · [Run-length packet stream](examples.html#packet-stream)

## Text patterns

A `Pattern<T>` is a first-class recognizer. A clause describes what to consume and what to return. Named captures build a record, and a projection after `=>` can construct another type. Bind a pattern once, compose it into another, or use it in a match arm.

```rl
let point = pattern { x=int "," y=int; }
let points = "01,2\n-3,4".parse { lines { point } }
part 1 = points.map { p => p.x + p.y }
```

The result is **[3, 1]**. A whole-text parse requires complete consumption. `scan` finds successive nonoverlapping matches in surrounding text. `sep`, `many`, `words`, `lines`, and `sections` compose recognizers over bounded regions. A successful repeated step must advance the cursor. An empty match during repetition raises a grammar error.

The parser compiles recognition clauses into read-only drivers. The library defines the combinators in Ravel and calls Rust for bounded input operations. On failure the engine tracks the furthest mismatch and combines expectations there. Running the point pattern on `01,2oops` as a whole input reports the suffix, even though both integer captures succeeded.

[Pattern implementation](library-core-pattern.html) · [Recognition engine](https://github.com/yabalaban/ravel-lang/blob/main/engine/src/grammar.rs) · [Beacon tape](examples.html#beacon-tape)

## Match and control flow

`match` evaluates its subject once. Each arm tries its pattern, binds local names, and then evaluates its optional `where` guard. The first successful arm supplies the result. Without a subject, the same form creates a unary function.

```rl
let point = pattern { x=int "," y=int; }
let height = match {
    point(p) where p.y > 0 => p.y;
    _ => 0;
}
part 1 = ["1,4", "noise", "2,-3"].map(height)
```

Only the first string passes the guard, giving **[4, 0, 0]**. Removing the wildcard makes an unmatched input fail at runtime. A constructor, tuple, record, or text recognizer can supply a subpattern. Use `if case` for one conditional binding, `while case` for a succession of matches, and `for case` to skip nonmatching elements. Use a `count` or `sum` query when you only need a total, as in `count n in 0..10 where n % 2 == 0`. The assembly example uses nested patterns to read operands and dispatch instructions in one arm.

[Match declaration](library-core-match.html) · [Pattern selection rules](spec.html#6-pattern-selection) · [Assembly interpreter](examples.html#assembly)

## Extending syntax

A `syntax` declaration describes Ravel **source tokens**. A `pattern` describes **text values during execution**. This distinction matters when a user wants to write a literal directly in their program. The tariff in the examples uses the following repeated source clause.

```rl
type Band = { units: Int, price: Int }
syntax tariff {
    rows=many { "band" size=expr "at" price=expr ";" => Band { units: size, price: price }; }
    => rows;
}
part 1 = tariff { band 10 at 5; band 20 at 3; }.len()
```

The result is **2**. Quoted tokens give the form its spelling. Each `expr` capture parses a caller expression. The expansion uses the defining module’s `Band` constructor, even when another module imports the syntax. Other fragments capture identifiers, writable places, blocks, statements, and pattern arms. A captured block can run conditionally or repeatedly.

The Rust parser reads visible declarations while loading modules, recognizes their clauses, and lowers an invocation into a spanned expression for checking. The prelude uses the same machinery to expose `graph`, `digraph`, `match`, and `pattern`. A project can export its own forms through ordinary module imports.

[Syntax fragments](library-core-fragments.html) · [Syntax lowering](https://github.com/yabalaban/ravel-lang/blob/main/engine/src/syntax/clauses.rs) · [Metered billing](examples.html#metered-billing)

## Grids and graph search

Grids and graphs are available directly in a normal Ravel program. Their types and algorithms live in the standard library. `Grid<T>` owns rectangular rows and validates their widths at construction. Indexing at `(x, y)` selects row `y` and column `x`. `Direction` supplies turns and a step vector. `only_position` enforces that exactly one cell contains the requested value.

`graph` and `digraph` lower their literal syntax into a builder. The graph stores an ordered map from vertices to ordered neighbor sets, so duplicate edges collapse and traversal order is reproducible. Constructors also accept vertices and edges computed at runtime.

| Search | What you supply | What the library does |
|---|---|---|
| `bfs(start, neighbors)` | A function returning adjacent states | Visits one frontier at a time. Records distances and the first parent so it can reconstruct a shortest path. |
| `dijkstra(start, moves, goal: pred)` | Weighted moves with positive integer costs and a goal predicate | Uses a binary heap with stable tie order. Tracks all equally cheap predecessors and all goals tied at the best cost. |
| `try_dijkstra(…)` | The same callbacks | Returns `None` when there is no reachable goal. Invalid weights still fail when expanded. |

Callbacks let the search operate on an implicit graph. In the maze, the state is `(position, facing)` because arriving at the same tile from another direction changes the next turn cost. In the tidal crossing, the state includes time modulo three. Both solve the problem without allocating the full graph in advance.

[Grid source](library-grid-grid.html) · [Graph source](library-graph-graph.html) · [BFS](library-graph-bfs.html) · [Dijkstra](library-graph-dijkstra.html) · [Shortest paths example](examples.html#maze)

## Choosing what a value prints

A program can return the same value as structured data, a label for the reader, or text for diagnostics. The type owner chooses each representation.

```rl
type Ticket = opaque { number: Int }
extension fn encode(self: Ticket) { { id: self.number } }
extension fn display(self: Ticket) { "#\(self.number)" }
extension fn debug(self: Ticket) { "Ticket(\(self.number))" }

let ticket = Ticket { number: 7 }
part 1 = ticket
part 2 = "Admit \(ticket)"
part 3 = "\(debug: ticket)"
```

The first answer is a record with an integer field `id`. The next two are the strings **Admit #7** and **Ticket(7)**. Interpolation evaluates expressions once, left to right. Write `\\(` to print a literal `\(`.

| Intent | Request | Result for this ticket |
|---|---|---|
| Project once | `encode(ticket)` or `ticket.encode()` | A record containing `id` |
| Format for a reader | `display(ticket)` or `"\(ticket)"` | `#7` |
| Request diagnostic text | `debug(ticket)` or `"\(debug: ticket)"` | `Ticket(7)` |

A part recursively encodes the projected value, including elements inside lists and maps. Automatic output uses public, read-only methods declared alongside the type. The checker rejects an encoder that returns itself, a function or an opaque value with no encoder. A formatter must return `Text`. The [Tour example](tour.html#modules-and-output) lets you edit the three methods in a separate file.

Lists and public records already support structural output when their contents do. A set encodes as its members in insertion order, a grid as rows, and a range as a record with `start` and `end`. Each type defines these choices in Ravel. The [output concepts](library-core-output.html) let generic functions request the same capabilities. The debugger samples stored values directly, so pausing never runs a formatter.

## Modules, resources, and diagnostics

Declarations are public by default. In a module containing the following code, callers can import `next`. The helper `step` stays private.

```rl
local let step = 2
fn next(n: Int) { n + step }

part 1 = next(40)
```

The answer is **42**. Keep the declarations in `steps.rl` and the part in `main.rl` to try this across files. Add `import { next } from "./steps.rl"` above the part. Importing `step` would be a compile error.

The same rule applies to types, methods, syntax, concepts and variables. Imported variables reflect updates by the defining module, and callers can only read them. An ordinary import stays in the module. Write `export import { next } from "./steps.rl"` to pass the name on to callers.

The compiler loads the entry file, the prelude, and their reachable imports. Each module has its own declarations. Imports select exported names, including syntax and concepts. A relative path resolves from the declaring file. A path starting with `std/` resolves from the library root. An import cycle, missing export, or incompatible type stops compilation.

`#resource("input.txt")` reads a UTF-8 value from the host’s resource bundle when execution reaches the directive. The CLI and browser both supply that bundle. Editing the input can reuse the compiled program. Execution is sequential. The language has no networking, threads, or asynchronous tasks. Only the entry module can declare numbered parts, and the host receives them in declaration order.

Failures discard partial answers. Static diagnostics point at the source construct. A runtime bounds or key failure points at the invoking operation. For resource-backed recognition failures the engine can show both the Ravel source location and a separate data span with the filename, line, column, and expected input. For an optional map read, `lookup(key)` returns an `Option`. A default subscript such as `counts[k, default: 0]` evaluates the fallback only for an absent key.

[Module loader](https://github.com/yabalaban/ravel-lang/blob/main/engine/src/lib.rs) · [Diagnostic contract](spec.html#9-failure-and-diagnostics)

## How the standard library fits together

The [prelude](library-prelude.html) uses `export import` to select which names are available automatically. [Core](library.html) wraps Rust storage and recognition operations and defines the common types and concepts. All higher layers use the same extension, import and syntax rules as project files. For example, [repetition](library-patterns-repetition.html) decides when a separator commits to another item, and [sorting](library-ordering-sort.html) and [Dijkstra](library-graph-dijkstra.html) share a [binary heap](library-ordering-heap.html) written in Ravel.

## Native execution, WebAssembly, and debugging

Both compiler hosts load the same Ravel library sources and build the same checked program. Where the compiler runs and what it emits are separate choices.

| Stage | What happens |
|---|---|
| Parse and check | Rust tokenizes the reachable modules, lowers syntax, resolves declarations, and checks types and effects. The checked program carries the resolved method calls and concept implementations. |
| Run locally | The CLI evaluates the checked program against the supplied resources. Exact integers stay arbitrary precision throughout evaluation. |
| Build a Wasm executable | The emitter serializes the checked program and embeds it in a freestanding evaluator module. Its start function installs the program data. The result has zero host imports. |
| Run in a browser | The compiler itself runs as Wasm. The JavaScript adapter passes UTF-8 bundles through linear memory and reads tagged results. Integer answers cross the boundary as decimal strings. |
| Debug | The browser debugger replays the interpreter with the current source and input. Step advances to a project statement. Continue uses file-and-line breakpoints. A pause exposes the source position and local bindings. |

The CLI and browser compiler can produce modules that a host runs repeatedly with different inputs using a fresh instance each time. The conformance suite checks native execution, native-built Wasm, and browser-built Wasm against the same expected results and diagnostics.

[Wasm emitter](https://github.com/yabalaban/ravel-lang/blob/main/src/wasm.rs) · [Executable runtime](https://github.com/yabalaban/ravel-lang/blob/main/runtime/src/lib.rs) · [Host API](embedding.html) · [IDE](ide.html)
