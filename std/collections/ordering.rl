import { expr } from "../syntax/fragments.rl"
import { match } from "../syntax/match.rl"
import { Option } from "../option.rl"
import { fail } from "../failure.rl"
import { Iterable, len } from "./iterable.rl"
import { push } from "./array.rl"

fn ascending(_ a, _ b) { a < b }
fn descending(_ a, _ b) { b < a }

export syntax order {
    "ascending" key=expr => { key: key, before: ascending };
    "descending" key=expr => { key: key, before: descending };
    key=expr "using" before=expr => { key: key, before: before };
}

fn ordered(_ xs: Iterable<_>, _ ordering, _ limit: Option<Int>) {
    let key = ordering.key
    let before = ordering.before
    fn precedes(_ a, _ b) {
        before(a.priority, b.priority) or (not before(b.priority, a.priority) and a.ticket < b.ticket)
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
    fn sift_down(_ entry, _ end: Int) {
        var i = 0
        while i * 2 + 1 < end {
            var child = i * 2 + 1
            if child + 1 < end and precedes(heap[child], heap[child + 1]) { child += 1 }
            if not precedes(entry, heap[child]) { break }
            heap[i] = heap[child]
            i = child
        }
        heap[i] = entry
    }

    for item in xs {
        let entry = { item: item, priority: key(item), ticket: ticket }
        ticket += 1
        if match limit { Some(n) => heap.len() < n; None => true; } {
            var i = heap.len()
            heap.push(entry)
            while i > 0 {
                let parent = (i - 1) div 2
                if not precedes(heap[parent], entry) { break }
                heap[i] = heap[parent]
                i = parent
            }
            heap[i] = entry
        } else {
            if precedes(entry, heap[0]) { sift_down(entry, heap.len()) }
        }
    }

    // Move each maximum to its final position, shrinking the unsorted prefix.
    var end = heap.len()
    while end > 1 {
        end -= 1
        let last = heap[end]
        heap[end] = heap[0]
        sift_down(last, end)
    }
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
export extension fn sort(self: Iterable<_>, first: Int) { ordered(self, order { ascending x => x }, Some(first)) }
export extension fn sort(self: Iterable<_>) { ordered(self, order { ascending x => x }, None) }
