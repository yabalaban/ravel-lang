import { Option } from "std/core/option.rl"
import { fail } from "std/core/failure.rl"
import { len } from "std/core/access.rl"
import { Map, map } from "std/core/map.rl"
import { match } from "std/core/match.rl"
import { List, push, pop_last } from "std/core/array.rl"
import { heap_push, heap_pop } from "../ordering/heap.rl"
import { reversed } from "../collections/traversal.rl"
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
        if case Some(cost) = best {
            if heap[0].cost > cost { break }
        }
        let current = heap.heap_pop(earlier)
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
                heap.heap_push(entry, earlier)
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
