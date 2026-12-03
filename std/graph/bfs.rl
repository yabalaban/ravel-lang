import { Option } from "std/core/option.rl"
import { fail } from "std/core/failure.rl"
import { len } from "std/core/access.rl"
import { Map, map, lookup } from "std/core/map.rl"
import { push } from "std/core/array.rl"
import { reversed } from "../collections/traversal.rl"

type BfsTree<S> = { start: S, distances: Map<S, Int>, parents: Map<S, S> }

export fn bfs(_ start, _ neighbors) {
    var frontier = [start]
    var depth = 0
    var distances = map()
    var parents = map()
    distances[start] = depth
    while frontier.len() > 0 {
        depth += 1
        frontier = collect {
            for here in frontier {
                for next in neighbors(here) {
                    if next in distances { continue }
                    distances[next] = depth
                    parents[next] = here
                    yield next
                }
            }
        }
    }
    BfsTree { start: start, distances: distances, parents: parents }
}

export extension fn distance_to(self: BfsTree<_>, _ vertex) {
    self.distances.lookup(vertex)
}

export extension fn path_to(self: BfsTree<_>, _ vertex) {
    if not (vertex in self.distances) { return None }
    var here = vertex
    var backward = [here]
    while here != self.start {
        let parent = self.parents[here]
        if self.distances[parent] + 1 != self.distances[here] {
            fail("inconsistent distances in BFS parent chain")
        }
        here = parent
        backward.push(here)
    }
    Some(backward.reversed())
}
