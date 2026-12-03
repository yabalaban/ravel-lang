# Engine invariants and measurements

Evidence for the engine changes since `191a6f7`. All programs here use the normal checker. The claims assume finite source bundles, well-formed UTF-8 and checked program images. Recursive algorithms also assume sufficient host stack and memory.

## Sharing closure code and checking shared types

This pass starts at `9ddfc72`. The evaluator stores one borrowed body for each function, lambda, match or pattern site reached in a run. Each instance still gets its own environment and definition-time defaults. The checker gathers type declarations, aliases and concepts during registration. Free-variable, containment and storage checks share a structural child iterator. Representation inference still finishes before key inference because key checking needs to know which arguments can affect a value.

### Why these optimizations preserve the result

- **Code identity.** A source span is insufficient. Two generated lambdas can have the same span and compute different answers. The table keys are addresses of live vector headers in the borrowed syntax tree. Even two empty vectors have separate headers. The evaluator never dereferences a key. Rust keeps the referenced tree alive for the context lifetime. The table only inserts or updates, so an earlier index still denotes the same body. Before using the index the evaluator checks that the function belongs to this run. A retained observer value keeps a weak handle to its original heap, preventing reuse of that heap's address while the value is live.
- **Lexical scope.** A frozen frame maps names to cells. Assignment changes the cell, while shadowing creates a new binding. Every local install discards the weak cache. A child also compares its newly captured parent with the cached parent. Without this check, rebinding an outer `x` and recapturing an unchanged child would see the old cell. By induction from the module frame, any reused chain resolves every visible name to the same cell as a fresh snapshot. Generated collection state is excluded and a frame with no remaining names can be skipped. An expired weak cache forces a fresh snapshot.
- **Cleanup.** Only captured snapshots and their fixed ancestors are registered. The old block-exit scan examined ordinary child frames, which never passed its registration guard. Run teardown still clears registered frame maps to break recursive cycles. Unit tests exercise cycles through a parent, a closure with a self-reference, and release of a shared snapshot while the live scope still exists. Cycles can remain allocated until the end of a run.
- **Shared types.** The old checker cloned the visited set at each child. With `Row0 = { n:Int }` and two fields of type `Row(i−1)` in each subsequent row, a single equality check visited $2^{d+1}-1$ declaration bodies at depth d. At depth 20 that is 2,097,151 visits to 21 distinct declarations. Inside one equality, printability or key check, each declaration substitutes the same `Never` for its formal parameters before walking its body. Its outgoing dependencies are independent of the incoming path. Visiting each such body once therefore covers the same reachable graph. The checker still visits represented arguments before consulting the set. Skipping those checks would incorrectly allow a key containing both `Box<Int>` and `Box<Array<Int>>` when the box stores its argument.

### Measurements against 9ddfc72

The same release benchmark runs on both revisions. Each row is the median of seven runs with alternating build order, one warmup and five timed samples per run. Compilation includes the shipped standard library. The closure factory creates and calls 1,500 functions with 64 conditional returns each. The wide-scope case retains 1,000 closures with 128 outer locals. Each runtime sample checks its answer. Speedup divides the two medians. Paired speedup takes the median of the seven same-round ratios.

| Workload | Baseline (ms) | Changed (ms) | Speedup | Paired speedup |
| --- | ---: | ---: | ---: | ---: |
| Compile | 8.611 | 7.364 | 1.17× | 1.11× |
| Compile 2,000 bindings | 12.247 | 11.935 | 1.03× | 1.07× |
| Compile 1,000 types | 11.930 | 11.408 | 1.05× | 1.06× |
| Compile shared graph, depth 16 | 111.595 | 7.885 | 14.15× | 14.09× |
| Compile shared graph, depth 20 | 2009.394 | 7.875 | 255.16× | 248.50× |
| Startup | 0.080 | 0.077 | 1.04× | 1.03× |
| Direct method | 8.551 | 8.113 | 1.05× | 1.06× |
| Named method | 8.871 | 8.532 | 1.04× | 0.99× |
| Default method | 8.315 | 8.402 | 0.99× | 1.00× |
| Bound method | 7.839 | 7.857 | 1.00× | 0.99× |
| Structural method | 10.749 | 10.767 | 1.00× | 1.01× |
| Escaping closures | 5.086 | 4.199 | 1.21× | 1.24× |
| Closures with a wide outer scope | 24.861 | 3.123 | 7.96× | 7.86× |
| Closure factory | 52.803 | 4.629 | 11.41× | 11.41× |
| Range sum | 13.986 | 14.168 | 0.99× | 0.99× |
| Parse lines | 9.085 | 9.310 | 0.98× | 1.02× |
| Scalar index | 5.831 | 5.403 | 1.08× | 1.13× |
| Scalar slice | 11.106 | 10.254 | 1.08× | 1.10× |
| Scalar length | 4.672 | 4.980 | 0.94× | 1.01× |
| Parse chars + len | 1.282 | 1.295 | 0.99× | 1.02× |
| List prefix | 1.863 | 1.901 | 0.98× | 1.00× |
| Observe statements | 3.257 | 3.116 | 1.05× | 1.04× |

The largest gain is specific to shared type graphs. At depth 20 the checker now spends about as much time as compiling a trivial program. Scalar length rose from 4.672 to 4.980 ms by separate medians, while the paired median was 1.01×. The rounds disagree on the direction of that change. Other small differences should also be treated cautiously.

All 143 workspace tests passed, including 31 generated properties. All 319 conformance projects passed in native execution and Node-hosted Wasm. The corpus runner also passed 812 transformed observations. This run did not exercise the browser UI.

Production Rust under `engine/src` fell from 10,908 to 10,879 lines, counting each file up to its trailing test module. Including those unit tests the same directory grew from 11,261 to 11,276 lines. This pass leaves the bundled standard library unchanged. Lexical identity, scope ownership and compile-time capability checks still belong in the engine.

## Resolving calls once

This pass starts at `acf98fd`. The checker gives each extension a slot and records how each member is selected in its module. A direct extension, a lexically derived operation, a structural witness and a writable place have distinct representations. The runtime no longer searches a chain of method maps, inspects function bodies for mutation wrappers or rebuilds record identities through alias maps.

Three invariants connect checking to evaluation.

- **Extension identity.** The implementation table starts empty. Each new declaration takes the current table size as its slot. Within a module, normalization gives overloads distinct names and the checker rejects duplicate declarations. Across modules the path is part of the key. Completing a deferred declaration replaces the binding under the same key. By induction the assigned slots are exactly 0 through N−1 in a successful check. Each run allocates N cells and hoists extensions by their recorded slot before executing module statements. Re-exports keep the defining key. Both direct calls and witnesses refer to that slot.
- **Defaults and argument movement.** Only a simple parameter binding contributes a call label. Reduced overloads match the supplied slots in full declaration order. Caller-visible slots exclude the extension receiver throughout checking, default storage, effect analysis and invocation. Explicit arguments evaluate in source order. A positional or named argument contributes one source value, tuple unpacking enumerates distinct indices, and record unpacking uses distinct declaration labels. Duplicate labels are rejected. The runtime can therefore move these values from the temporary argument vector. Ignored fields still evaluate. The receiver is inserted after argument placement.
- **Run isolation.** Top-level functions point into the current module's immutable statement list. The evaluator assigns these indices after compile-time declarations have been removed. Each run creates fresh captured environments and default storage. At this revision local functions and anonymous closures still owned their code. Only value bindings cross a runtime import, with the implicit prelude filtered to its exports.

The private serialized program layout changed. Rebuild cached intermediate images with the matching compiler and runtime. The executable Wasm ABI is unchanged. Serialized JSON for the startup example fell from 288,378 to 271,800 bytes. The structural-call example fell from 291,642 to 275,062 bytes. These are sizes of the checked program before Wasm packaging.

The new properties vary import order and re-exports, rerun deserialized programs, use renamed storage intrinsics and construct same-spelled records through closures and alias chains. All 136 workspace tests passed. All 319 conformance projects passed in native execution and Node-hosted Wasm, and all 812 transformed observations passed. No browser UI was exercised.

### Measurements against acf98fd

Both revisions use the same updated `measure.rs`. Each row reports the median of seven release runs, alternating which build went first. Each run has a warmup and five timed samples per case. Startup is a fresh evaluation of a checked `part 1 = 1` with the shipped standard library. Each method workload makes 3,000 calls. Times include evaluator startup and answer encoding. Ratios divide the baseline median by the new median.

| Workload | Baseline (ms) | Changed (ms) | Speedup |
| --- | ---: | ---: | ---: |
| Compile | 8.823 | 8.412 | 1.05× |
| Compile 2,000 closed bindings | 13.157 | 11.734 | 1.12× |
| Startup | 0.596 | 0.079 | 7.54× |
| Direct method | 10.272 | 8.497 | 1.21× |
| Method with named arguments | 10.504 | 8.489 | 1.24× |
| Method with a default | 10.535 | 8.289 | 1.27× |
| Bound method | 9.690 | 8.009 | 1.21× |
| Structural method | 13.273 | 11.157 | 1.19× |
| Range sum | 16.243 | 14.522 | 1.12× |
| Parse lines | 10.494 | 9.187 | 1.14× |
| Scalar index | 6.360 | 6.018 | 1.06× |
| Scalar slice | 12.193 | 10.811 | 1.13× |
| Scalar length | 6.064 | 4.972 | 1.22× |
| Parse characters and count | 1.923 | 1.466 | 1.31× |
| List prefix | 2.360 | 1.802 | 1.31× |
| Observe statements | 4.258 | 3.430 | 1.24× |

The Rust source under `engine/src` fell from 11,361 to 11,261 lines. The tests, benchmark cases, proof and notes increase the total tree size. The results measure this pass separately from the earlier cache optimizations.

## Three counterexamples reproduced on 191a6f7

**Lexical lookup must distinguish a missing name from an uninitialized binding.** The following program checked as `Bool` and produced the integer `1`.

```ravel
let p = pattern { int; "1" => false; }
let result: Bool = "1".parse { p }
let int = pattern { "1" => true; }
part 1 = result
```

The evaluator treated an empty cell as permission to use the primitive `int`. Only a missing name can choose a primitive now. Reading an empty cell raises a requirement error, which stops recognition even when a later rule would match. The property checks both declaration orders for all five primitive terms.

**Binding a mutator reads the receiver.** This returned `[1,2,3,4]` even though the receiver was uninitialized when the method was selected.

```ravel
fn early() { a.push }
let f = early()
var a = [1,2,3]
f(4)
part 1 = a
```

Reading a mutable place now checks the same cell state as a lexical read. The property covers immediate calls, delayed calls, nested writes and compound assignment. Plain replacement of a root still needs no old value.

**A first write to packed storage must materialize values before dropping the bytes.** In a replacement library, add `export fn scalars(t:Text) { t.scalars }` to the module declaring Text. Then push onto a mutable copy of `scalars("β")` before reading any elements. The old `self.deref()` could select the implementation for the mutable reference, leaving the value vector absent. The first write panicked. Explicitly invoking `ArrayStorage`'s implementation initializes the vector. The write then discards the edited copy's packed state. A snapshot retains its own storage. The property exercises a Ravel recognizer built from `rest` and this projection.

## Machine-checked models

Run `z3 engine/proofs/invariants.smt2` from the repository root. All ten counterexample queries returned `unsat`. The formulas check mathematical models. There is no automated refinement proof linking them to Rust, the standard library or the generated Wasm.

| Query | Proved in the model | Connection to the implementation |
| --- | --- | --- |
| Generalization | Removing environment variables commutes with each pending-constraint expansion and preserves its trigger. | In `check/inference.rs`, let S be the old frontier, E the fixed environment and F one constraint's free variables. The new frontier starts at S ∖ E. Both versions fire when F intersects S ∖ E. The new version adds F ∖ E. Induction over visits preserves the relation. Each changing pass adds at least one member of a finite universe. With no initial variables there is no trigger. The early return also requires no pending empty-collection check. |
| Checkpoint arithmetic | Every appended checkpoint is at or before the requested scalar. Block and residual reconstruct the index, with residual below 64. | In `eval/array.rs`, let B(i) be the byte length of the first i scalars. B(0) is zero. Assuming Rust's UTF-8 iterator semantics, advancing 64 from B(64k) yields B(64(k+1)) or fails before appending. A final residual scan reaches B(i). Slicing accepts EOF. Indexing also requires a next scalar. |
| Byte offsets | Subtracting the remaining suffix length yields the absolute byte position. Adding the origin stays inside the original source. | Requires an in-bounds input region and successful scalar advancement. Slice origins move by bytes. User-facing coordinates count scalars. |
| Mismatch merging | The furthest-failure operation is associative, commutative and idempotent. | Equal starts retain the greatest end and union the expected tokens. The model considers membership of an arbitrary token, so equality holds for the entire set. Fatal signals bypass merging. |
| Integer division | For every nonzero divisor, floor quotient and signed remainder reconstruct the dividend. The remainder is zero or has the divisor's sign and smaller magnitude. | The model reduces negative divisors to positive ones. The engine uses arbitrary-precision floor division. The Rust property independently checks 190 signed pairs. |
| Argument movement | Moving one component maintains agreement with immutable projection on all finished results and all future source keys. | The initial temporary equals the original argument vector. The model assumes distinct consumed components, with defaults read separately. Induction over the plan gives the same final arguments as cloning. |
| Shared declaration graph | Completing one node preserves discoveries, reachability and coverage of outgoing edges from completed nodes. | Start with the root on the frontier. When the finite traversal finishes, the discovered set contains the root and is closed under member edges. This model covers erased bodies. Represented arguments are checked separately. |
| Lexical snapshots | With no local installation and the same parent identity, reusing a cached name map agrees with recapture. A write affects exactly the aliases of its cell. | Parent lookups read the same live frame. All local binding installs must invalidate the cache. Tests cover independent parent and child rebinding, shared mutation and weak retention. |
| Bounded split | The field stays within its region and every nonempty region advances. | Rust string matching supplies scalar boundaries. Removing a matching suffix cannot remove more than the field length. Reaching the limit consumes the remainder. |
| Frozen path | Updating a field in the current root changes only the selected pair of indices. | `eval/places.rs` resolves native keys once and descends through the latest copy-on-write storage. Arbitrary user-defined getters and setters are outside this model. |

## Other evidence and outstanding obligations

The 41 generated properties in `tests/properties.rs` use independent expected values, exhaustive finite domains, declaration-order changes and equivalent source forms.

| Area | Evidence | Limits |
| --- | --- | --- |
| Module identity | Canonicalization removes empty and dot components, pops parent components and rechecks the resulting prefix. A second pass on an accepted result therefore preserves every component. Checked 6,561 four-component inputs. The import test checks all 512 directed graphs on three modules against transitive closure, including order and loader counts. | The graph oracle covers three modules plus a trivial prelude. |
| Patterns | All 511 nonempty subsets of nine Boolean pair patterns are checked against a four-input truth table in fixed arm order. Other generators cover active pattern cells, constructor arity, alternatives, list tails and wildcard discards. A wildcard cannot bind names or fail, so no discarded suffix needs allocating. | Recursive data types, guards and arbitrary active patterns are outside the finite truth table. |
| Inference and scope | On an acyclic substitution graph, following a bound variable or visiting each constructor child yields the same free leaves as normalization by structural induction. The occurs check compares equal roots before searching descendants. Tests vary branch order, mutable storage, shadowing, aliases, private fields and witness callbacks. | General solver termination, principal types and complete higher-order effect soundness remain open. |
| Calls and syntax | Source arguments are evaluated in order before a checked plan selects values or stored defaults. Permutations check the effect trace, including ignored fields and repeated calls. Other tests vary arity, grouped expressions, nested captures, compact generic initializers and image round trips. | No general proof that every generated site has a unique key or that every checker plan is valid. |
| Runtime | Packed reads, iteration, writes and text coordinates are checked against Unicode scalar vectors. Ordered map and set updates use a separate sequence oracle. The native observer memoizes only immutable spans within one run. Tests count callback events as well as checking coordinates. | Arbitrary closure graphs, resource exhaustion and native/Wasm equivalence on all programs remain open. |

The corpus runner exercises all 319 current conformance projects. It compares the original oracle with two variants using canonical path aliases, Unicode LF or CRLF prefixes, and checked-image serialization for valid programs. It checks values and adjusted diagnostic locations, phases, codes and input data. Error prose may include generated byte positions and is excluded. This gives 812 transformed observations. Through `191a6f7`, nine reachable commits touch the engine, several bundling many changes. There is no complete one-to-one inventory of historical bugs. Corpus transformations and the targeted laws do not establish that every historical bug has a dedicated semantic property.

## Reproduction and first-pass results

```sh
cargo test --workspace
cargo run --release -p ravel-engine --example corpus
cargo run --release -p ravel-engine --example measure
z3 engine/proofs/invariants.smt2
```

The corpus runner uses Node to load the repository's fixture definitions. The timing harness runs without Node. To compare revisions, copy the same `engine/examples/measure.rs` into the baseline checkout and run the command in each checkout using separate target directories. The first-pass results below compare `191a6f7` with `acf98fd`. They are native Linux x86-64 release medians in milliseconds, one warmup and five measured runs per case. Runtime timings include fresh evaluator setup, resource loading and output encoding, with compilation measured separately. Each runtime checks its answer.

| Workload | Baseline | Changed | Baseline / changed |
| --- | ---: | ---: | ---: |
| Compile a range sum | 10.051 | 8.528 | 1.18× |
| Compile 2,000 closed bindings | 442.411 | 13.253 | 33.4× |
| Sum a 10,000-element range | 16.010 | 16.600 | 0.96× |
| Parse and sum 2,000 lines | 12.523 | 11.148 | 1.12× |
| Index Unicode text 2,000 times | 1,544.897 | 6.635 | 233× |
| Slice one scalar 2,000 times | 1,144.239 | 11.697 | 97.8× |
| Read scalar length 2,000 times | 274.346 | 6.381 | 43.0× |
| Parse a million scalars and read length | 39.104 | 2.392 | 16.3× |
| Match a list prefix 2,000 times | 731.307 | 2.461 | 297× |
| Observe a loop after 10,000 source lines | 662.073 | 4.097 | 162× |

The large gains occur where the baseline repeatedly scanned a prefix or copied a discarded suffix. For q valid scalar lookups up to index m, the sparse index does O(m + 64q) scalar work and stores at most floor(m/64) offsets. A first length query separately counts the scalars. Span memoization uses one entry per distinct observed location in a run. The range sum was 3.7% slower in this run. Small differences on a shared machine warrant repeated measurements. There is no whole-engine speedup factor.

## Rust boundary

In the first pass the engine source went from 11,375 to 11,361 lines under `engine/src`. The new tests, harnesses, models and notes increase the overall tree size. The main simplifications consolidate primitive registration, witness effects, pattern mismatch handling, delimiter masking and ordered deletion. Half the engine would be roughly 5,700 lines. Removing the duplicate logic found here falls far short of that.

### Writable receivers and the library boundary after `76c3301`

The raw bindings fell from 16 to 13. The checker resolves their spellings to typed operations only in the trusted module. Writable methods run their declared Ravel bodies, including transformed arguments, defaults, early returns and failures. The old shortcut could drop a division by zero. Set has no special mutation path. At that revision the encoder still handled ABI tags for Set and Grid. RE-0040 below removes both. Compiled images carry the actual private field names for Text and Pattern.

`chars` now uses `rest` and a source-level scalar projection. Unedited storage round trips keep resource coordinates. Editing a copy drops its provenance. One bounded split primitive serves line and word policies, including project terms built with `words_by`. Checked optional lookup and iteration validate the same two-constructor shape. The `IndexedSequence` concept replaces a dense-storage check with three ordinary requirements.

A saved writable method freezes index values and keeps the original module's subscript witnesses. Native paths project the current cell. A computed subscript materializes an editable local with one setter at successful return. A closure retaining that local after return cannot write back again. The getter and setter may themselves have effects. Tests check their invocation counts, early returns, preserved snapshots, saved calls across modules and renamed backing fields.

The implementation adds generic writable-place machinery. Production Rust in `engine/src` grew from 10,879 to 11,027 lines, measured before each file's trailing test module. The remaining kernel includes evaluation, storage, UTF-8 cursors, diagnostics and checked declarations for compiler-created wrappers. Contextual queries still lower in the parser because caller control flow and generated traversal targets must stay distinct. Ordinary function projections introduce a call boundary. Replacing that lowering would need a hygienic binder and control-flow mechanism.

### Boundary check results

Against `76c3301`, the same native Linux release harness ran five times per revision in alternating order. Each fresh process reports the median of five timed runs after one warmup. The table gives the median of those five process medians in milliseconds. Every sample checks its result. The compilation case includes the bundled library. Small differences on this shared host can be noise.

| Workload | Before | After |
| --- | ---: | ---: |
| Compile a range sum | 7.546 | 8.352 |
| Direct method, 3,000 calls | 8.069 | 7.538 |
| Bound method, 3,000 calls | 7.681 | 7.231 |
| Insert 2,000 distinct Set members | 3.438 | 5.500 |
| Push 2,000 array elements | 3.040 | 4.209 |
| Parse and sum 2,000 lines | 8.834 | 8.407 |
| Parse a million scalars and read length | 1.245 | 1.415 |

The two write loops now run complete library methods. They took 60% and 38% longer respectively. A future general call optimization needs to preserve observer events, frozen keys, expression evaluation and error locations. Method spellings and partial body matches cannot establish those guarantees.

All 153 workspace tests passed, including 41 properties. The corpus passed 329 projects and 832 shifted-source observations on two successive runs. Native CLI and Node-hosted WebAssembly agreed on all 329 conformance projects. The installed Chromium launcher lacked its executable, so browser integration was not exercised.

## Standard library layers

[RE-0039](../evolution/proposals/0039-standard-library-layers.md) separates core from algorithms. The [layer tests](src/layers.rs) examine imports after resolution and before checked images discard them. Every shipped source must be reachable. Every dependency must stay in its layer or point to a listed lower layer. Module loading rejects cycles within a layer. The shipped prelude contains only re-exports. A second compilation supplies core alone, with an empty implicit prelude, and loads every other source unchanged under a project path. The test executes representative calls and checks values independent of nominal module paths. It does not claim identical debug frames or host tags for relocated records.

### Pattern input lifetime

A recognizer may retain an input in its return value or a closure. Bounds alone cannot prove that a later mismatch belongs to the current input. For example, a callback on `"abc"` could call another recognizer on `"x"` and report a mismatch at byte 3 using the outer input. Each driver invocation therefore installs a fresh cursor identity before calling source code. It restores the previous identity before inspecting the result, including a mismatch or fault. Induction on nested driver calls gives exactly the current cursor at each operation. The cursor then checks the supplied byte offsets against its own bounds and scalar boundaries. The checked method table and evaluator both use the nominal identity of `PatternInput` for inferred receiver calls. See [Layer04–10](../scripts/conformance/projects.mjs).

### Shared heap

For a strict weak priority order, no child precedes its parent. Insertion appends one hole and moves ancestors down only when the new item outranks them. Each move halves the path to the root. Removing or replacing the root moves the earlier child into the hole until the replacement fits. The subtrees off that path are unchanged. Each move descends a level in the finite prefix, so both repairs terminate in logarithmic height. Reverse priority sorting places one root at the end of the active prefix and repairs the smaller heap. A one-element prefix is already sorted.

Ranking defines the worst retained item as earliest in heap order. Once the limit is reached, a new item enters exactly when it beats that root. By induction the heap retains the best prefix of the requested size after every input. A monotonically increasing ticket prefers earlier input on equal keys. Dijkstra uses increasing cost and then discovery ticket. The conformance corpus checks bounded stable ranking against a reference sort and weighted search against Bellman–Ford.

### Output and module visibility

[RE-0040](../evolution/proposals/0040-output-protocols.md) removes all nominal path checks for Set, Grid and Range from output. A module registers at most one public owner method for each nominal identity and output operation. This follows from method qualification and duplicate declaration checks. Both checker and evaluator use the same identity. Moving a module changes that identity in both places. [The relocation test](tests/output.rs) compares the projected JSON and formatted text before and after moving the higher library layers into a project.

For structural output the checker visits each field and variant payload with its actual type arguments. For a custom encoder it visits the instantiated result instead. A repeated nominal type can descend through a strict type argument, as in a box around another box. Repeated identical structural data types close a recursive check. A projection cycle such as an encoder returning a list containing its own receiver is rejected. This check covers representation shape. Arbitrary Ravel method bodies can still diverge. The debugger uses a separate bounded walk over stored data and cannot invoke those bodies.

[RE-0041](../evolution/proposals/0041-default-module-visibility.md) resolves declaration visibility before constructing the executable image. An imported variable shares the defining cell. Publication clears write permission in the checked binding, and importing clears it on the runtime binding. A re-export copies the restricted binding, so induction over an acyclic import chain preserves read-only access. A write through the original binding remains visible to each reader.
