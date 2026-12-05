import { Iterable, IndexedSequence } from "std/core/concepts.rl"
import { Option } from "std/core/option.rl"
import { Range } from "std/core/range.rl"
import { fail } from "std/core/failure.rl"
import { len } from "std/core/access.rl"
import { push, pop_last } from "std/core/array.rl"
import { map } from "std/core/map.rl"

fn unfold(seed, step) {
    var state = seed
    collect {
        while case Some((item, next)) = step(state) {
            yield item
            state = next
        }
    }
}

extension fn unfold(self, step) { unfold(self, step) }

fn cycled(start, next, stop = { _ => false }) {
    { iter: { () =>
        var state = start
        var done = false
        { () =>
            if done { return None }
            state = next(state)
            done = stop(state)
            if done { None } else { Some(state) }
        }
    } }
}

extension fn cycled(self: Iterable<_>, stop = { _ => false }) {
    { iter: { () =>
        var pull = self.iter()
        var had_item = false
        var done = false
        { () =>
            if done { return None }
            var item = pull()
            if case None = item {
                if had_item {
                    pull = self.iter()
                    item = pull()
                }
            }
            if case Some(value) = item {
                if not stop(value) {
                    had_item = true
                    return item
                }
            }
            done = true
            None
        }
    } }
}

extension fn indices(self: IndexedSequence<_>) { 0..self.len() }

extension fn enumerate(self: Iterable<_>) {
    var index = 0
    collect {
        for item in self {
            yield (index, item)
            index += 1
        }
    }
}

extension fn zip(self: Iterable<_>, other: Iterable<_>) {
    let left = self.iter()
    let right = other.iter()
    collect {
        while case Some(a) = left() {
            if case Some(b) = right() { yield (a, b) } else { break }
        }
    }
}

extension fn adjacent_pairs(self: Iterable<_>) {
    collect {
        var previous = None
        for item in self {
            if case Some(last) = previous { yield (last, item) }
            previous = Some(item)
        }
    }
}

extension fn pairs(self: Iterable<_>, by) {
    { iter: { () =>
        let pull = self.iter()
        var groups = map()
        var group = []
        var left = 0
        var done = false
        { () =>
            if done { return None }
            while left + 1 >= group.len() {
                if case Some(item) = pull() {
                    let k = by(item)
                    // Release the finished group snapshot before growing its list.
                    group = []
                    groups[k, default: []].push(item)
                    group = groups[k]
                    left = 0
                } else {
                    done = true
                    return None
                }
            }
            let pair = (group[left], group[group.len() - 1])
            left += 1
            Some(pair)
        }
    } }
}
extension fn pairs(self: Iterable<_>) { self.pairs(by: { _ => 0 }) }

extension fn cartesian(self: Iterable<_>, repeat: Int) {
    if repeat < 0 { fail("cartesian requires a nonnegative repeat count") }
    { iter: { () =>
        let pull = self.iter()
        var pool = []
        var exhausted = false
        var path = []
        var next = 0
        var done = false
        { () =>
            while not done {
                if path.len() == repeat {
                    let row = collect { for i in path { yield pool[i] } }
                    if repeat == 0 { done = true } else { next = path.pop_last() + 1 }
                    return Some(row)
                }
                // Pull a new choice only when this prefix needs it.
                if next == pool.len() and not exhausted {
                    if case Some(item) = pull() { pool.push(item) } else { exhausted = true }
                }
                if next < pool.len() {
                    path.push(next)
                    next = 0
                } else if path.len() > 0 {
                    next = path.pop_last() + 1
                } else {
                    done = true
                }
            }
            None
        }
    } }
}

local fn window_snapshot(buffer, oldest, k) {
    if oldest == 0 { return buffer }
    collect {
        for i in oldest..k { yield buffer[i] }
        for i in 0..oldest { yield buffer[i] }
    }
}

extension fn windows(self: Iterable<_>, k: Int) {
    if k <= 0 { fail("windows requires a positive size") }
    var buffer = []
    var oldest = 0
    collect {
        for item in self {
            if buffer.len() < k {
                buffer.push(item)
                if buffer.len() < k { continue }
            } else {
                buffer[oldest] = item
                oldest = (oldest + 1) mod k
            }
            yield window_snapshot(buffer, oldest, k)
        }
    }
}

extension fn windows_view(self: Iterable<_>, k: Int) {
    if k <= 0 { fail("windows requires a positive size") }
    { iter: { () =>
        let pull = self.iter()
        var buffer = []
        var oldest = 0
        var done = false
        { () =>
            if done { return None }
            if buffer.len() < k {
                while buffer.len() < k {
                    if case Some(item) = pull() {
                        buffer.push(item)
                    } else {
                        done = true
                        return None
                    }
                }
            } else {
                if case Some(item) = pull() {
                    buffer[oldest] = item
                    oldest = (oldest + 1) mod k
                } else {
                    done = true
                    return None
                }
            }
            Some(window_snapshot(buffer, oldest, k))
        }
    } }
}

extension fn reversed(self: Array<_>) {
    var i = self.len()
    collect {
        while i > 0 {
            i -= 1
            yield self[i]
        }
    }
}
