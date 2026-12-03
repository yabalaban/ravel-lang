import { match } from "std/core/match.rl"
import { Map, map } from "std/core/map.rl"
import { Iterable, Hashable } from "std/core/concepts.rl"
import { len } from "std/core/access.rl"
import { order } from "../ordering/order.rl"
import { rank } from "../ordering/sort.rl"

type Counter<K> = { counts: Map<K, Int> }

fn counter(_ xs: Iterable<Hashable>) {
    var counts = map()
    for item in xs { counts[item, default: 0] += 1 }
    Counter { counts: counts }
}

extension fn at(self: Counter<_>, _ key) {
    self.counts[key, default: 0]
}

extension fn items(self: Counter<_>) {
    collect { for pair in self.counts { yield pair } }
}

local let frequency = match { (_, count) => count; }

extension fn most_common(self: Counter<_>, _ n: Int) {
    self.counts.rank(order { descending frequency }, first: n)
}

extension fn most_common(self: Counter<_>) { self.most_common(self.counts.len()) }

extension fn least_common(self: Counter<_>, _ n: Int) {
    self.counts.rank(order { ascending frequency }, first: n)
}

extension fn least_common(self: Counter<_>) { self.least_common(self.counts.len()) }
