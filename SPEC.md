# Ravel language specification v0.1.0

This specification defines Ravel v0.1.0. Sections 1–10 define the language and its host boundary. Section 11 defines the executable conformance tests. The post-release additions in §8 describe the current `main` toolchain, including standard-library extension call forms and inferred type holes in annotations.

## 1. Compilation unit

| Input | Rule |
|---|---|
| Entry | One case-sensitive path to an `.rl` module. Only this module may declare parts. |
| Sources | A finite map of paths to UTF-8 modules. Imports select exported declarations by name. Importing a variant type also imports its constructors. |
| Standard library | Supply the versioned `std/` tree as **Ravel source** to the compiler on both targets. Implicitly import the exports of `std/prelude.rl` into each project module. The prelude and its dependencies use explicit imports. |
| Resources | A separate map of paths to UTF-8 text, supplied at **run time**. Changing an input file does not require recompilation. |
| Targets | A native runner and a browser-hosted compiler that emits executable WebAssembly (§10). |
| Capabilities | Sequential evaluation with bundled input. No network, threads, async operations, dynamic loading, or ambient file access. |

1. Resolve import and resource paths relative to the declaring file. An import starting with `std/` resolves from the library root. Use slash separators; collapse `.` and `..`. Reject absolute paths, backslashes, empty names, root escapes, project definitions under `std/`, and duplicate canonical paths.
2. Load the dependency graph reachable from the entry and prelude. An import cycle, missing source, invalid UTF-8 source, unknown export, or duplicate imported name is a static error. A missing resource is a runtime error only if its directive executes.
3. Type-check before executing any module. Initialize the prelude first, then imports depth-first in written order, once per canonical module. Within each module evaluate value initializers and statements in source order. Types and function signatures are in scope throughout the module. An initializer reading a still-uninitialized module binding fails.
4. Each `part N = expr` has a unique positive label. Evaluate it at its declaration. On success return the parts in declaration order. On failure return one diagnostic and discard all part results. A module without parts is valid.

## 2. Lexical rules

| Token | Definition |
|---|---|
| Identifier | ASCII letter or underscore, followed by ASCII letters, digits or underscores. Names are case-sensitive. A lone `_` is reserved. |
| Integer | Decimal digits, optionally separated by single underscores between digits. Leading zeros are decimal. The sign is a separate source token. |
| Text / Char | Double-quoted text / single-quoted Unicode scalar. Escapes: `\\`, escaped delimiter, `\n`, `\r`, `\t`, `\u{H…}` (1–6 hex digits identifying a scalar). Raw line endings and invalid escapes are errors. |
| Layout | Space, tab, LF and CRLF. A `//` comment ends before the next line ending or EOF. Longest token wins. A file may start with a UTF-8 BOM; ignore it in source. Resource text preserves it. |
| Namespaces | Uppercase initial for nominal types and constructors. Lowercase or underscore initial for declared values. Type and value names resolve separately. |

Reserved words: `import from export type let var fn extension part return if else while for case in break continue yield collect match grammar expect true false and or not div where`. Quantifier names, grammar combinators, graph forms, and `default` are contextual in the productions below. Thus `sum` in `.map(sum)` is an ordinary value.

Separate statements with a newline or semicolon; the closing brace or EOF ends the last statement. Ignore newlines within parentheses or brackets, after an unfinished operator or arrow, before a chained dot, and within grammar sequences. Blank lines separate nothing. Each grammar or match clause has its **own mandatory final semicolon**, including the last clause. A newline cannot terminate a clause. A semicolon between ordinary statements discards the preceding value; a semicolon terminating an arm belongs to the arm.

## 3. Concrete syntax

EBNF uses `[x]` for optional text, `{x}` for repetition, and quoted terminals. `csv(X)` is one or more comma-separated X with an optional trailing comma. `name`, `integer`, `string`, and `character` denote §2 tokens. Statement separators follow §2 and are elided below. Infix precedence is specified after the productions.

```ebnf
module      = { importDecl }, { top } ;
importDecl  = "import" "{" csv(name) "}" "from" string ;
top         = "export" (typeDecl | fnDecl | letDecl | extDecl) | typeDecl | extDecl
            | "part" integer "=" expr | stmt ;
typeDecl    = "type" name ["<" csv(name) ">"] "="
              ( "{" csv(fieldType) "}" | ctor { "|" ctor } ) ;
fieldType   = name ":" ty ;
ctor        = name ["(" csv(ty) ")"] ;
ty          = "_" | name ["<" csv(ty) ">"] | "{" csv(fieldType) "}"
            | "(" ty "," csv(ty) ")" | "fn" "(" [csv(ty)] ")" "->" ty ;
fnDecl      = "fn" name "(" [csv(param)] ")" ["->" ty] block ;
extDecl     = "extension" fnDecl ;
param       = pat [":" ty] ;
letDecl     = "let" param "=" expr ;
stmt        = letDecl | fnDecl | "var" name [":" ty] "=" expr
            | "expect" pat "=" expr | assign | expr
            | "for" ["case"] pat "in" expr block | "while" expr block
            | "return" expr | "break" | "continue" | "yield" expr ;
block       = "{" { stmt } "}" ;
assign      = place ("=" | "+=" | "-=") expr ;
place       = name { "." name | subscript } ;
subscript   = "[" expr ["," "default" ":" expr] "]" ;
```

```ebnf
expr        = lambda | infix ;
lambda      = (name | "(" [csv(param)] ")") "=>" (expr | block) ;
infix       = prefix { binop prefix } ;
binop       = "*" | "div" | "%" | "+" | "-" | ".." | "==" | "!="
            | "<" | "<=" | ">" | ">=" | "in" | "and" | "or" ;
prefix      = ("-" | "not") prefix | atom { suffix } ;
suffix      = "(" [csv(arg)] ")" | "." name | subscript | "!"
            | "." ("parse" | "scan") "{" seq "}"
            | "{" param "=>" expr "}" ;
arg         = [name ":"] expr ;
atom        = literal | name | "()" | "(" expr ")" | "(" expr "," csv(expr) ")"
            | "[" [csv(expr)] "]" | "{" [csv(field)] "}" | name "{" csv(field) "}"
            | ifExpr
            | "collect" block | matchExpr | grammarExpr | query | graphExpr
            | "#resource" "(" string ")" ;
ifExpr      = "if" expr block ["else" (block | ifExpr)] ;
field       = name ":" expr ;
literal     = integer | string | character | "true" | "false" ;
matchExpr   = "match" [expr] "{" arm { arm } "}" ;
arm         = pat "=>" (assign | expr | block) ";" ;
query       = ("count" | "any" | "all") pat "in" expr "where" expr
            | "sum" expr "for" pat "in" expr ["where" expr] ;
graphExpr   = ("graph" | "digraph") "{" {expr [("--" | "->") expr] ";"} "}" ;
```

After a dot, recognize the parse/scan suffix when its name is followed by a grammar body. A brace following a header starts its body. Recognize a nominal record literal only for an uppercase type followed by field initializers. A bare brace in an expression is a record or empty map; in an arm or lambda body, an empty brace or a brace containing statements is a block. A trailing closure requires an immediate parameter and arrow and cannot consume the enclosing match arm list or loop/conditional body. Use parentheses to pass a trailing closure inside such a header. Tuple parameters in a trailing closure destructure **one** argument; an ordinary lambda `(a,b) => e` takes **two**. For an empty map in a block-body position write `({})`.

```ebnf
pat         = "_" | name | literal | "-" integer | "()"
            | "(" pat "," csv(pat) ")" | "{" csv(name) "}"
            | "[" [pat {"," pat} ["," ".." pat] | ".." pat] "]"
            | name "(" [csv(pat)] ")" ;
grammarExpr = "grammar" "{" rule { rule } "}" ;
rule        = seq ["=>" expr] ";" ;
seq         = term { term } ;
term        = [name "="] (string | name | "(" seq ")" | comb) ;
comb        = ("many" | "line" | "lines" | "section" | "sections" | "words")
              "{" seq "}" | "sep" "(" string ")" "{" seq "}" ;
```

| Binding strength, high to low | Operations | Association |
|---|---|---|
| Postfix | call, field, subscript, unwrap, trailing closure, parse, scan | left |
| Prefix | unary minus, `not` | right |
| Product / sum | `* div %`, then `+ -` | left at each level |
| Range | `..` | one per expression level |
| Comparison | `== != < <= > >= in` | one per level; use parentheses to combine |
| Boolean | `and`, then `or` | left at each level |
| Lambda | `=>` | right |

## 4. Types and bindings

| Type or operation | Normative rule |
|---|---|
| Unit, Bool, Int, Char, Text | Unit has one value `()`. Int has arbitrary precision on both targets. Text indexes Unicode scalars. Equality uses exact scalar sequences, with no normalization. |
| Tuple, anonymous record | Tuple slots are ordered; record fields form an exact set of unique name/type pairs. Field order has no effect on record type or equality. |
| Named record, variant | Every declaration introduces a fresh type. Variant values carry a tag and the declared payloads. Importing a type preserves its identity. |
| Generics | Type parameters bind throughout their declaration. Check arity statically. Applications are invariant and nest to arbitrary finite depth, including `Grid<Grid<Int>>`. |
| Equality | Require equal operand types supporting equality. Compare records, tuples, variants, lists and grids recursively; grid dimensions participate. Sets compare membership; maps compare associations. An anonymous record and a named record cannot be compared. Functions and grammars have no equality. |
| Keys | Int, Bool, Unit, Char, Text, tuples, records and variants are hashable if all components are hashable. Equal keys must hash alike. Source locations never affect equality or hashing. |
| Ordering | Int compares numerically; Char by scalar value; Text lexicographically by scalars. Ordered comparisons require the same ordered type. |
| Scope | Lexical, with shadowing across scopes. Duplicate declarations within a namespace and scope are errors. Imported names obey the same rule. A prelude name may be shadowed in a project module. |
| Inference | Generate type and operation constraints from the body. Unify types including occurs-check. Generalize free type variables of immutable syntactic values that are absent from the enclosing type environment. Each use instantiates independently. |
| Value restriction | Immutable literals, constructors of syntactic values, lambda, named match and grammar values are syntactic values. Captured cells, mutable bindings, and call results remain monomorphic. Recursive references have one type inside their definition. |
| Overloads | Use receiver, arguments and expected result to select one applicable declaration. A shared spelling does not imply a common interface. Reject remaining ambiguity and unconstrained empty collections; the author may annotate. |
| Function calls | Require exact arity. Arguments evaluate once in source order. Explicit labels match formal parameter names at those positions. Standard-library extensions with reduced call forms follow §8. A bound method evaluates its receiver once. |

In value and function annotations, each `_` represents a fresh inferred type. For example, `self: Counter<_>` requires the nominal counter type and lets its use constrain the key. Nominal type declarations must fully specify their field and payload types. Annotations are constraints and introduce no conversions. A function parameter pattern must match at every call or execution fails. Function types distinguish arities: fn((Int,Int)) takes one pair when followed by a result arrow, while fn(Int,Int) takes two arguments. No implicit casts. Type mismatch, unresolved names, writes through an immutable binding and unsupported operations are static errors. A type such as `Box<T>` may recursively contain values through variants or collections; each constructed runtime value is finite.

## 5. Evaluation and state

1. Evaluation is eager, left to right. `and` and `or` short-circuit. Conditions require Bool. `if` with an `else` unifies the result types. A one-branch `if` discards its body result and yields Unit.
2. A block returns its final expression; a block ending with a statement or an explicit statement semicolon returns Unit. `return` exits the nearest function. Assignments yield Unit.
3. `let` and `expect` require successful binding. Variables are mutable only when declared `var`. Copying a collection gives an independent logical value at every depth. Implementations may share storage. Closures capture lexical **bindings**; a captured variable is read at call time.
4. Lists, Text and grids use zero-based indexing. Bounds errors identify the index and bounds. A grid index is an integer pair; coordinate addition adds components. Text is immutable.
5. Read `d[k]` requires an existing key. Read `d[k, default: e]` evaluates `e` only on a miss and never inserts. Plain assignment inserts or replaces. A compound update resolves the place and key once, reads or evaluates its default, evaluates the right operand, then stores. Replacing a key retains its iteration position.
6. Loops iterate a snapshot and introduce fresh bindings per iteration. Lists, text and ranges iterate in order, sets in insertion order, maps as insertion-ordered key/value pairs. `a..b` includes a and excludes b; it is empty when b ≤ a. `break` and `continue` target the nearest loop within the current function.
7. `collect` creates an eager list. `yield` appends once to the nearest enclosing collect in the current function. A query evaluates its domain once. Count includes repeated occurrences; sum adds Int terms. Empty count and sum yield 0; empty any and all yield false and true. Any and all short-circuit. Ordinary iteration requires a matching pattern; `for case` skips mismatches.
8. For nonzero b, `a div b` is floor division and `a % b = a - b*(a div b)`. Zero divisors fail. Int addition, subtraction, negation and multiplication preserve exact results. Unwrap `Some(x)!` yields x; `None!` fails.

## 6. Pattern selection

| Pattern | Test and bindings |
|---|---|
| `_`, lowercase name | Accept any value of the inferred type. A name binds once; repeated binders in one pattern are invalid. |
| Literal, tuple, record | Test the literal, match corresponding tuple slots, or bind named fields. A record pattern can select fewer fields than the subject contains. |
| `[]`, `[a,b]`, `[a,..xs]` | Match an empty list, exact length, or a prefix and remaining list. |
| `Tag`, `Tag(p,…)` | Check nominal variant tag and match payloads. Arity is static. |
| `g(p)` for a grammar | Require a whole-text match, then match p against the capture. A grammar with Unit output permits `g()`. |
| `f(p)` for a named match | Evaluate f on the subject once, then test p on its result. If f aborts, propagate the error. |

1. Evaluate the subject once and test arms top to bottom. Each arm gets fresh bindings. Commit to the first full match. A body failure aborts the run. With no matching arm, fail at the match; a wildcard is always explicit.
2. `match { … }` constructs a unary function implementing the same dispatch. A compiler must accept non-exhaustive matches; the missing case fails only when reached.
3. Pattern tests and grammar projections may read captured state. They may compute using fresh local storage. They may never write a pre-existing cell, issue output, or read a host resource. Check effects transitively; reject a call in pattern position unless its effects can be proven safe. An arm body outside pattern evaluation uses ordinary effect rules.

## 7. Text recognition

A recognizer starts at a scalar boundary inside a bounded text region. Its outcomes are **match** (new cursor and value), **mismatch** (furthest position and expectations), and **fatal error**. Only mismatch permits another alternative. Whole-region recognition requires the cursor to reach the region end.

| Form | Consumes | Produces |
|---|---|---|
| Quoted text | Exact scalars, including spaces | No capture |
| `int` | Optional ASCII + or -, then one or more ASCII digits; greedy | Exact decimal Int |
| `ident` | Identifier shape from §2; keywords permitted in input data | Text |
| `hspace` | One or more spaces or tabs | No capture |
| `rest` / `chars` | Remaining region | Text / List<Char> |
| `a b` | a followed by b | Positional captures: zero → Unit, one → value, several → tuple |
| `x=a y=b` | Same sequence | Record with named fields. Omitted punctuation produces no fields. Reject duplicate names, binding a noncapturing term, or mixing named and positional captures. |
| `seq => expr;` | seq | Result of expr with clause bindings in scope. All clause result types must unify. |
| `many { p }` | Greedy consecutive p | List of values; stops at first mismatch |
| `sep(",") { p }` | Zero or more p separated by a nonempty literal | List. Once a separator matches, require the next item or make the entire sequence mismatch. |
| `line { p }` / `lines { p }` | One line / every remaining line | One result / list. Each line is a bounded whole-match region. |
| `words { p }` | Space/tab-delimited tokens within one line | List; ignore leading/trailing horizontal space, require each token to match fully |
| `section { p }` / `sections { p }` | One / all remaining blocks of nonempty lines | One result / list. Empty lines separate blocks; skip runs of empty separators. Match each block fully. |

- Recognize LF and CRLF as line endings. The endings are outside the bounded line body. Empty text has zero lines; a final line ending creates no phantom line. A line containing spaces is data. A bare CR is ordinary input text.
- Each grammar clause starts at the same original cursor. Run the capture projection after the clause has recognized its input and passed its own boundary check. Select the first successful clause. At a whole-grammar call, apply the end check **before** committing that grammar's outer clause. An already successful nested prefix invocation stays committed. A bare named grammar used as the only term of a whole-region adapter (`parse`, `line`, etc.) receives whole-region mode directly. Parentheses preserve the mode. Example: for clauses `"a" => 1;` and `"ab" => 2;`, parsing `ab` with that grammar yields 2; embedding it before literal `"!"` tries the first clause as a prefix.
- `text.parse { seq }` requires one whole match. `text.scan { seq }` finds nonoverlapping prefix matches. On mismatch advance one scalar from the **candidate start**. On success continue at the match end. A repeated or scanned success consuming zero scalars is a grammar error; invalid recursion re-entering the same rule at the same offset and boundary also fails. An invalid rule that is never reached has no dynamic effect. A compiler may warn before execution; a reached violation must report run/grammar on every target.
- Fatal projection errors always propagate. When all alternatives mismatch, report the furthest offset; merge expectations at equal offsets. Spans are diagnostic metadata and never affect the captured value.

## 8. Standard library contract

The compiler supplies scalar operations, checked storage access, grammar cursors, source spans and bundle lookup as primitives. Only trusted library modules may call implementation primitives. They must be selected by bundle origin; a user-provided filename alone never grants primitive access. Source-level loops, arithmetic and collection operations must be sufficient to express traversal and priority queues. An engine may cache compiled standard-library source keyed by its content, compiler version and target. The prelude is identified by the release version and exact source content. BFS and Dijkstra ship as Ravel functions in the library source bundle.

`extension fn f(self: T, …)` in library source defines a receiver-first extension. `xs.f(a)` passes xs first. Project declarations cannot add extensions in v0.1. The primitive calling convention inside a particular compiler/library pair is private. The following public operations are portable. T, U, K and S are signature metavariables; hashable constraints apply to keys and search states.

| Family | Operations | Contract |
|---|---|---|
| Size and membership | `len()`, `contains(x)`, `indices()`, `x in xs` | Int size; membership by equality (keys for maps); list indices are 0..length. |
| Sequences | `map(f)`, `filter(f)`, `zip(ys)`, `adjacent_pairs()`, `windows(k)` | Eager lists in traversal order. Zip stops at shorter length. Pairs/windows omit incomplete tails; require k > 0. |
| Reduction | `sum(xs)`, `min()`, `to_set()`, `count_distinct_by(f)` | Exact Int sum; minimum needs nonempty ordered input; distinctness uses hashable values/keys. |
| Mutation | list `push(x)`, `pop_last()`; set `add(x)` | Mutable receiver required. Push/add return Unit. Pop removes and returns the last element or fails on empty. |
| Construction | `set(xs)`, `map()`, `[]`, `{}` | Elements inferred from context; empty map literal takes Map type. Option<T> supplies None and Some(T). |
| Grids | rows.grid(), grid[(x,y)], contains_pos(pos), only_position(value) | Equal row widths required; empty grid is 0×0. Origin top left. `only_position` requires exactly one equal cell. Nested grids have independent shapes. |
| Directions | North, East, South, West; left(), right(), step() | Quarter turns. East step (1,0), south (0,1); west and north are their negatives. |
| Stored graphs | graph, digraph, neighbors(v) | Uniform hashable vertex type. Undirected edges use `--`, directed use `->`. Endpoints are inserted once in encounter order; duplicate edges collapse. An isolated vertex has no neighbors. Asking for an unknown vertex fails. |
| BFS | bfs(start, neighbors), distance_to(v), path_to(v) | FIFO in neighbor order. Results are Option<Int> and Option<List<S>>. Start distance is 0; a path includes both endpoints. Discover each vertex once. |
| Weighted search | edge(to, cost: n), dijkstra(start, moves, goal: pred) | Each expanded edge must have positive Int cost. Require read-only callbacks. Queue ties follow insertion order. Retain all equally cheap predecessors and all goal states tied for minimum cost. |
| Routes | routes.cost, states_on_any_best_path() | Fail if no goal is reachable. Return exact minimum cost or the union of states on all minimum-cost paths, including endpoints. |
| Failure | fail(message) | Abort at the call; may occur in any result-type context. |

### Current prelude additions since v0.1.0

`xs.fold(seed, step)` is a seeded left fold over any receiver that supports `for` iteration (§5). Given an item type `T` and seed type `S`, the callback has type `fn(S, T) -> S` and the result has type `S`. Evaluate the receiver, seed and callback once in call order. Start with the seed and call `step(state, item)` once per item in the receiver’s iteration order, passing each result to the next call. For an empty receiver return the seed without calling the callback. Callback failures abort the run at the failing operation.

### Counters and stable ordering on main

`counter(xs)` counts a finite iterable of hashable keys and returns the nominal type `Counter<K>`. Reading `c[k]` returns its integer frequency, or zero for an unseen key without inserting it. Counter subscripts are read-only: `c[k] = v`, compound writes and `c[k, default: v]` are compile-time errors. Map subscript semantics in §5 remain available for a mutable tally.

| Operation | Result and order |
|---|---|
| `c.items()` | A list of distinct `(key, frequency)` pairs in the order each key first appeared. |
| `c.most_common()`, `c.most_common(n)` | Pairs in decreasing frequency. Equal frequencies retain first-seen order, including ties at the cutoff. Omitting `n` returns all pairs. |
| `c.least_common(n)` | Up to `n` pairs in increasing frequency. Equal frequencies retain first-seen order, including ties at the cutoff. |
| `xs.sort()`, `xs.sort(key: f)` | A new list of input items in ascending order. The default key is the identity function. Equal keys preserve the source iteration order. |
| `xs.sort(first: n)`, `xs.sort(key: f, first: n)` | The same first `n` items as the full stable ordering. A cutoff larger than the input length returns all items. Sorting leaves the receiver unchanged. |

The limit for either operation must be a nonnegative `Int`; a negative limit fails at runtime and zero returns an empty list. For a positive sort limit or an unlimited sort, compute the key once per source item in iteration order. For a zero limit, make no key calls. Sort keys must have the same ordered type: `Int`, `Char` or `Text` (§4). To rank pairs by decreasing frequency, pass the unary key `match { (_, freq) => -freq; }`.

In the trusted source standard library, a family of extension call forms declares the full signature first. A reduced signature retains an ordered subset of its parameters after the receiver. Unlabeled arguments bind positionally starting at the first canonical parameter. Explicit labels identify which parameters remain in a reduced call. Thus `xs.sort(f)` supplies the key and `xs.sort(first: n)` omits it. `xs.sort(n)` does not select `first` by argument type. A bound method reference such as `xs.sort` has the canonical full function shape, taking the key and limit. Record field lookup takes precedence over an extension of the same name.

## 9. Failure and diagnostics

A static error prevents execution. The first dynamic error ends the run. Programs have no exception recovery. Host cancellation and resource exhaustion are distinct host outcomes; neither may produce a successful partial result.

| Field | Requirement |
|---|---|
| phase | `compile` or `run` |
| code | Stable category: `syntax`, `module`, `type`, `effect`, `resource`, `parse`, `match`, `bounds`, `key`, `arithmetic`, `grammar`, or `requirement` |
| source | Logical module path and half-open source span of the failing operation |
| message | Human-readable violated requirement, including relevant key, bounds, divisor, subject or expected input |
| data | For source-backed input mismatches: logical resource path, half-open data span, excerpt, and expected items. For a missing resource include its logical path in the message. |
| coordinates | 1-based line and scalar column, including an empty span at EOF. CRLF counts as one line break. At a mismatch underline the first unexpected scalar (or the maximal remaining suffix for an end check). Native and Wasm agree on source and data positions. |

A debugger must be able to associate a stop with a module and source span and inspect bound locals and captures. Bytecode, optimization strategy, debug protocol, diagnostic wording, and memory representation are implementation choices.

## 10. Required WebAssembly target

**Release gate:** ship a native toolchain, the Ravel compiler running inside a browser WebAssembly module, and the ability to compile an arbitrary valid project bundle to an executable WebAssembly module. Both compilers accept the same UTF-8 sources, imports and standard library. The browser must compile and run offline after its assets are loaded. A server compiler or a native-only executable does not satisfy this gate.

| Interface | Required behavior |
|---|---|
| Compile | Given entry, project sources and trusted standard-library sources, return diagnostics or bytes that pass WebAssembly validation. Resources are supplied later. |
| Executable | A standalone WebAssembly core module with unshared 32-bit linear memory. Runtime support may be linked into the artifact. No WASI, filesystem, networking, shared memory or JavaScript evaluation dependency. |
| Host | A thin JS adapter may instantiate modules, move bytes, display diagnostics and cancel execution by terminating a worker. Language-level typing, parsing and execution must work in Wasm. |
| Equivalence | Native and Wasm must produce the same ordered part values, or the same error phase, category, and relevant spans. Never pass a Ravel Int through a lossy JS Number conversion. |

**Executable ABI v1.** One fresh instance per run, with an empty import object. The module exports `memory`, `ravel_alloc(i32) → i32`, `ravel_run(i32, i32) → i32`, and `ravel_result_len() → i32`. Offsets and lengths are unsigned byte counts. The host allocates and copies the UTF-8 request into memory, calls run with its offset and length, then copies exactly result_len bytes from the returned offset. Reacquire memory views after calls that may grow memory. The result remains valid until the host drops the instance. Input-dependent language failures must return diagnostics through this interface. An invalid ABI request is a host error.

**Request:** JSON object `{"resources":{"relative/path":"text"}}` using canonical bundle paths. Empty input uses `{"resources":{}}`. Sources and resource names and contents must be valid Unicode text.

**Success:** JSON object `{"parts":[{"label":"1","value":{"Int":"9223372036854775808"}}]}`. Labels and Int values use canonical signed decimal strings (no leading zeros or plus, zero spelled `0`). **Failure:** `{"error":{...}}` with §9 fields. A span is `{"path":"main.rl","start":[line,column],"end":[line,column]}`; data adds `excerpt` and an array `expected`. JSON object member order carries no meaning.

The JSON below specifies the executable boundary only. Browser compiler packaging may have its own byte-level ABI; its public adapter must accept an entry path and two path-to-source maps (project and trusted library) and return either Uint8Array module bytes or compile diagnostics. The native compiler must expose the same compile operation for offline builds.

Part expressions must produce printable data. Each encoded value is a one-key object using exactly these tags: Unit, Bool, Int, Char, Text, Tuple, List, Set, Map, Grid, Record, Variant or Range. Unit carries null; Bool carries a JSON boolean; Text and Char carry strings. Tuple, List and Set carry arrays of encoded values in iteration order. Map carries an array of encoded [key,value] pairs. Grid carries an array of encoded rows (each row an array of encoded cells). A Record carries `{"type":null,"fields":{...}}` for an anonymous record or the declaring module path plus `::Name` as its type for a nominal record. A Variant carries `{"type":"module.rl::Name","tag":"Tag","args":[...]}`. Fields and args are recursively encoded; canonical type identifiers denote declarations independent of generic arguments. Range carries a pair of decimal strings for its start and exclusive end. Functions, grammars and opaque search/graph handles cannot be returned as parts; reject such result types statically.

## 11. Conformance

Run the same source and resource bundles on native, browser-hosted compilation, and the emitted module ABI. For a negative case assert its phase, category, and indicated source/data location. Diagnostic wording is free. Host limits are excluded from semantic comparisons.

| ID | Probe | Required observation |
|---|---|---|
| C01 | examples/depths | Parts 1, 2 equal 2, 1 |
| C02 | examples/assembly (two modules) | Part 1 equals 6 |
| C03 | examples/maze (tied routes) | Parts 1, 2 equal 3006, 13 |
| C04 | Arithmetic: 9223372036854775807 + 1; -1 div 5; -1 % 5 | Exact results 9223372036854775808, -1, 4 |
| C05 | Point grammar on 01,2; 1.2oops; 1,2oops | Fields 1 and 2; parse errors at columns 2 and 4 |
| C06 | 0,0 matches two arms; no arm matches invalid input | First arm alone executes; match error on unmatched subject |
| C07 | Pattern helper mutates a captured variable | Compile/effect error |
| C08 | Named Point vs anonymous record; same anonymous fields in reversed order | Compile/type error; true |
| C09 | Box<Grid<Grid<Int>>>; Box<Int,Text> for unary Box | Valid nested lookup; compile/type error on wrong arity |
| C10 | Copy nested grid then mutate copy; read captured var after reassignment | Snapshot retains old value; closure sees new one |
| C11 | Missing dictionary key; defaulted hit with failing fallback | Run/key error; fallback never runs |
| C12 | Defaulted read on missing key then compound update from zero | Map remains empty after read; update inserts one |
| C13 | Diamond import; import cycle; missing import | Shared module initializes once; both invalid bundles fail before execution |
| C14 | Compile once, instantiate twice with different resource text | Same artifact returns fresh independent answers |
| C15 | CRLF data and multibyte scalar before error | Native and Wasm agree on scalar column and logical resource span |
| C16 | Whole recognition vs nested prefix choice (§7) | Whole `ab` selects second clause; prefix use commits to first |
| C17 | Inspect and instantiate emitted bytes offline | Valid Wasm, zero imports, required exports; C01–C03 run through ABI v1 |

A documentation build or a transcript of expected results does not establish target conformance. Run the executable ABI probes with `node scripts/check-wasm.mjs <artifact-directory>`. The directory contains depths.wasm, assembly.wasm and maze.wasm built from the matching examples. Record compiler version, standard-library version, host, and observed results for a release.
