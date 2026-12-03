import { Iterable, IndexedSequence } from "std/core/concepts.rl"
import { Option } from "std/core/option.rl"
import { Range } from "std/core/range.rl"
import { fail } from "std/core/failure.rl"
import { len } from "std/core/access.rl"
import { push } from "std/core/array.rl"
import { map } from "std/core/map.rl"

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

extension fn zip(self: Iterable<_>, _ other: Iterable<_>) {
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

extension fn pairs(self: Iterable<_>, by key) {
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
                    let k = key(item)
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

local fn window_snapshot(_ buffer, _ oldest, _ k) {
    if oldest == 0 { return buffer }
    collect {
        for i in oldest..k { yield buffer[i] }
        for i in 0..oldest { yield buffer[i] }
    }
}

extension fn windows(self: Iterable<_>, _ k: Int) {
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
                oldest = (oldest + 1) % k
            }
            yield window_snapshot(buffer, oldest, k)
        }
    }
}

extension fn windows_view(self: Iterable<_>, _ k: Int) {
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
                    oldest = (oldest + 1) % k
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
