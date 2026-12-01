import { match } from "./syntax/match.rl"
import { Option } from "./option.rl"
import { fail } from "./failure.rl"
import { len } from "./collections/iterable.rl"
import { List, push, pop_last, reversed } from "./collections/array.rl"
import { Map, map } from "./collections/map.rl"
import { set, add } from "./collections/set.rl"

export type Edge<S> = { to: S, cost: Int }
type BfsTree<S> = { start: S, distances: Map<S, Int>, parents: Map<S, S> }
type Routes<S> = { cost: Int, goals: List<S>, parents: Map<S, List<S>> }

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

export fn edge(_ to, cost: Int) { Edge { to: to, cost: cost } }

// Compare monotonically assigned tickets to preserve discovery order on ties.
fn earlier(_ a, _ b) { a.cost < b.cost or (a.cost == b.cost and a.ticket < b.ticket) }

export fn try_dijkstra(_ start, _ moves: readonly fn(_) -> _, goal: readonly fn(_) -> Bool) {
    var heap = [{ state: start, cost: 0, ticket: 0 }]
    var ticket = 0
    var distances = map()
    var parents = map()
    var best = None
    var goals = []
    distances[start] = 0

    while heap.len() > 0 {
        let current = heap[0]
        let last = heap.pop_last()
        if heap.len() > 0 {
            var i = 0
            while i * 2 + 1 < heap.len() {
                var child = i * 2 + 1
                if child + 1 < heap.len() and earlier(heap[child + 1], heap[child]) { child += 1 }
                if not earlier(heap[child], last) { break }
                heap[i] = heap[child]
                i = child
            }
            heap[i] = last
        }
        let here = current.state
        if current.cost != distances[here] { continue }
        let finished = match best { None => false; Some(cost) => current.cost > cost; }
        if finished { break }
        if goal(here) {
            best = Some(current.cost)
            goals.push(here)
            continue
        }

        for move in moves(here) {
            if move.cost <= 0 { fail("dijkstra requires positive edge costs") }
            let next = move.to
            let distance = current.cost + move.cost
            let old = distances[next, default: distance + 1]
            if distance == old {
                // All outgoing moves from here are visited together. Parallel
                // moves at the same cost contribute one predecessor.
                let last_parent = parents[next][parents[next].len() - 1]
                if last_parent != here { parents[next].push(here) }
            }
            if distance < old {
                distances[next] = distance
                parents[next] = [here]
                ticket += 1
                let entry = { state: next, cost: distance, ticket: ticket }
                var i = heap.len()
                heap.push(entry)
                while i > 0 {
                    let parent = (i - 1) div 2
                    if not earlier(entry, heap[parent]) { break }
                    heap[i] = heap[parent]
                    i = parent
                }
                heap[i] = entry
            }
        }
    }

    match best {
        Some(cost) => Some(Routes { cost: cost, goals: goals, parents: parents });
        None => None;
    }
}

export fn dijkstra(_ start, _ moves: readonly fn(_) -> _, goal: readonly fn(_) -> Bool) {
    match try_dijkstra(start, moves, goal: goal) {
        Some(routes) => routes;
        None => fail("no goal is reachable");
    }
}

export extension fn states_on_any_best_path(self: Routes<_>) {
    var work = self.goals
    var seen = set(work)
    while work.len() > 0 {
        let state = work.pop_last()
        for parent in self.parents[state, default: []] {
            if not (parent in seen) {
                seen.add(parent)
                work.push(parent)
            }
        }
    }
    seen
}
