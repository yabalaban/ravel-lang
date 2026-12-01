import { Option } from "../option.rl"
import { fail } from "../failure.rl"
import { len } from "../collections/access.rl"
import { Map, map } from "../collections/map.rl"
import { push, reversed } from "../collections/array.rl"

type BfsTree<S> = { start: S, distances: Map<S, Int>, parents: Map<S, S> }

export fn bfs(_ start, _ neighbors) {
    var queue = [start]
    var head = 0
    var distances = map()
    var parents = map()
    distances[start] = 0
    while head < queue.len() {
        let here = queue[head]
        head += 1
        for next in neighbors(here) {
            if next in distances { continue }
            distances[next] = distances[here] + 1
            parents[next] = here
            queue.push(next)
        }
    }
    BfsTree { start: start, distances: distances, parents: parents }
}

export extension fn distance_to(self: BfsTree<_>, _ vertex) {
    if vertex in self.distances { Some(self.distances[vertex]) } else { None }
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
