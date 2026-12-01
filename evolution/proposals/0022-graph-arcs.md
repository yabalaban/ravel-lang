# RE-0022 · Enumerating graph arcs

| | |
|---|---|
| Status | Draft with a native implementation |
| First release | Pending |

```rl
let g = graph { 9; 2 -- 1; 2 -- 2; }
part 1 = g.arcs()
```

The result is `[(2, 1), (2, 2), (1, 2)]`. An arc is one traversable step from a source to a neighbor. `arcs()` returns a list ordered first by vertex encounter, then by neighbor encounter, equivalent to nesting those two traversals. A self-loop contributes one pair. A repeated declaration contributes no additional pairs.

An isolated vertex contributes zero arcs. To reproduce the full adjacency relation, including isolated vertices, use `digraph(vertices: g.vertices(), edges: g.arcs())`.

This choice works for both graph constructors using the stored adjacency. Counting each logical undirected edge once would require an additional convention for orientation. Graph06 exercises both directions, ordered adjacency, self-loops, duplicates and isolated vertices.
