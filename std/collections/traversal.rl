import { Iterable } from "./concepts.rl"
import { Option } from "../option.rl"
import { Range } from "../range.rl"
import { fail } from "../failure.rl"
import { len } from "./access.rl"
import { push } from "./array.rl"

export extension fn enumerate(self: Iterable<_>) {
    var index = 0
    collect {
        for item in self {
            yield (index, item)
            index += 1
        }
    }
}

export extension fn zip(self: Iterable<_>, _ other: Iterable<_>) {
    let left = self.iter()
    let right = other.iter()
    collect {
        while case Some(a) = left() {
            if case Some(b) = right() { yield (a, b) } else { break }
        }
    }
}

export extension fn adjacent_pairs(self: Iterable<_>) {
    collect {
        var previous = None
        for item in self {
            if case Some(last) = previous { yield (last, item) }
            previous = Some(item)
        }
    }
}

export extension fn windows(self: Iterable<_>, _ k: Int) {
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
            if oldest == 0 { yield buffer } else {
                yield collect {
                    for i in oldest..k { yield buffer[i] }
                    for i in 0..oldest { yield buffer[i] }
                }
            }
        }
    }
}
