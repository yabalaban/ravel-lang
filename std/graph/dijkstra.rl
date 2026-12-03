import { Option } from "../option.rl"
import { fail } from "../failure.rl"
import { len } from "../collections/access.rl"
import { Map, map } from "../collections/map.rl"
import { match } from "../syntax/match.rl"
import { List, push, pop_last, reversed } from "../collections/array.rl"
import { set, add } from "../collections/set.rl"

export type Edge<S> = { to: S, cost: Int }
type Routes<S> = { start: S, cost: Int, goals: List<S>, parents: Map<S, List<S>> }

export fn edge(_ to, cost: Int) { Edge { to: to, cost: cost } }

// Compare monotonically assigned tickets to preserve discovery order on ties.
fn earlier(_ a, _ b) { a.cost < b.cost or (a.cost == b.cost and a.ticket < b.ticket) }

export fn try_dijkstra(_ start, _ moves: fn(_) -> _, goal: fn(_) -> Bool) {
    var heap = [{ state: start, cost: 0, ticket: 0 }]
    var ticket = 0
    var distances = map()
    var parents = map()
    var best = None
    var goals = []
    distances[start] = 0

    while heap.len() > 0 {
        let current = heap[0]
        if case Some(cost) = best {
            if current.cost > cost { break }
        }
        let last = heap.pop_last()
        let end = heap.len()
        if end > 0 {
            var i = 0
            while i * 2 + 1 < end {
                var child = i * 2 + 1
                if child + 1 < end and earlier(heap[child + 1], heap[child]) { child += 1 }
                if not earlier(heap[child], last) { break }
                heap[i] = heap[child]
                i = child
            }
            heap[i] = last
        }
        let here = current.state
        if current.cost != distances[here] { continue }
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
        Some(cost) => Some(Routes { start: start, cost: cost, goals: goals, parents: parents });
        None => None;
    }
}

export fn dijkstra(_ start, _ moves: fn(_) -> _, goal: fn(_) -> Bool) {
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


export extension fn best_cost(self: Routes<_>) { self.cost }

export extension fn best_goals(self: Routes<_>) { self.goals }

export extension fn best_path(self: Routes<_>) {
    var here = self.goals[0]
    var backwards = [here]
    var seen = set(backwards)
    while here != self.start {
        let parent = self.parents[here][0]
        if parent in seen { fail("cycle in Dijkstra parent chain") }
        seen.add(parent)
        backwards.push(parent)
        here = parent
    }
    backwards.reversed()
}
