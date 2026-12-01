import { Text } from "../text.rl"
import { match_arm } from "../syntax/fragments.rl"
import { match } from "../syntax/match.rl"
import { Option } from "../option.rl"
import { Range } from "../range.rl"
import { fail } from "../failure.rl"
import { Iterable, Comparable, iter, len } from "./iterable.rl"
import { push } from "./array.rl"
import { Set, set, add } from "./set.rl"

export extension fn map(self: Iterable<_>, _ transform) {
    collect { for item in self { yield transform(item) } }
}

export extension fn filter(self: Iterable<_>, _ keep) {
    collect { for item in self { if keep(item) { yield item } } }
}

export syntax matching {
    choose=match_arm => choose(Some, () => None);
}

fn select_view(_ source: Iterable<_>, _ project) {
    { iter: () => {
        let pull = source.iter()
        var done = false
        () => {
            if done { return None }
            while case Some(item) = pull() {
                if case Some(value) = project(item) { return Some(value) }
            }
            done = true
            None
        }
    } }
}

export syntax select(source) { choose=match_arm => select_view(source, choose(Some, () => None)); }

export extension fn filter_map(self: Iterable<_>, _ transform) {
    collect {
        for item in self {
            if case Some(value) = transform(item) { yield value }
        }
    }
}

export extension fn fold(self: Iterable<_>, _ seed, _ step) {
    var state = seed
    for item in self { state = step(state, item) }
    state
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
            if buffer.len() < k { buffer.push(item) } else {
                buffer[oldest] = item
                oldest = (oldest + 1) % k
            }
            if buffer.len() == k {
                yield collect { for i in 0..k { yield buffer[(oldest + i) % k] } }
            }
        }
    }
}

export fn sum(_ xs: Iterable<Int>) { sum item for item in xs }

fn extreme(_ xs: Iterable<Comparable>, _ prefer, _ empty: Text) {
    var best = None
    for item in xs {
        best = match best {
            None => Some(item);
            Some(previous) => if prefer(item, previous) { Some(item) } else { best };
        }
    }
    match best {
        Some(value) => value;
        None => fail(empty);
    }
}

export extension fn min(self: Iterable<Comparable>) {
    extreme(self, (a,b) => a < b, "min requires a nonempty collection")
}

export extension fn max(self: Iterable<Comparable>) {
    extreme(self, (a,b) => b < a, "max requires a nonempty collection")
}

export extension fn count_distinct_by(self: Iterable<_>, _ key) {
    var seen = set([])
    for item in self { seen.add(key(item)) }
    seen.len()
}

export extension fn find(self: Iterable<_>, _ predicate) {
    for item in self { if predicate(item) { return Some(item) } }
    None
}

export extension fn take(self: Iterable<_>, _ n: Int) {
    if n < 0 { fail("take requires a nonnegative count") }
    if n == 0 { return [] }
    var left = n
    collect {
        for item in self {
            yield item
            left -= 1
            if left == 0 { break }
        }
    }
}

export extension fn enumerate(self: Iterable<_>) {
    var index = 0
    collect {
        for item in self {
            yield (index, item)
            index += 1
        }
    }
}

export extension fn flat_map(self: Iterable<_>, _ transform) {
    collect { for item in self { for value in transform(item) { yield value } } }
}
