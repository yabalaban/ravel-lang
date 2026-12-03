import { order } from "./order.rl"
import { Iterable } from "std/core/concepts.rl"
import { len } from "std/core/access.rl"
import { heap_push, heap_replace, heap_sort } from "./heap.rl"
import { match } from "std/core/match.rl"
import { Option } from "std/core/option.rl"
import { fail } from "std/core/failure.rl"

fn ordered(_ xs: Iterable<_>, _ ordering, _ limit: Option<Int>) {
    let key = ordering.key
    let before = ordering.before
    fn worse(_ a, _ b) {
        before(b.priority, a.priority) or (not before(a.priority, b.priority) and b.ticket < a.ticket)
    }
    match limit {
        Some(n) => {
            if n < 0 { fail("sort requires first >= 0") }
            if n == 0 { return [] }
        };
        None => ();
    }

    // The root is the worst retained item. Visit every input once and retain
    // at most first items, caching each key before any heap comparisons.
    var heap = []
    var ticket = 0

    for item in xs {
        let entry = { item: item, priority: key(item), ticket: ticket }
        ticket += 1
        if match limit { Some(n) => heap.len() < n; None => true; } {
            heap.heap_push(entry, worse)
        } else {
            if worse(heap[0], entry) { heap.heap_replace(entry, worse) }
        }
    }

    heap.heap_sort(worse)
    collect { for entry in heap { yield entry.item } }
}

export extension fn rank(self: Iterable<_>, _ ordering, first: Int) {
    ordered(self, ordering, Some(first))
}
export extension fn rank(self: Iterable<_>, _ ordering) {
    ordered(self, ordering, None)
}

export extension fn sort(self: Iterable<_>, key, first: Int) { ordered(self, order { ascending key }, Some(first)) }
export extension fn sort(self: Iterable<_>, key) { ordered(self, order { ascending key }, None) }
export extension fn sort(self: Iterable<_>, first: Int) { ordered(self, order { ascending { x => x } }, Some(first)) }
export extension fn sort(self: Iterable<_>) { ordered(self, order { ascending { x => x } }, None) }
