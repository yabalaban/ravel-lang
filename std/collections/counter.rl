import { match } from "std/core/match.rl"
import { Map, map } from "std/core/map.rl"
import { Iterable, Hashable } from "std/core/concepts.rl"
import { len } from "std/core/access.rl"
import { order } from "../ordering/order.rl"
import { rank } from "../ordering/sort.rl"

export type Counter<K> = { counts: Map<K, Int> }

export fn counter(_ xs: Iterable<Hashable>) {
    var counts = map()
    for item in xs { counts[item, default: 0] += 1 }
    Counter { counts: counts }
}

export extension fn at(self: Counter<_>, _ key) {
    self.counts[key, default: 0]
}

export extension fn items(self: Counter<_>) {
    collect { for pair in self.counts { yield pair } }
}

let frequency = match { (_, count) => count; }

export extension fn most_common(self: Counter<_>, _ n: Int) {
    self.counts.rank(order { descending frequency }, first: n)
}

export extension fn most_common(self: Counter<_>) { self.most_common(self.counts.len()) }

export extension fn least_common(self: Counter<_>, _ n: Int) {
    self.counts.rank(order { ascending frequency }, first: n)
}

export extension fn least_common(self: Counter<_>) { self.least_common(self.counts.len()) }
