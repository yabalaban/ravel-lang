# RE-0028 · Grid enumeration

| Status | First release |
|---|---|
| Draft with implementation | Pending |

```rl
let board = [['.', '#'], ['#', '.']].grid()
let walls = board.enumerate { tile => tile == '#' }
part 1 = walls.map { (pos, _) => pos }
```

The result is `[(1, 0), (0, 1)]`. Use `board.enumerate()` to obtain every coordinate and tile. Both forms return a list of `((x, y), tile)` pairs. They visit each row from left to right, starting at the top. The optional positional predicate receives the tile once per cell and includes the pair when it returns true. An empty grid or a filter with no matches produces an empty list.

The exported method belongs to [Grid](../../std/grid/grid.rl). Integer-indexed enumeration of ordinary iterables keeps its existing behavior. Grid05–07 cover dispatch, visit order, repeated matches, empty dimensions and predicate typing in the [conformance suite](../../scripts/conformance/projects.mjs).
