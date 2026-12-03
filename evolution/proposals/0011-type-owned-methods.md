# RE-0011 · Type-owned receiver methods

| | |
|---|---|
| Status | Accepted |
| First tagged release | Pending |

[RE-0039](0039-standard-library-layers.md) extends these rules to lexical extensions and shorter call forms.

## Decision

```rl
export type Batch<T> = { values: List<T> }
export extension fn head(self: Batch<_>) { self.values[0] }
```

A client importing `Batch` can call `batch.head()` or capture `let first = batch.head`. An exported type carries its exported methods through selective imports and re-exports. An ordinary extension declaration is private to the defining module and can serve as a helper for exported methods.

A project method requires an annotated receiver belonging to its module. Both records and variants can supply methods. Each type can define a given method once. Unrelated types can use the same method name and different argument labels. A field wins over a method of the same name, including when that field holds a function.

The compiler selects the operation for a statically known receiver and records its qualified identity at the member expression in the compiled program. Binding a method evaluates its receiver once. Project methods have the same access to primitives as other project functions. Generic structural requirements and extensible traversal remain in [RE-0007](0007-structural-constraints.md).

## Verification

[Methods01–06](../../scripts/conformance/projects.mjs) cover generic records, variants, selection and binding, private helpers, type ownership, field collisions and re-export chains.

[RE-0041](0041-default-module-visibility.md) makes declarations public by default and keeps selective re-exports explicit.
