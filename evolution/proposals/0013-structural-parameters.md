# RE-0013 · Structural parameter constraints and traversal

| | |
|---|---|
| Status | Accepted |
| First tagged release | Pending |

## Decision

```rl
constraint Read<Item> { read(at: Int) -> Item }
constraint SizedRead<Item> { Countable; Read<Item> }
fn first(_ xs: SizedRead<_>) { xs.read(at: 0) }

type Batch<T> = { values: List<T> }
extension fn iter(self: Batch<_>) { self.values.iter() }
part 1 = Batch{values:[2,3]}.fold(1, (a,b) => a*b)
```

The fold returns 6. A method signature or compatible function-valued field supplies structural evidence. Compile-time checking resolves the receiver, labels, arguments and result. Parameter constraints compose, travel with functions through imports, and constrain calls made through aliases. Checking a constrained body treats its receiver as abstract. For example, a parameter promising only iteration cannot call a size method.

The stdlib declares size, traversal, scalar comparison and key constraints in source. The language supplies witnesses for scalar comparison and well-formed storage types. Each built-in traversal uses a snapshot and a lazy cursor. Each user traversal supplies a cursor with ordinary Ravel control flow. The receiver's method runs once per traversal. An early exit makes no further pulls. Read-only checking conservatively treats pulls from user cursors as potentially effectful.

Full sorting accepts an unsized domain. Bounded sorting retains at most the requested number of entries. Zip pulls the left cursor first on each step. Windows keeps a rolling buffer. All three algorithms live in Ravel source.

## Requirements on associated items

A constraint argument may itself be a constraint. For example, `Iterable<Comparable>` promises a traversal with comparable items. A project can give that composition a name and use it with any traversal.

```rl
constraint Sortable { Iterable<Comparable> }
fn ordered(_ xs: Sortable) { xs.sort() }
```

A bound can justify a derived library operation. When `sort` is called through `Sortable`, the checker proves its requirements and selects the lexical extension. A concrete field named `sort` cannot redirect this call. Each instantiation has its own associated item type. Checking the body exposes exactly the operations promised on the receiver and on each constrained item. The library writes the input to set and counter construction as `Iterable<Hashable>`. Bounds17–20 cover named composition, nested methods, independent item types and rejection.

## Compatibility and verification

The word `constraint` is reserved. Existing iteration order, sort stability and public collection call forms are preserved. See the [specification](../../SPEC.md#structural-parameter-constraints) for resolution and the [native conformance cases](../../scripts/conformance/projects.mjs) for absent, mismatched and circular evidence, captured effects, Unicode, unsized traversal, early termination and unequal lengths. The larger domain-operation audit continues in [RE-0007](0007-structural-constraints.md).
