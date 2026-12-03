import { len } from "std/core/access.rl"
import { push, pop_last } from "std/core/array.rl"

// The root comes first according to before. Callers own tie-breaking and
// must use the same ordering for every operation on a heap.
export extension fn heap_push(var self: Array<_>, _ entry, _ before) {
    var i = self.len()
    self.push(entry)
    while i > 0 {
        let parent = (i - 1) div 2
        if not before(entry, self[parent]) { break }
        self[i] = self[parent]
        i = parent
    }
    self[i] = entry
}

// Fill the hole at the root of the heap prefix [0, end).
extension fn sift_down(var self: Array<_>, _ entry, _ end: Int, _ before) {
    var i = 0
    while i * 2 + 1 < end {
        var child = i * 2 + 1
        if child + 1 < end and before(self[child + 1], self[child]) { child += 1 }
        if not before(self[child], entry) { break }
        self[i] = self[child]
        i = child
    }
    self[i] = entry
}

export extension fn heap_pop(var self: Array<_>, _ before) {
    let root = self[0]
    let last = self.pop_last()
    let end = self.len()
    if end > 0 { self.sift_down(last, end, before) }
    root
}

export extension fn heap_replace(var self: Array<_>, _ entry, _ before) {
    let end = self.len()
    self.sift_down(entry, end, before)
}

// Move the root to the end each time, producing reverse priority order.
export extension fn heap_sort(var self: Array<_>, _ before) {
    var end = self.len()
    while end > 1 {
        end -= 1
        let last = self[end]
        self[end] = self[0]
        self.sift_down(last, end, before)
    }
}
