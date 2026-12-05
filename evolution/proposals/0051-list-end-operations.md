# RE-0051 · Appending and dropping the last list item

| Status | First release |
|---|---|
| Draft with implementation | Pending |

A button that edits a digit screen can take the previous list as a closure argument and return the next list.

```rl
let button = pattern {
    "[" n=int "]" => { $0.appending(n) };
    "[bksp]" => { $0.drop_last() };
}
```

For a `List<T>`, `appending(item)` takes one `T` and returns a `List<T>` containing the original items followed by that item. `drop_last()` returns the prefix through the penultimate item. An empty or singleton receiver yields an empty list. Both methods preserve their receiver and use the existing copy-on-write storage. The prelude exports them from `std/core/array.rl`.

[Writable receivers](0038-writable-receivers.md) introduced the operations these methods call on their local copy. Conformance case List02 covers pattern closures, source preservation, and empty and singleton lists.
